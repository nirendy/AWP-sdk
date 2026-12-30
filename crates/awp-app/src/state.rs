use crate::{
    history::History,
    layout::Layout,
    loading::{Loaded, Problem, load},
    scope::Filter,
    session::{CompileProblem, Compiled, PendingProposal, SaveReport, Session},
    task::{Stopped, Task},
};
use awp_core::{FileId, OverlapRuling};
use awp_ui::{
    Cursor, ImportAction, ImportState, PublishAction, PublishModalState, ThemeKind, UiEvent, tr,
    tr_relations, tr_remote, tr_views,
};
use std::path::{Path, PathBuf};

mod import;
mod navigate;
mod pointed;
mod remote;
mod upstream;

pub use crate::place::{CenterTab, Pane, Place, Section};

use remote::{Preparing, Publishing, Syncing};
use upstream::Fetching;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leave {
    Open(PathBuf),
    Discard(FileId),
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Saved(Vec<FileId>),
    SaveFailed(String),
    Conflict(Vec<FileId>),
    Unsaved(Leave, Vec<FileId>),
    Compiled(Compiled),
    CompileBlocked(usize),
    CompileFailed(String),
    OpenFailed(Problem),
    SettingsFailed(String),
    SyncFailed(String),
    Diverged(Vec<FileId>),
    Detached(Vec<FileId>),
    PreviewFailed(String),
    PublishRunning,
    Imported(String, Vec<FileId>),
    RuleFailed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Done,
    Question,
    Failure,
}

fn listed(files: &[FileId]) -> String {
    let names: Vec<_> = files.iter().map(FileId::as_str).collect();
    names.join(", ")
}

impl Notice {
    pub fn text(&self) -> String {
        match self {
            Self::Saved(files) => format!(tr!(saved_fmt), path = listed(files)),
            Self::SaveFailed(detail) => format!(tr!(save_failed_fmt), detail = detail),
            Self::Conflict(files) => format!(tr!(save_conflict_fmt), paths = listed(files)),
            Self::Unsaved(_, files) => format!(tr!(unsaved_files_fmt), paths = listed(files)),
            Self::Compiled(done) if !done.unsaved.is_empty() => format!(
                tr!(compiled_unsaved_fmt),
                count = done.skills,
                files = listed(&done.unsaved),
                path = done.directory.display()
            ),
            Self::Compiled(done) => format!(
                tr!(compiled_to_fmt),
                count = done.skills,
                path = done.directory.display()
            ),
            Self::CompileBlocked(count) => format!(tr!(compile_blocked_fmt), count = count),
            Self::CompileFailed(detail) => format!(tr!(compile_failed_fmt), detail = detail),
            Self::OpenFailed(problem) => problem.text(),
            Self::SettingsFailed(detail) => format!(tr!(settings_failed_fmt), detail = detail),
            Self::SyncFailed(detail) => format!(tr_remote!(sync_failed_fmt), detail = detail),
            Self::Diverged(files) => {
                format!(tr_remote!(sync_conflict_fmt), paths = listed(files))
            }
            Self::Detached(files) => {
                format!(tr_remote!(draft_detached_fmt), file = listed(files))
            }
            Self::PreviewFailed(detail) => {
                format!(tr_remote!(publish_preview_failed_fmt), detail = detail)
            }
            Self::PublishRunning => tr_remote!(publish_running).to_owned(),
            Self::RuleFailed(detail) => {
                format!(tr_relations!(rule_failed_fmt), detail = detail)
            }
            Self::Imported(name, files) => format!(
                tr_views!(import_staged_fmt),
                name = name,
                files = listed(files)
            ),
        }
    }

    pub fn tone(&self) -> Tone {
        match self {
            Self::Saved(_) | Self::Compiled(_) | Self::Imported(..) => Tone::Done,
            Self::Conflict(_)
            | Self::Unsaved(..)
            | Self::Diverged(_)
            | Self::Detached(_)
            | Self::PublishRunning => Tone::Question,
            _ => Tone::Failure,
        }
    }

    pub fn confirmation(&self) -> Option<&'static str> {
        match self {
            Self::Conflict(_) => Some(tr!(overwrite)),
            Self::Unsaved(..) => Some(tr!(discard_changes)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Open(PathBuf),
    Save,
    SaveAll,
    Compile,
    Theme(ThemeKind),
    Palette,
    Place(Place),
    Section(Section),
    Tab(CenterTab),
    Back,
    Forward,
    Jump(bool),
    Definition,
    Usages,
    PeekUsages,
    Cycle(bool),
    Toggle(Pane),
    Focus(Pane),
    CloseDrawer,
    ChooseView,
    Confirm,
    Dismiss,
    Refresh,
    Filter(Filter),
    Import(ImportAction),
    Publish(PublishAction),
    DropProposal(PendingProposal),
    AskDiscard(FileId),
    Ui(UiEvent),
}

struct Opening {
    path: PathBuf,
    task: Task<Result<Loaded, Problem>>,
}

#[derive(Debug, Clone, Default)]
pub struct Picker {
    pub search: String,
    pub cursor: Cursor,
}

#[derive(Default)]
pub struct Studio {
    pub session: Option<Session>,
    pub problem: Option<Problem>,
    pub path_input: String,
    pub notice: Option<Notice>,
    pub section: Section,
    pub filter: Filter,
    pub picker: Picker,
    pub import: ImportState,
    pub publish: PublishModalState,
    pub tab: CenterTab,
    pub split_compiled: bool,
    pub pane: Pane,
    pub peek: bool,
    pub peeks_uses: bool,
    pub today: Option<String>,
    pub layout: Layout,
    pub history: History,
    pub sidebar: Cursor,
    pub list: Cursor,
    pub uses: Cursor,
    pub closing: bool,
    viewed: Option<u64>,
    opening: Option<Opening>,
    syncing: Option<Syncing>,
    preparing: Option<Preparing>,
    publishing: Option<Publishing>,
    fetching: Vec<Fetching>,
}

impl Studio {
    pub fn today(&self) -> String {
        self.today.clone().unwrap_or_else(awp_core::today_utc)
    }

    fn rule(&mut self, ruling: &OverlapRuling) {
        let Some(session) = &mut self.session else {
            return;
        };
        let result = session.rule(ruling);
        let file = session.location().file_name().unwrap_or_default();
        let file = FileId::new(file.to_string_lossy());
        self.notice = Some(match result {
            Ok(()) => {
                if let Some(syncing) = &mut self.syncing {
                    syncing.is_stale = true;
                }
                Notice::Saved(vec![file])
            }
            Err(detail) => Notice::RuleFailed(detail),
        });
    }

    pub fn unsaved(&self) -> Vec<FileId> {
        self.session.as_ref().map_or_else(Vec::new, |session| {
            session.dirty().iter().cloned().collect()
        })
    }

    pub fn opening(&self) -> Option<&Path> {
        self.opening.as_ref().map(|opening| opening.path.as_path())
    }

    pub fn request_open(&mut self, path: PathBuf, ctx: &egui::Context) {
        let unsaved = self.unsaved();
        if unsaved.is_empty() {
            self.open(path, ctx);
        } else {
            self.notice = Some(Notice::Unsaved(Leave::Open(path), unsaved));
        }
    }

    fn open(&mut self, path: PathBuf, ctx: &egui::Context) {
        let root = path.clone();
        let task = Task::spawn(ctx, move || load(&root));
        self.path_input = path.display().to_string();
        self.notice = None;
        self.opening = Some(Opening { path, task });
    }

    pub fn poll(&mut self, ctx: &egui::Context) -> Option<PathBuf> {
        if let Some(session) = &mut self.session {
            session.poll_analysis(ctx);
        }
        self.poll_upstream();
        self.poll_preview();
        self.poll_publish(ctx);
        self.poll_sync(ctx);
        let opening = self
            .opening
            .as_ref()
            .filter(|_| self.publishing.is_none())?;
        let result = opening.task.poll()?;
        let result = result
            .unwrap_or_else(|Stopped| Err(Problem::Failed(tr_remote!(worker_stopped).to_owned())));
        self.opening = None;
        let opened = self.finish_opening(result);
        if opened.is_some() {
            self.refresh(ctx);
        }
        opened
    }

    pub fn finish_opening(&mut self, result: Result<Loaded, Problem>) -> Option<PathBuf> {
        match result {
            Ok(loaded) => {
                let location = loaded.location.clone();
                let is_new = self
                    .session
                    .as_ref()
                    .is_none_or(|session| session.location() != location);
                self.session = Some(Session::resuming(loaded, self.session.take()));
                self.problem = None;
                self.syncing = None;
                self.preparing = None;
                self.publish = PublishModalState::default();
                self.path_input = location.display().to_string();
                if is_new {
                    self.filter = Filter::default();
                    self.history = History::default();
                    self.land();
                }
                Some(location)
            }
            Err(problem) => {
                if self.session.is_some() {
                    self.notice = Some(Notice::OpenFailed(problem));
                } else {
                    self.problem = Some(problem);
                }
                None
            }
        }
    }

    fn land(&mut self) {
        let snapshot = self.session.as_ref().map(|session| &session.snapshot);
        if snapshot.is_some_and(|all| !all.harnesses.is_empty()) {
            self.section = Section::Profiles;
        } else if snapshot.is_some_and(|all| !all.projects.is_empty()) {
            self.section = Section::Projects;
        } else {
            self.section = Section::default();
        }
        self.sidebar.put(crate::views::section_key(self.section));
    }

    pub fn sync_view(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.resolve_deliveries();
        if self.viewed != Some(session.revision()) {
            self.viewed = Some(session.revision());
            self.filter.resolve(&session.snapshot);
        }
    }

    pub fn request_close(&mut self) -> bool {
        if self.publishing.is_some() && self.notice != Some(Notice::PublishRunning) {
            self.notice = Some(Notice::PublishRunning);
            return false;
        }
        let unsaved = self.unsaved();
        if unsaved.is_empty() {
            self.closing = true;
        } else if !self.closing {
            self.notice = Some(Notice::Unsaved(Leave::Close, unsaved));
        }
        self.closing
    }

    pub fn confirm(&mut self, ctx: &egui::Context) {
        match self.notice.take() {
            Some(Notice::Conflict(files)) => self.save(files, true),
            Some(Notice::Unsaved(Leave::Open(path), _)) => self.open(path, ctx),
            Some(Notice::Unsaved(Leave::Discard(file), _)) => self.discard(&file, ctx),
            Some(Notice::Unsaved(Leave::Close, _)) => self.closing = true,
            other => self.notice = other,
        }
    }

    pub fn save_active(&mut self, ctx: &egui::Context) {
        let active = self
            .session
            .as_ref()
            .and_then(Session::active_source)
            .map(|source| source.id.clone());
        let files = self
            .unsaved()
            .into_iter()
            .filter(|id| Some(id) == active.as_ref())
            .collect();
        self.store(files, ctx);
    }

    pub fn save_all(&mut self, ctx: &egui::Context) {
        self.store(self.unsaved(), ctx);
    }

    fn store(&mut self, files: Vec<FileId>, ctx: &egui::Context) {
        let Some(session) = &self.session else {
            return;
        };
        let is_remote = |id: &FileId| {
            let source = session.snapshot.file(id);
            source.is_some_and(|file| !file.origin.is_local())
        };
        let (remote, local): (Vec<_>, Vec<_>) = files.into_iter().partition(is_remote);
        self.save(local, false);
        self.preview(&remote, ctx);
    }

    fn save(&mut self, files: Vec<FileId>, overwrite: bool) {
        let Some(session) = self.session.as_mut().filter(|_| !files.is_empty()) else {
            return;
        };
        let SaveReport {
            saved,
            conflicts,
            failure,
        } = session.save(&files, overwrite);
        if let Some(syncing) = self.syncing.as_mut().filter(|_| !saved.is_empty()) {
            syncing.is_stale = true;
        }
        self.notice = Some(match failure {
            _ if !conflicts.is_empty() => Notice::Conflict(conflicts),
            Some(detail) => Notice::SaveFailed(detail),
            None => Notice::Saved(saved),
        });
    }

    pub fn compile(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        self.notice = Some(match session.compile() {
            Ok(compiled) => Notice::Compiled(compiled),
            Err(CompileProblem::Failed(detail)) => Notice::CompileFailed(detail),
            Err(CompileProblem::Blocked(errors)) => {
                self.section = Section::Findings;
                Notice::CompileBlocked(errors)
            }
        });
    }
}
