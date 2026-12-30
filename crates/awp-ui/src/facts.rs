use crate::icons::{IconKind, paint_icon};
use crate::theme::{Theme, cr, lerp_color, with_alpha};
use crate::view_filter::Index;
use crate::widgets::{badge, elided, paint_left, pill_button};
use crate::{UiEvent, tr_remote, tr_views};
use awp_core::{AnyEntityId, FileId, Scope, WorkspaceSnapshot};
use egui::{
    Align, Color32, CursorIcon, FontId, Layout, Pos2, Rect, Response, RichText, Role, Sense,
    Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};

const NAME_WIDTH: f32 = 116.0;
const CHIP_ROW: f32 = 26.0;
const CHIP_WIDTH: f32 = 280.0;

pub(crate) struct Link {
    pub label: String,
    pub icon: IconKind,
    pub color: Option<Color32>,
    pub hint: String,
    pub event: Option<UiEvent>,
}

impl Link {
    pub fn document(snapshot: &WorkspaceSnapshot, id: &FileId) -> Self {
        let document = snapshot.document(id);
        Self {
            label: document.map_or(id.as_str(), |item| &item.title).to_owned(),
            icon: IconKind::Document,
            color: None,
            hint: document.map_or(String::new(), |item| item.relative_path.clone()),
            event: document.map(|_| UiEvent::OpenDocument(id.clone())),
        }
    }

    pub fn symbol(index: &Index<'_>, id: &AnyEntityId) -> Self {
        let symbol = index.symbol(id);
        Self {
            label: index.label(id),
            icon: IconKind::for_symbol(id.kind()),
            color: None,
            hint: symbol.map_or(String::new(), |item| item.summary.clone()),
            event: symbol.map(|_| UiEvent::Select(id.clone())),
        }
    }

    pub fn tinted(self, color: Color32) -> Self {
        Self {
            color: Some(color),
            ..self
        }
    }
}

fn named(ui: &mut Ui, (name, height): (&str, f32), theme: &Theme, show: impl FnOnce(&mut Ui)) {
    ui.horizontal_top(|ui| {
        let left = ui.cursor().left();
        ui.spacing_mut().interact_size.y = height;
        let size = Vec2::new(NAME_WIDTH, height);
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.label(RichText::new(name).color(theme.text_faint));
        });
        ui.add_space((left + NAME_WIDTH - ui.cursor().left()).max(0.0));
        ui.vertical(show);
    });
}

pub(crate) fn row(ui: &mut Ui, name: &str, theme: &Theme, show: impl FnOnce(&mut Ui)) {
    named(ui, (name, CHIP_ROW), theme, show);
}

pub(crate) fn fact(ui: &mut Ui, name: &str, value: &str, theme: &Theme) {
    if !value.is_empty() {
        named(ui, (name, 0.0), theme, |ui| {
            ui.label(RichText::new(value).color(theme.text));
        });
    }
}

pub(crate) fn chip(ui: &mut Ui, link: &Link, color: Color32, theme: &Theme) -> Response {
    let font = FontId::proportional(12.0);
    let label = elided(ui.painter(), &link.label, font, theme.text, CHIP_WIDTH);
    let size = Vec2::new(label.size().x + 34.0, 24.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &link.label));
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.10);
    let painter = ui.painter();
    let border = if response.has_focus() {
        1.0
    } else {
        0.5 + hover * 0.4
    };
    painter.rect(
        rect,
        cr(12.0),
        with_alpha(color, 0.12 + hover * 0.14),
        Stroke::new(1.0_f32, with_alpha(color, border)),
        StrokeKind::Inside,
    );
    let center = rect.center().y;
    let icon = Rect::from_center_size(Pos2::new(rect.left() + 14.0, center), Vec2::splat(12.0));
    let tone = lerp_color(color, theme.text, 0.15);
    paint_icon(painter, icon, link.icon, tone, 1.3);
    paint_left(painter, Pos2::new(rect.left() + 25.0, center), label);
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if link.hint.is_empty() {
        response
    } else {
        response.on_hover_text(&link.hint)
    }
}

pub(crate) fn chips(ui: &mut Ui, links: Vec<Link>, theme: &Theme) -> Option<UiEvent> {
    let mut chosen = None;
    for link in links {
        if link.event.is_none() {
            let text = format!(tr_remote!(not_found_fmt), name = link.label);
            badge(ui, &text, theme.warn, theme);
        } else if let Some(color) = link.color {
            if chip(ui, &link, color, theme).clicked() {
                chosen = link.event;
            }
        } else {
            let button = pill_button(ui, Some(link.icon), &link.label, false, theme);
            let button = match link.hint.is_empty() {
                true => button,
                false => button.on_hover_text(&link.hint),
            };
            if button.clicked() {
                chosen = link.event;
            }
        }
    }
    chosen
}

pub(crate) fn links(ui: &mut Ui, name: &str, links: Vec<Link>, theme: &Theme) -> Option<UiEvent> {
    if links.is_empty() {
        return None;
    }
    let mut chosen = None;
    row(ui, name, theme, |ui| {
        chosen = ui.horizontal_wrapped(|ui| chips(ui, links, theme)).inner;
    });
    chosen
}

pub(crate) fn names(ui: &mut Ui, name: &str, values: &[String], theme: &Theme) {
    if !values.is_empty() {
        row(ui, name, theme, |ui| {
            ui.horizontal_wrapped(|ui| {
                for value in values {
                    badge(ui, value, theme.neutral, theme);
                }
            });
        });
    }
}

pub(crate) fn tenets(
    ui: &mut Ui,
    index: &Index<'_>,
    (served, strained): (&[AnyEntityId], &[AnyEntityId]),
    theme: &Theme,
) -> Option<UiEvent> {
    let mut event = None;
    for (name, ids, color) in [
        (tr_views!(serves), served, theme.ok),
        (tr_views!(strains), strained, theme.warn),
    ] {
        let items = ids.iter().map(|id| Link::symbol(index, id).tinted(color));
        event = links(ui, name, items.collect(), theme).or(event);
    }
    event
}

pub(crate) fn explore(
    ui: &mut Ui,
    (scope, kind): (&Scope, awp_core::SymbolKind),
    label: &str,
    theme: &Theme,
) -> Option<UiEvent> {
    let icon = IconKind::for_symbol(kind);
    pill_button(ui, Some(icon), label, false, theme)
        .clicked()
        .then(|| UiEvent::Explore {
            scope: scope.clone(),
            kind,
        })
}

pub fn lazily(
    ui: &mut Ui,
    salt: &str,
    show: impl FnOnce(&mut Ui) -> Option<UiEvent>,
) -> Option<UiEvent> {
    let id = ui.scope_id().with(("lazy", salt));
    let width = ui.available_width();
    let known = ui.data(|data| data.get_temp::<Vec2>(id));
    if let Some(size) = known.filter(|size| (size.x - width).abs() < 0.5)
        && !ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, size))
    {
        ui.allocate_space(size);
        return None;
    }
    let shown = ui.scope(show);
    let size = Vec2::new(width, shown.response.rect.height());
    ui.data_mut(|data| data.insert_temp(id, size));
    shown.inner
}

pub fn masonry(
    ui: &mut Ui,
    (count, min_width): (usize, f32),
    mut show: impl FnMut(&mut Ui, usize) -> Option<UiEvent>,
) -> Option<UiEvent> {
    let fit = (ui.available_width() / min_width).floor() as usize;
    let columns = fit.clamp(1, 4).min(count.max(1));
    let mut event = None;
    ui.columns(columns, |columns| {
        let width = columns.len();
        for index in 0..count {
            event = show(&mut columns[index % width], index).or(event.take());
        }
    });
    event
}
