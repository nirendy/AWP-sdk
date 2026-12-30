use crate::icons::{IconKind, paint_icon};
use crate::theme::{Theme, cr, lerp_color, with_alpha};
use crate::widgets::{elided, paint_left};
use egui::{
    Align, Color32, CursorIcon, FontId, Id, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind,
    Ui, Vec2, WidgetInfo,
};

pub const TREE_ROW: f32 = 26.0;
const FOLD: f32 = 18.0;
const INDENT: f32 = 12.0;

pub struct TreeItem<'a> {
    pub icon: IconKind,
    pub label: &'a str,
    pub trailing: Option<&'a str>,
    pub depth: u8,
    pub is_open: Option<bool>,
    pub is_active: bool,
    pub is_focused: bool,
    pub is_strong: bool,
}

pub struct TreeResponse {
    pub response: Response,
    pub folded: bool,
}

pub fn paint_focus(ui: &Ui, rect: Rect, theme: &Theme) {
    let stroke = Stroke::new(1.5_f32, theme.accent);
    ui.painter()
        .rect_stroke(rect, cr(6.0), stroke, StrokeKind::Inside);
}

pub(crate) fn fold_arrow(ui: &Ui, (id, center): (Id, Pos2), is_open: bool, theme: &Theme) -> bool {
    let rect = Rect::from_center_size(center, Vec2::splat(FOLD));
    let response = ui.interact(rect, id.with("fold"), Sense::CLICK);
    let icon = match is_open {
        true => IconKind::ChevronDown,
        false => IconKind::ChevronRight,
    };
    let color = match response.hovered() {
        true => theme.text,
        false => theme.text_dim,
    };
    paint_icon(ui.painter(), rect.shrink(4.5), icon, color, 1.5);
    response.clicked()
}

pub fn tree_row(ui: &mut Ui, id: Id, item: TreeItem<'_>, theme: &Theme) -> TreeResponse {
    let size = Vec2::new(ui.available_width().max(80.0), TREE_ROW);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui
        .interact(rect, id, Sense::CLICK)
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::selected(Role::TreeItem, true, item.is_active, item.label));
    let hover = ui
        .ctx()
        .animate_bool_with_time(id, response.hovered(), 0.10);
    let painter = ui.painter();
    let fill = match item.is_active {
        true => with_alpha(theme.accent, 0.18),
        false => with_alpha(theme.surface_hi, hover * 0.8),
    };
    painter.rect_filled(rect, cr(6.0), fill);
    if item.is_active {
        let bar = Rect::from_min_size(
            rect.left_top() + Vec2::new(0.0, 5.0),
            Vec2::new(3.0, rect.height() - 10.0),
        );
        painter.rect_filled(bar, cr(1.5), theme.accent);
    }
    if item.is_focused {
        paint_focus(ui, rect, theme);
    }
    let left = rect.left() + 4.0 + f32::from(item.depth) * INDENT;
    let center = rect.center().y;
    let folded = item.is_open.is_some_and(|is_open| {
        let place = Pos2::new(left + FOLD * 0.5, center);
        fold_arrow(ui, (id, place), is_open, theme)
    });
    let icon_center = Pos2::new(left + FOLD + 8.0, center);
    let icon = Rect::from_center_size(icon_center, Vec2::splat(13.0));
    let is_bright = item.is_active || item.is_strong;
    let color = match is_bright {
        true => theme.text,
        false => lerp_color(theme.text_dim, theme.text, hover),
    };
    let tone = match item.is_active {
        true => theme.accent,
        false => color,
    };
    paint_icon(painter, icon, item.icon, tone, 1.35);
    let start = icon.right() + 6.0;
    let mut right = rect.right() - 8.0;
    if let Some(trailing) = item.trailing.filter(|text| !text.is_empty()) {
        let space = (right - start) * 0.55;
        let font = FontId::proportional(11.0);
        let galley = elided(painter, trailing, font, theme.text_dim, space);
        right -= galley.size().x;
        paint_left(painter, Pos2::new(right, center), galley);
        right -= 8.0;
    }
    let font = FontId::proportional(12.5);
    let label = elided(painter, item.label, font, color, right - start);
    let is_cut = label.elided;
    paint_left(painter, Pos2::new(start, center), label);
    let response = match is_cut {
        true => response.on_hover_text(item.label),
        false => response,
    };
    TreeResponse { response, folded }
}

pub fn chrome_button(
    ui: &mut Ui,
    (icon, label): (Option<IconKind>, &str),
    (is_menu, width): (bool, f32),
    theme: &Theme,
) -> Response {
    let font = FontId::proportional(12.0);
    let icon_space = if icon.is_some() { 19.0 } else { 0.0 };
    let menu_space = if is_menu { 15.0 } else { 0.0 };
    let space = (width - 18.0 - icon_space - menu_space).max(12.0);
    let text = elided(ui.painter(), label, font, Color32::PLACEHOLDER, space);
    let size = Vec2::new(text.size().x + 18.0 + icon_space + menu_space, 26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.10);
    let painter = ui.painter();
    let border = match response.has_focus() {
        true => theme.accent,
        false => lerp_color(theme.stroke, theme.accent, hover * 0.6),
    };
    painter.rect(
        rect,
        cr(7.0),
        lerp_color(theme.surface, theme.surface_hi, hover),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    let color = lerp_color(theme.text_dim, theme.text, 0.5 + hover * 0.5);
    let mut left = rect.left() + 9.0;
    if let Some(icon) = icon {
        let place = Pos2::new(left + 6.5, rect.center().y);
        let place = Rect::from_center_size(place, Vec2::splat(13.0));
        paint_icon(painter, place, icon, color, 1.4);
        left += icon_space;
    }
    let pos = Pos2::new(left, rect.center().y - text.size().y * 0.5);
    let is_cut = text.elided;
    painter.galley(pos, text, color);
    if is_menu {
        let place = Pos2::new(rect.right() - 13.0, rect.center().y);
        let place = Rect::from_center_size(place, Vec2::splat(8.0));
        paint_icon(painter, place, IconKind::ChevronDown, color, 1.4);
    }
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    match is_cut {
        true => response.on_hover_text(label),
        false => response,
    }
}

pub fn status_item(ui: &mut Ui, (text, color): (&str, Color32), theme: &Theme) -> Response {
    let font = FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER);
    let size = Vec2::new(galley.size().x + 12.0, 20.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, cr(5.0), theme.surface_hi);
    }
    let pos = Align::Center.align_size_within_range(galley.size().y, rect.y_range());
    ui.painter()
        .galley(Pos2::new(rect.left() + 6.0, pos.min), galley, color);
    response.on_hover_cursor(CursorIcon::PointingHand)
}
