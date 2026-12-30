use super::{Notice, Section, Studio, Tone};
use crate::{
    loading::{DetachedDraft, Loaded, Preparation, Problem, Publication, sync},
    scope::ScopeFilter,
    session::Refreshed,
    task::{Stopped, Task},
};
use awp_core::{FileId, PublishPreview, PublishResult, SourceId};
use awp_ui::{PublishAction, PublishModalState, tr_remote};
use std::collections::BTreeMap;

pub(super) type Preparing = Task<Result<Vec<PublishPreview>, String>>;

pub(super) struct Publishing {
    source: SourceId,
    files: BTreeMap<FileId, String>,
    task: Task<Result<PublishResult, String>>,
}

pub(super) struct Syncing {
    pub(super) is_stale: bool,
    task: Task<Result<Loaded, Problem>>,
}

impl Studio {
    pub fn is_syncing(&self) -> bool {
        self.syncing.is_some()
    }

    pub fn refresh(&mut self, ctx: &egui::Context) {
        let Some(session) = &self.session else {
            return;
        };
        if session.manifest().is_some() {
            let location = session.location().to_owned();
            self.syncing = Some(Syncing {
                is_stale: false,
                task: Task::spawn(ctx, move || sync(&location)),
            });
        }
    }

    fn may_publish_shown_files(&self) -> bool {
        self.publish.open && (self.publish.preparing || !self.publish.previews.is_empty())
    }

    pub(super) fn poll_sync(&mut self, ctx: &egui::Context) {
        if self.may_publish_shown_files() {
            return;
        }
        let Some(result) = self.syncing.as_ref().and_then(|job| job.task.poll()) else {
            return;
        };
        if self.syncing.take().is_some_and(|job| job.is_stale) {
            self.refresh(ctx);
            return;
        }
        let result = result
            .unwrap_or_else(|Stopped| Err(Problem::Failed(tr_remote!(worker_stopped).to_owned())));
        self.finish_sync(result);
    }

    pub fn finish_sync(&mut self, result: Result<Loaded, Problem>) {
        let Some(session) = &mut self.session else {
            return;
        };
        let is_untouched = self.section == Section::default()
            && session.snapshot.projects.is_empty()
            && session.open_scope().is_none();
        let notice = match result {
            Ok(loaded) => {
                let Refreshed { diverged, detached } = session.refresh(loaded);
                if detached.is_empty() {
                    (!diverged.is_empty()).then_some(Notice::Diverged(diverged))
                } else {
                    Some(Notice::Detached(detached))
                }
            }
            Err(Problem::Failed(detail)) => Some(Notice::SyncFailed(detail)),
            Err(problem) => Some(Notice::SyncFailed(problem.text())),
        };
        self.filter.retain(&session.snapshot);
        if is_untouched {
            self.land();
        }
        let asks = |notice: &Notice| notice.tone() == Tone::Question;
        if notice.is_some() && !self.notice.as_ref().is_some_and(asks) {
            self.notice = notice;
        }
    }

    pub fn discard(&mut self, file: &FileId, ctx: &egui::Context) {
        if let Some(session) = &mut self.session {
            session.discard(file);
        }
        self.refresh(ctx);
    }

    pub fn show_scope(&mut self, filter: ScopeFilter) {
        self.filter = filter.into();
        if let Some(section) = filter.section()
            && self.section.is_scope()
        {
            self.section = section;
        }
    }

    pub(super) fn preview(&mut self, files: &[FileId], ctx: &egui::Context) {
        let is_idle = self.publishing.is_none() && !files.is_empty();
        let Some(session) = self.session.as_ref().filter(|_| is_idle) else {
            return;
        };
        let Some(manifest) = session.manifest().cloned() else {
            return;
        };
        let (detached, files): (Vec<_>, Vec<_>) = files
            .iter()
            .cloned()
            .partition(|file| session.is_detached(file));
        let detached = detached
            .iter()
            .filter_map(|id| session.snapshot.file(id))
            .map(|file| DetachedDraft {
                file: file.id.clone(),
                origin: file.origin.clone(),
                before: session.saved_text(&file.id).to_owned(),
                after: file.content.clone(),
            })
            .collect();
        let preparation = Preparation {
            manifest,
            snapshot: session.snapshot.clone(),
            diverged: files
                .iter()
                .filter(|file| session.is_diverged(file))
                .cloned()
                .collect(),
            files,
            detached,
        };
        self.preparing = Some(Task::spawn(ctx, move || preparation.run()));
        self.publish = PublishModalState {
            open: true,
            preparing: true,
            ..PublishModalState::default()
        };
    }

    pub(super) fn poll_preview(&mut self) {
        let Some(result) = self.preparing.as_ref().and_then(Task::poll) else {
            return;
        };
        self.preparing = None;
        self.publish.preparing = false;
        let result = result.unwrap_or_else(|Stopped| Err(tr_remote!(worker_stopped).to_owned()));
        match result {
            Ok(previews) => self.publish.previews = previews,
            Err(detail) => {
                self.publish = PublishModalState::default();
                self.notice = Some(Notice::PreviewFailed(detail));
            }
        }
    }

    pub fn act_on_publish(&mut self, action: PublishAction, ctx: &egui::Context) {
        match action {
            PublishAction::Close => {
                self.preparing = None;
                self.publish = PublishModalState::default();
            }
            PublishAction::Confirm { source_id, message } => {
                self.send(source_id, message, ctx);
            }
        }
    }

    fn send(&mut self, source: SourceId, message: String, ctx: &egui::Context) {
        let Some(session) = self.session.as_ref().filter(|_| self.publishing.is_none()) else {
            return;
        };
        let Some(manifest) = session.manifest().cloned() else {
            return;
        };
        let Some(index) = self.publish.offered(&source) else {
            return;
        };
        let files: BTreeMap<_, _> = self.publish.previews[index]
            .changes
            .iter()
            .filter_map(|change| session.snapshot.file(&change.file))
            .map(|file| (file.id.clone(), file.content.clone()))
            .collect();
        let publication = Publication {
            manifest,
            snapshot: session.snapshot.clone(),
            source: source.clone(),
            files: files.keys().cloned().collect(),
            message,
        };
        self.publish.publishing = true;
        self.publish.result = None;
        self.publishing = Some(Publishing {
            source,
            files,
            task: Task::spawn(ctx, move || publication.send()),
        });
    }

    pub(super) fn poll_publish(&mut self, ctx: &egui::Context) {
        let Some(result) = self.publishing.as_ref().and_then(|job| job.task.poll()) else {
            return;
        };
        let Some(job) = self.publishing.take() else {
            return;
        };
        let result = result.unwrap_or_else(|Stopped| Err(tr_remote!(worker_stopped).to_owned()));
        if self.notice == Some(Notice::PublishRunning) {
            self.notice = None;
        }
        if let (Ok(done), Some(session)) = (&result, &mut self.session) {
            session.publish_done(&job.source, job.files, done);
            self.refresh(ctx);
        }
        self.publish.finish(&job.source, result);
    }
}
