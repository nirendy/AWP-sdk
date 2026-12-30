use crate::icons::{IconKind, paint_icon};
use crate::theme::Theme;
use crate::widgets::{badge, elided, paint_left};
use egui::{
    Color32, CursorIcon, FontId, Pos2, Rect, Response, Role, Sense, Ui, UiBuilder, Vec2, WidgetInfo,
};

pub fn hinted_badge(
    ui: &mut Ui,
    (text, color): (&str, Color32),
    hint: &str,
    theme: &Theme,
) -> Response {
    ui.scope(|ui| badge(ui, text, color, theme))
        .response
        .on_hover_text(hint)
}

pub(crate) fn cell(ui: &Ui, rect: Rect, text: &str, color: Color32) -> bool {
    let font = FontId::proportional(12.0);
    let galley = elided(ui.painter(), text, font, color, rect.width());
    let is_cut = galley.elided;
    paint_left(ui.painter(), rect.left_center(), galley);
    is_cut
}

pub(crate) fn split_row(row: Rect, widths: &[f32]) -> Vec<Rect> {
    let mut left = row.left();
    let cells = widths.iter().map(|width| {
        let start = Pos2::new(left, row.top());
        left += width;
        Rect::from_min_max(start, Pos2::new((left - 10.0).max(start.x), row.bottom()))
    });
    cells.collect()
}

pub(crate) fn columns_row(ui: &mut Ui, widths: &[f32], mut show: impl FnMut(&mut Ui, usize)) {
    let top = ui.cursor().min;
    let mut bottom = top.y;
    for (place, rect) in split_row(
        Rect::from_min_size(top, Vec2::new(ui.available_width(), 10.0)),
        widths,
    )
    .into_iter()
    .enumerate()
    {
        let space = Rect::from_min_size(rect.min, Vec2::new(rect.width(), f32::INFINITY));
        let shown = ui.scope_builder(UiBuilder::new().max_rect(space).id_salt(place), |ui| {
            ui.set_max_width(rect.width());
            show(ui, place);
        });
        bottom = bottom.max(shown.response.rect.bottom());
    }
    let used = Vec2::new(widths.iter().sum(), bottom - top.y);
    ui.advance_cursor_after_rect(Rect::from_min_size(top, used));
}

pub(crate) struct Heading<'a> {
    pub text: &'a str,
    pub hint: &'a str,
    pub order: Option<bool>,
}

pub(crate) fn heading(ui: &mut Ui, rect: Rect, item: &Heading<'_>, theme: &Theme) -> bool {
    let id = ui.make_persistent_id(("heading", item.text));
    let response = ui.interact(rect, id, Sense::CLICK);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, item.text));
    let color = match item.order.is_some() || response.hovered() {
        true => theme.text,
        false => theme.text_dim,
    };
    let font = FontId::proportional(11.5);
    let galley = elided(ui.painter(), item.text, font, color, rect.width() - 14.0);
    let end = rect.left() + galley.size().x;
    paint_left(ui.painter(), rect.left_center(), galley);
    if let Some(is_down) = item.order {
        let place = Pos2::new(end + 9.0, rect.center().y);
        let place = Rect::from_center_size(place, Vec2::splat(8.0));
        let icon = match is_down {
            true => IconKind::ChevronDown,
            false => IconKind::ChevronRight,
        };
        paint_icon(ui.painter(), place, icon, theme.accent, 1.4);
    }
    let is_clicked = response.clicked();
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if !item.hint.is_empty() {
        response.on_hover_text(item.hint);
    }
    is_clicked
}
