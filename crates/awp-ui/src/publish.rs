use crate::icons::{IconKind, paint_icon};
use crate::publish_impact::{Impact, impact_section};
use crate::theme::{Theme, cr, with_alpha};
use crate::widgets::{badge, card, empty_state, meta, pill_button, section_header};
use crate::{labels, tr_remote};
use awp_core::{
    DiffLine, DiffLineKind, FileDiff, PublishBlockReason, PublishPreview, PublishResult,
    PublishWarning, SourceId,
};
use egui::{
    Align, Color32, FontId, Id, Label, Layout, Margin, RichText, ScrollArea, Sense, Stroke,
    TextEdit, Ui, Vec2,
};
use std::{collections::BTreeMap, ops::Range};

const CONTEXT_LINES: usize = 3;
const ACTIONS: f32 = 44.0;
const EDGE: f32 = 60.0;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PublishModalState {
    pub open: bool,
    pub preparing: bool,
    pub previews: Vec<PublishPreview>,
    pub selected_source: usize,
    pub messages: BTreeMap<SourceId, String>,
    pub publishing: bool,
    pub result: Option<Result<PublishResult, String>>,
    pub result_target: String,
    pub impacts: BTreeMap<SourceId, Impact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PublishAction {
    Confirm {
        source_id: SourceId,
        message: String,
    },
    Close,
}

fn is_offered(preview: &PublishPreview) -> bool {
    preview.blocked_reason.is_none() && !preview.changes.is_empty()
}

impl PublishModalState {
    pub fn finish(&mut self, source: &SourceId, result: Result<PublishResult, String>) {
        self.publishing = false;
        let index = self.offered(source);
        self.result_target = index.map_or_else(
            || source.to_string(),
            |index| self.previews[index].target_label.clone(),
        );
        if result.is_ok() {
            self.messages.remove(source);
            if let Some(index) = index {
                self.previews.remove(index);
                self.selected_source -= usize::from(index < self.selected_source);
            }
        }
        self.result = Some(result);
    }

    pub fn offered(&self, source: &SourceId) -> Option<usize> {
        self.previews
            .iter()
            .position(|preview| preview.source_id == *source && is_offered(preview))
    }

    fn choose(&mut self, index: usize) {
        if index != self.selected_source {
            self.result = None;
            self.selected_source = index;
        }
    }

    fn is_done(&self) -> bool {
        matches!(self.result, Some(Ok(_)))
    }
}

pub(crate) fn visible_lines(lines: &[DiffLine]) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if line.kind == DiffLineKind::Context {
            continue;
        }
        let start = index.saturating_sub(CONTEXT_LINES);
        let end = (index + CONTEXT_LINES + 1).min(lines.len());
        match ranges.last_mut() {
            Some(last) if start <= last.end => last.end = end,
            _ => ranges.push(start..end),
        }
    }
    ranges
}

pub fn diff_viewer(ui: &mut Ui, diff: &FileDiff, theme: &Theme) {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let count = format!("+{} / -{}", diff.added, diff.removed);
                let color = if diff.added >= diff.removed {
                    theme.ok
                } else {
                    theme.danger
                };
                badge(ui, &count, color, theme);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let path = RichText::new(&diff.display_path).monospace();
                    ui.add(Label::new(path.color(theme.text)).truncate());
                });
            });
        });
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut shown = 0;
        for range in visible_lines(&diff.lines) {
            skipped(ui, range.start - shown, theme);
            shown = range.end;
            for line in &diff.lines[range] {
                diff_line(ui, line, theme);
            }
        }
        skipped(ui, diff.lines.len() - shown, theme);
    });
}

fn skipped(ui: &mut Ui, count: usize, theme: &Theme) {
    if count > 0 {
        ui.label(meta(
            format!(tr_remote!(unchanged_lines_fmt), count = count),
            theme,
        ));
    }
}

fn diff_line(ui: &mut Ui, line: &DiffLine, theme: &Theme) {
    let (mark, color) = match line.kind {
        DiffLineKind::Context => (" ", theme.text_dim),
        DiffLineKind::Added => ("+", theme.ok),
        DiffLineKind::Removed => ("-", theme.danger),
    };
    let width = ui.available_width();
    let text = format!("{mark} {}", line.text);
    let font = FontId::monospace(11.5);
    let galley = ui.painter().layout(text, font, color, width - 12.0);
    let size = Vec2::new(width, galley.size().y + 2.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        if line.kind != DiffLineKind::Context {
            ui.painter()
                .rect_filled(rect, cr(0.0), with_alpha(color, 0.10));
        }
        let pos = rect.min + Vec2::new(6.0, 1.0);
        ui.painter().galley(pos, galley, color);
    }
}

fn body(
    ui: &mut Ui,
    state: &mut PublishModalState,
    preview: Option<&PublishPreview>,
    theme: &Theme,
) {
    if state.preparing {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(meta(tr_remote!(publish_preparing), theme));
        });
        return;
    }
    outcome(ui, state, theme);
    sources(ui, state, theme);
    let Some(preview) = preview else {
        if !state.is_done() {
            let hint = tr_remote!(publish_nothing_hint);
            let title = tr_remote!(publish_nothing);
            empty_state(ui, IconKind::Check, title, hint, theme);
        }
        return;
    };
    target(ui, preview, theme);
    if let Some(impact) = state.impacts.get(&preview.source_id) {
        impact_section(ui, impact, theme);
        ui.add_space(4.0);
    }
    if is_offered(preview) {
        let draft = state.messages.entry(preview.source_id.clone()).or_default();
        ui.add_enabled(
            !state.publishing,
            TextEdit::multiline(draft)
                .id_salt(("message", preview.source_id.as_str()))
                .hint_text(tr_remote!(publish_message_hint))
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        ui.add_space(4.0);
    }
    for diff in &preview.changes {
        diff_viewer(ui, diff, theme);
    }
}

pub fn publish_modal(
    ctx: &egui::Context,
    state: &mut PublishModalState,
    theme: &Theme,
) -> Option<PublishAction> {
    if !state.open {
        return None;
    }
    state.selected_source = state
        .selected_source
        .min(state.previews.len().saturating_sub(1));
    let screen = ctx.content_rect().size();
    let modal = egui::Modal::new(Id::unique("awp-publish"))
        .frame(
            egui::Frame::new()
                .fill(theme.bg_top)
                .stroke(Stroke::new(1.0_f32, theme.stroke))
                .corner_radius(cr(12.0))
                .inner_margin(Margin::same(14)),
        )
        .show(ctx, |ui| {
            ui.set_width((screen.x - 48.0).clamp(240.0, 860.0));
            ui.spacing_mut().interact_size.y = 26.0;
            section_header(ui, IconKind::Route, tr_remote!(publish_title), None, theme);
            let preview = state.previews.get(state.selected_source).cloned();
            let preview = preview.filter(|_| !state.preparing);
            let used = ui.min_rect().height() + ACTIONS + EDGE;
            let source = preview.as_ref().map(|preview| &preview.source_id);
            ScrollArea::vertical()
                .id_salt(("publish", source, state.result.is_some()))
                .max_height((screen.y - used).max(40.0))
                .auto_shrink([false, true])
                .show(ui, |ui| body(ui, state, preview.as_ref(), theme));
            ui.add_space(4.0);
            actions(ui, state, preview.as_ref(), theme)
        });
    let dismissed = modal.should_close() && !state.publishing;
    modal
        .inner
        .or_else(|| dismissed.then_some(PublishAction::Close))
}

fn sources(ui: &mut Ui, state: &mut PublishModalState, theme: &Theme) {
    if state.previews.len() < 2 {
        return;
    }
    let mut chosen = None;
    ui.add_enabled_ui(!state.publishing, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (index, preview) in state.previews.iter().enumerate() {
                let count = preview.changes.len().to_string();
                let label = [preview.target_label.as_str(), &count].join(" · ");
                let active = index == state.selected_source;
                if pill_button(ui, None, &label, active, theme).clicked() {
                    chosen = Some(index);
                }
            }
        });
    });
    if let Some(index) = chosen {
        state.choose(index);
    }
}

fn banner(ui: &mut Ui, icon: IconKind, text: &str, color: Color32, theme: &Theme) {
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
        paint_icon(ui.painter(), rect, icon, color, 1.5);
        ui.add(Label::new(RichText::new(text).color(theme.text)).wrap());
    });
}

fn target(ui: &mut Ui, preview: &PublishPreview, theme: &Theme) {
    ui.horizontal_wrapped(|ui| {
        badge(ui, labels::publish_mode(preview.mode), theme.accent, theme);
        let target = format!(
            tr_remote!(publish_target_fmt),
            target = preview.target_label
        );
        ui.label(RichText::new(target).color(theme.text));
        ui.label(meta(
            format!(tr_remote!(file_count_fmt), count = preview.changes.len()),
            theme,
        ));
    });
    if let Some(reason) = &preview.blocked_reason {
        let reason = labels::publish_block(reason);
        let text = format!(tr_remote!(publish_blocked_fmt), reason = reason);
        banner(ui, IconKind::Lock, &text, theme.danger, theme);
    }
    for warning in &preview.warnings {
        let is_repeated = matches!(
            (warning, &preview.blocked_reason),
            (
                PublishWarning::DetachedDraft { .. },
                Some(PublishBlockReason::DetachedDraft { .. })
            )
        );
        let text = match warning {
            PublishWarning::DetachedDraft { file } if is_repeated => {
                format!(tr_remote!(draft_detached_fmt), file = file)
            }
            _ => labels::publish_warning(warning),
        };
        banner(ui, IconKind::Warning, &text, theme.warn, theme);
    }
}

fn close_button(ui: &mut Ui, state: &PublishModalState, theme: &Theme) -> Option<PublishAction> {
    let is_finished = !state.preparing && state.previews.is_empty();
    let label = if state.is_done() || is_finished {
        tr_remote!(close)
    } else {
        tr_remote!(cancel)
    };
    ui.add_enabled_ui(!state.publishing, |ui| {
        pill_button(ui, None, label, false, theme)
            .clicked()
            .then_some(PublishAction::Close)
    })
    .inner
}

fn actions(
    ui: &mut Ui,
    state: &PublishModalState,
    preview: Option<&PublishPreview>,
    theme: &Theme,
) -> Option<PublishAction> {
    ui.horizontal(|ui| {
        let mut action = close_button(ui, state, theme);
        if state.publishing {
            ui.spinner();
            ui.label(meta(tr_remote!(publishing), theme));
        } else if let Some(preview) = preview.filter(|preview| is_offered(preview)) {
            let message = state.messages.get(&preview.source_id);
            let message = message.map_or("", |message| message.trim());
            let ready = !message.is_empty();
            let label = labels::publish_confirmation(preview.mode);
            ui.add_enabled_ui(ready, |ui| {
                if pill_button(ui, Some(IconKind::Check), label, ready, theme).clicked() {
                    action = Some(PublishAction::Confirm {
                        source_id: preview.source_id.clone(),
                        message: message.to_owned(),
                    });
                }
            });
        }
        action
    })
    .inner
}

fn outcome(ui: &mut Ui, state: &PublishModalState, theme: &Theme) {
    let target = &state.result_target;
    match &state.result {
        Some(Ok(result)) => published(ui, target, result, theme),
        Some(Err(detail)) => {
            let text = format!(
                tr_remote!(publish_failed_fmt),
                target = target,
                detail = detail
            );
            banner(ui, IconKind::Error, &text, theme.danger, theme);
        }
        None => {}
    }
}

fn published(ui: &mut Ui, target: &str, result: &PublishResult, theme: &Theme) {
    let done = format!(tr_remote!(publish_done_fmt), target = target);
    banner(ui, IconKind::Check, &done, theme.ok, theme);
    ui.horizontal_wrapped(|ui| {
        if let Some(commit) = &result.commit {
            let text = format!(tr_remote!(publish_commit_fmt), commit = commit);
            ui.label(RichText::new(text).monospace().color(theme.text));
        }
        if let Some(branch) = &result.branch {
            let text = format!(tr_remote!(publish_branch_fmt), branch = branch);
            badge(ui, &text, theme.neutral, theme);
        }
        if let Some(url) = &result.pr_url {
            ui.hyperlink_to(tr_remote!(publish_open_pull_request), url)
                .on_hover_text(url);
        }
    });
}
