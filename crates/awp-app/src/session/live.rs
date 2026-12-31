use super::{Insights, Session};
use crate::task::Task;
use awp_core::{FileId, WorkspaceSnapshot};
use std::time::{Duration, Instant};

const PAUSE: Duration = Duration::from_millis(120);

struct Analysis {
    version: u64,
    task: Task<(WorkspaceSnapshot, Insights)>,
}

#[derive(Default)]
pub(super) struct Live {
    version: u64,
    is_behind: bool,
    due: Option<Instant>,
    running: Option<Analysis>,
}

impl Live {
    pub(super) fn is_current(&mut self) {
        self.version += 1;
        self.is_behind = false;
        self.due = None;
    }
}

impl Session {
    pub fn is_patch(&self, id: &FileId) -> bool {
        self.snapshot
            .document(id)
            .is_some_and(|doc| doc.kind == awp_core::DocumentKind::PatchDiff)
            || id.as_str().ends_with(".patch")
            || id.as_str().ends_with(".diff")
    }

    pub fn empty_patch(&self, id: &FileId) -> bool {
        self.is_patch(id)
            && self
                .snapshot
                .file(id)
                .is_some_and(|file| awp_core::patch_target_paths(&file.content).is_empty())
    }

    #[cfg(test)]
    pub fn is_analyzed(&self) -> bool {
        !self.live.is_behind
    }

    pub fn type_text(&mut self, file: &FileId, content: String, ctx: &egui::Context) {
        let Some(source) = self
            .snapshot
            .files
            .iter_mut()
            .find(|source| source.id == *file)
            .filter(|source| awp_workspace::is_editable(source) && source.content != content)
        else {
            return;
        };
        source.content = content;
        source.version += 1;
        if self.saved.get(file) == Some(&source.content) {
            self.dirty.remove(file);
            self.diverged.remove(file);
        } else {
            self.dirty.insert(file.clone());
        }
        self.live.version += 1;
        self.live.is_behind = true;
        self.live.due = Some(Instant::now() + PAUSE);
        ctx.request_repaint_after(PAUSE);
    }

    pub fn poll_analysis(&mut self, ctx: &egui::Context) {
        let running = self.live.running.as_ref();
        if let Some(result) = running.and_then(|analysis| analysis.task.poll()) {
            let version = self.live.running.take().map(|analysis| analysis.version);
            if let Ok((snapshot, insights)) = result
                && version == Some(self.live.version)
            {
                self.replace(snapshot);
                self.keep_insights(insights);
            }
        }
        self.poll_insights(ctx);
        let Some(due) = self.live.due.filter(|_| self.live.running.is_none()) else {
            return;
        };
        let wait = due.saturating_duration_since(Instant::now());
        if !wait.is_zero() {
            ctx.request_repaint_after(wait);
            return;
        }
        self.live.due = None;
        let snapshot = self.snapshot.clone();
        self.live.running = Some(Analysis {
            version: self.live.version,
            task: Task::spawn(ctx, move || {
                let next = awp_workspace::reanalyze(&snapshot);
                let insights = Insights::of(&next);
                (next, insights)
            }),
        });
    }

    pub fn settle(&mut self) {
        if self.live.is_behind {
            self.replace(awp_workspace::reanalyze(&self.snapshot));
        }
    }
}
