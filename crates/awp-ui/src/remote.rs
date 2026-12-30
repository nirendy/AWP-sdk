use crate::icons::{IconKind, paint_icon};
use crate::theme::{Theme, cr, with_alpha};
use crate::widgets::{badge, badge_text, meta, paint_badge, paint_left};
use crate::{UiEvent, labels, tr_remote, tr_views};
use awp_core::{RemoteSourceStatus, Scope, SyncState, WorkspaceSnapshot};
use egui::{
    Color32, CursorIcon, FontId, Label, Response, RichText, Role, Sense, Stroke, StrokeKind, Ui,
    Vec2, WidgetInfo,
};

const SHORT_REVISION: usize = 8;

pub(crate) fn short_revision(revision: &str) -> String {
    revision
        .trim_matches('"')
        .chars()
        .take(SHORT_REVISION)
        .collect()
}

pub(crate) fn state_color(state: &SyncState, theme: &Theme) -> Color32 {
    match state {
        SyncState::Connected => theme.ok,
        SyncState::Syncing => theme.accent,
        SyncState::Offline { .. } => theme.warn,
        SyncState::Idle => theme.text_dim,
    }
}

pub(crate) fn status_text(status: &RemoteSourceStatus) -> String {
    let mut parts = vec![status.label.clone()];
    if status.state != SyncState::Connected {
        parts.push(labels::sync_state(&status.state).to_owned());
    }
    parts.extend(status.revision.as_deref().map(short_revision));
    parts.push(status.file_count.to_string());
    parts.join(" · ")
}

pub fn remote_status_pill(ui: &mut Ui, status: &RemoteSourceStatus, theme: &Theme) -> Response {
    let color = state_color(&status.state, theme);
    let text = status_text(status);
    let galley = ui.painter().layout_no_wrap(
        text.clone(),
        FontId::proportional(11.0),
        badge_text(color, theme),
    );
    let size = Vec2::new(galley.size().x + 28.0, 22.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
    let painter = ui.painter();
    painter.rect(
        rect,
        cr(rect.height() * 0.5),
        with_alpha(color, 0.16),
        Stroke::new(1.0_f32, with_alpha(color, 0.35)),
        StrokeKind::Inside,
    );
    let left = rect.left_center();
    painter.circle_filled(left + Vec2::new(11.0, 0.0), 3.2, color);
    paint_left(painter, left + Vec2::new(19.0, 0.0), galley);
    response.on_hover_ui(|ui| status_detail(ui, status, theme))
}

fn status_detail(ui: &mut Ui, status: &RemoteSourceStatus, theme: &Theme) {
    ui.set_max_width(420.0);
    ui.label(RichText::new(&status.label).strong().color(theme.text));
    let state = [
        labels::remote_kind(status.kind),
        labels::sync_state(&status.state),
    ];
    ui.label(meta(state.join(" · "), theme));
    ui.label(meta(
        format!(tr_remote!(file_count_fmt), count = status.file_count),
        theme,
    ));
    if let Some(revision) = &status.revision {
        ui.label(meta(
            format!(tr_remote!(source_revision_fmt), revision = revision),
            theme,
        ));
    }
    if let SyncState::Offline { detail } = &status.state {
        ui.add(Label::new(RichText::new(detail).color(theme.warn)).wrap());
    }
}

fn badge_button(ui: &mut Ui, text: &str, color: Color32, theme: &Theme) -> Response {
    let font = FontId::proportional(10.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, badge_text(color, theme));
    let size = galley.size() + Vec2::new(12.0, 4.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    paint_badge(ui.painter(), rect, galley, color);
    if response.hovered() || response.has_focus() {
        let stroke = Stroke::new(1.0_f32, color);
        let corner = cr(rect.height() * 0.5);
        ui.painter()
            .rect_stroke(rect, corner, stroke, StrokeKind::Inside);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn scope_badge(
    ui: &mut Ui,
    scope: &Scope,
    snapshot: &WorkspaceSnapshot,
    theme: &Theme,
) -> Option<UiEvent> {
    let text = labels::scope(scope, Some(snapshot));
    badge_button(ui, &text, scope_color(scope, theme), theme)
        .on_hover_text(tr_views!(open_scope))
        .clicked()
        .then(|| UiEvent::OpenScope(scope.clone()))
}

pub(crate) fn scope_color(scope: &Scope, theme: &Theme) -> Color32 {
    match scope {
        Scope::Workspace => theme.neutral,
        Scope::Global => theme.accent2,
        Scope::Project(_) => theme.accent,
        Scope::Adviser(_) => theme.ok,
        Scope::Loadout(_) => theme.warn,
    }
}

pub fn lock_badge(ui: &mut Ui, theme: &Theme) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
        paint_icon(ui.painter(), rect, IconKind::Lock, theme.warn, 1.4);
        badge(ui, tr_remote!(read_only), theme.warn, theme);
    })
    .response
    .on_hover_text(tr_remote!(read_only_hint))
}
