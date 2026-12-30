use crate::UiEvent;
use crate::facts::Link;
use crate::icons::{IconKind, paint_icon};
use crate::theme::{Theme, cr, lerp_color, with_alpha};
use crate::widgets::{elided, paint_left};
use egui::{
    Align2, Color32, CursorIcon, FontId, Pos2, Rect, Role, ScrollArea, Sense, Stroke, StrokeKind,
    Ui, Vec2, WidgetInfo,
};

const TILE: Vec2 = Vec2::new(148.0, 54.0);
const NAME_WIDTH: f32 = 210.0;
const COLUMN_WIDTH: f32 = 104.0;
const ROW_HEIGHT: f32 = 25.0;

pub(crate) struct Tile<'a> {
    pub icon: IconKind,
    pub label: &'a str,
    pub count: usize,
    pub color: Color32,
    pub event: Option<UiEvent>,
}

pub(crate) fn tiles(ui: &mut Ui, tiles: Vec<Tile<'_>>, theme: &Theme) -> Option<UiEvent> {
    let mut event = None;
    ui.horizontal_wrapped(|ui| {
        for tile in tiles {
            let is_link = tile.event.is_some();
            let sense = if is_link {
                Sense::click()
            } else {
                Sense::hover()
            };
            let (rect, response) = ui.allocate_exact_size(TILE, sense);
            let role = if is_link { Role::Button } else { Role::Label };
            response.widget_info(|| WidgetInfo::labeled(role, ui.is_enabled(), tile.label));
            let is_lit = is_link && (response.hovered() || response.has_focus());
            let border = if is_lit { tile.color } else { theme.stroke };
            let painter = ui.painter();
            painter.rect(
                rect,
                cr(9.0),
                theme.surface,
                Stroke::new(1.0_f32, border),
                StrokeKind::Inside,
            );
            let icon = Rect::from_center_size(
                Pos2::new(rect.left() + 20.0, rect.center().y),
                Vec2::splat(16.0),
            );
            paint_icon(painter, icon, tile.icon, tile.color, 1.4);
            let left = rect.left() + 38.0;
            painter.text(
                Pos2::new(left, rect.top() + 18.0),
                Align2::LEFT_CENTER,
                tile.count,
                FontId::proportional(17.0),
                theme.text,
            );
            let width = rect.right() - left - 6.0;
            let font = FontId::proportional(11.0);
            let label = elided(painter, tile.label, font, theme.text_dim, width);
            paint_left(painter, Pos2::new(left, rect.top() + 38.0), label);
            if is_link {
                let response = response.on_hover_cursor(CursorIcon::PointingHand);
                if response.on_hover_text(tile.label).clicked() {
                    event = tile.event;
                }
            }
        }
    });
    event
}

pub(crate) struct MatrixRow {
    pub link: Link,
    pub cells: Vec<bool>,
}

fn name(
    ui: &mut Ui,
    link: &Link,
    (rect, is_centered): (Rect, bool),
    theme: &Theme,
) -> Option<UiEvent> {
    let id = ui.make_persistent_id(("matrix", &link.label, rect.left() as i32, rect.top() as i32));
    let is_link = link.event.is_some();
    let sense = if is_link {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    let role = if is_link { Role::Link } else { Role::Label };
    response.widget_info(|| WidgetInfo::labeled(role, ui.is_enabled(), &link.label));
    let color = match is_link && (response.hovered() || response.has_focus()) {
        true => theme.accent,
        false if is_link => theme.text,
        false => theme.text_dim,
    };
    let font = FontId::proportional(12.0);
    let galley = elided(ui.painter(), &link.label, font, color, rect.width() - 10.0);
    let left = match is_centered {
        true => rect.center().x - galley.size().x * 0.5,
        false => rect.left() + 6.0,
    };
    paint_left(ui.painter(), Pos2::new(left, rect.center().y), galley);
    let hint = [link.label.as_str(), link.hint.as_str()];
    let hint: Vec<_> = hint.into_iter().filter(|text| !text.is_empty()).collect();
    let response = response.on_hover_text(hint.join("\n"));
    if !is_link {
        return None;
    }
    let is_chosen = response.on_hover_cursor(CursorIcon::PointingHand).clicked();
    link.event.clone().filter(|_| is_chosen)
}

pub(crate) fn matrix(
    ui: &mut Ui,
    salt: &str,
    (columns, rows): (&[Link], &[MatrixRow]),
    theme: &Theme,
) -> Option<UiEvent> {
    let mut event = None;
    let area = ScrollArea::horizontal().id_salt(("matrix", salt));
    area.auto_shrink([false, true]).show(ui, |ui| {
        let width = NAME_WIDTH + columns.len() as f32 * COLUMN_WIDTH;
        let size = Vec2::new(width, (rows.len() + 1) as f32 * ROW_HEIGHT);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let cell = |row: usize, column: usize| {
            let left = rect.left() + NAME_WIDTH + column as f32 * COLUMN_WIDTH;
            let pos = Pos2::new(left, rect.top() + row as f32 * ROW_HEIGHT);
            Rect::from_min_size(pos, Vec2::new(COLUMN_WIDTH, ROW_HEIGHT))
        };
        for (place, link) in columns.iter().enumerate() {
            event = name(ui, link, (cell(0, place), true), theme).or(event.take());
        }
        for (place, row) in rows.iter().enumerate() {
            let pos = Pos2::new(rect.left(), rect.top() + (place + 1) as f32 * ROW_HEIGHT);
            let strip = Rect::from_min_size(pos, Vec2::new(width, ROW_HEIGHT));
            if !ui.is_rect_visible(strip) {
                continue;
            }
            if place % 2 == 0 {
                let fill = with_alpha(theme.surface_hi, 0.45);
                ui.painter().rect_filled(strip, cr(4.0), fill);
            }
            let label = Rect::from_min_size(pos, Vec2::new(NAME_WIDTH, ROW_HEIGHT));
            event = name(ui, &row.link, (label, false), theme).or(event.take());
            for (column, is_set) in row.cells.iter().enumerate() {
                let center = cell(place + 1, column).center();
                if *is_set {
                    ui.painter().circle_filled(center, 5.0, theme.accent);
                } else {
                    let color = lerp_color(theme.surface, theme.text_faint, 0.5);
                    ui.painter().circle_filled(center, 1.6, color);
                }
            }
        }
    });
    event
}
