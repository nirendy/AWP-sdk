use super::{Insights, Session};
use crate::memo::Memo;
use awp_core::{FileId, WorkspaceSnapshot};
use std::time::{Duration, Instant};

const PAUSE: Duration = Duration::from_millis(120);

#[derive(Default)]
pub(super) struct Live {
    pub(super) text: u64,
    due: Option<Instant>,
    analysis: Memo<u64, (WorkspaceSnapshot, Insights)>,
    learning: Memo<u64, Insights>,
}

impl Session {
    pub fn is_analyzed(&self) -> bool {
        self.live.text == self.stamp.text
    }

    pub fn is_catching_up(&self) -> bool {
        self.stamp.insights != self.stamp.text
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
        self.live.text += 1;
        self.live.due = Some(Instant::now() + PAUSE);
        ctx.request_repaint_after(PAUSE);
    }

    pub fn poll_analysis(&mut self, ctx: &egui::Context) {
        if !self.is_analyzed() {
            self.analyze(ctx);
        }
        if self.is_catching_up() {
            self.learn(ctx);
        }
    }

    fn analyze(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if let Some(due) = self.live.due.filter(|due| *due > now) {
            ctx.request_repaint_after(due - now);
            return;
        }
        let (text, analysis) = (self.live.text, &mut self.live.analysis);
        analysis.want(ctx, text, || {
            let snapshot = self.snapshot.clone();
            move || {
                let next = awp_workspace::reanalyze(&snapshot);
                let insights = Insights::of(&next);
                (next, insights)
            }
        });
        if let Some((snapshot, insights)) = analysis.take(&text) {
            self.replace(snapshot);
            self.keep_insights(insights);
        }
    }

    fn learn(&mut self, ctx: &egui::Context) {
        let (text, learning) = (self.stamp.text, &mut self.live.learning);
        learning.want(ctx, text, || {
            let snapshot = self.snapshot.clone();
            move || Insights::of(&snapshot)
        });
        if learning.is_settled(&text) {
            if let Some(insights) = learning.take(&text) {
                self.insights = insights;
            }
            self.stamp.insights = text;
        }
    }

    pub(crate) fn replace(&mut self, next: WorkspaceSnapshot) {
        if let Some(renamed) = self.renamed_selection(&next) {
            self.selected = Some(renamed);
        }
        self.snapshot = next;
        self.live.text += 1;
        self.stamp.text = self.live.text;
        self.track_changes();
    }

    pub(super) fn keep_insights(&mut self, insights: Insights) {
        self.insights = insights;
        self.stamp.insights = self.stamp.text;
    }

    pub fn settle(&mut self) {
        if !self.is_analyzed() {
            self.replace(awp_workspace::reanalyze(&self.snapshot));
        }
    }
}
