use crate::icons::{IconKind, icon_button, paint_icon};
use crate::theme::{Theme, cr, lerp_color, with_alpha};
use crate::tr_tutorial;
use crate::tutorial_place::{RING, Site, around, place};
use crate::tutorial_steps::{Keys, TutorialStep};
use crate::widgets::{badge, meta, paint_left, pill_button};
use egui::{
    Align, Area, Color32, Context, CursorIcon, FontId, Frame, Galley, Id, Key, KeyboardShortcut,
    Label, LayerId, Layout, Margin, Mesh, Order, Painter, Popup, Pos2, Rect, Response, RichText,
    Role, ScrollArea, Sense, Shadow, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};
use std::sync::Arc;

const TWO_COLUMNS: f32 = 560.0;
const ROOMY: f32 = 260.0;
const SLIM: f32 = 180.0;
const MARGIN: f32 = 12.0;
const CAP: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Heights {
    chrome: f32,
    body: f32,
}

struct Fit {
    is_wide: bool,
    is_clipped: bool,
    tallest: f32,
}

impl Default for Heights {
    fn default() -> Self {
        Self {
            chrome: 104.0,
            body: 140.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TutorialAction {
    Toggle,
    Start,
    Restart,
    Go(TutorialStep),
    Show,
    Finish,
    Close,
}

pub struct TutorialPage<'a> {
    pub step: TutorialStep,
    pub done: &'a [bool; TutorialStep::ALL.len()],
    pub is_scarce: bool,
    pub site: Site<'a>,
    pub drawer: Option<(LayerId, Rect)>,
}

pub fn tutorial_card_id() -> Id {
    Id::unique("awp-tutorial-card")
}

fn dim(painter: &Painter, area: Rect, holes: &[Rect], theme: &Theme) {
    let color = match theme.dark {
        true => Color32::from_black_alpha(110),
        false => Color32::from_rgba_unmultiplied(20, 26, 40, 92),
    };
    let mut mesh = Mesh::default();
    for panel in around(area, holes) {
        mesh.add_colored_rect(panel, color);
    }
    painter.add(Shape::mesh(mesh));
    for hole in holes {
        let glow = Stroke::new(4.0_f32, with_alpha(theme.accent, 0.28));
        painter.rect_stroke(*hole, cr(9.0), glow, StrokeKind::Outside);
        let line = Stroke::new(2.0_f32, theme.accent);
        painter.rect_stroke(*hole, cr(8.0), line, StrokeKind::Inside);
    }
}

fn spotlight(ctx: &Context, page: &TutorialPage<'_>, holes: &[Rect], theme: &Theme) {
    if holes.is_empty() {
        return;
    }
    let screen = ctx.content_rect();
    let scrim = LayerId::new(Order::Middle, Id::unique("awp-tutorial-scrim"));
    let covers = |rect: Rect| {
        holes
            .iter()
            .any(|hole| rect.expand(RING).contains_rect(*hole))
    };
    dim(&ctx.layer_painter(scrim), screen, holes, theme);
    if let Some((layer, rect)) = page.drawer.filter(|(_, rect)| covers(*rect)) {
        let painter = ctx.layer_painter(layer).with_clip_rect(rect.expand(RING));
        dim(&painter, rect, holes, theme);
    }
}

pub fn tutorial_view(
    ctx: &Context,
    page: &TutorialPage<'_>,
    theme: &Theme,
) -> Option<TutorialAction> {
    let id = tutorial_card_id();
    let key = |width: f32| id.with((page.step as u8, width.round() as i32));
    let known = |width: f32| -> Heights {
        ctx.data(|data| data.get_temp(key(width)))
            .unwrap_or_default()
    };
    let natural = |width: f32| {
        let known = known(width);
        known.chrome + known.body
    };
    let placement = place(&page.site, natural);
    spotlight(ctx, page, &placement.holes, theme);
    let card = placement.card;
    let before = known(card.width());
    let fit = Fit {
        is_wide: card.width() >= TWO_COLUMNS,
        is_clipped: natural(card.width()) > card.height() + 1.0,
        tallest: (card.height() - before.chrome).max(0.0),
    };
    let shadow = Shadow {
        offset: [0, 6],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(if theme.dark { 150 } else { 60 }),
    };
    let frame = Frame::new()
        .fill(theme.surface)
        .stroke(Stroke::new(1.0_f32, with_alpha(theme.accent, 0.65)))
        .corner_radius(cr(12.0))
        .shadow(shadow)
        .inner_margin(Margin::same(MARGIN as i8));
    let shown = Area::new(id)
        .order(Order::Foreground)
        .movable(false)
        .fade_in(false)
        .fixed_pos(card.min)
        .constrain_to(page.site.space())
        .show(ctx, |ui| {
            ui.style_mut().interaction.selectable_labels = false;
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            let content = |ui: &mut Ui| {
                ui.set_width(card.width() - 2.0 * MARGIN - 2.0);
                ui.set_max_height(card.height() - 2.0 * MARGIN - 2.0);
                contents(ui, page, &fit, theme)
            };
            frame.show(ui, content).inner
        });
    if page.drawer.is_some() && !Popup::is_any_open(ctx) {
        ctx.move_to_top(shown.response.layer_id);
    }
    let (action, body, shown_body) = shown.inner;
    let height = shown.response.rect.height();
    let after = Heights {
        chrome: height - shown_body,
        body,
    };
    if before != after {
        ctx.data_mut(|data| data.insert_temp(key(card.width()), after));
        ctx.request_repaint();
    }
    action
}

fn contents(
    ui: &mut Ui,
    page: &TutorialPage<'_>,
    fit: &Fit,
    theme: &Theme,
) -> (Option<TutorialAction>, f32, f32) {
    let action = header(ui, page, fit, theme);
    let lesson = page.step.lesson();
    let title = |ui: &mut Ui| {
        let title = RichText::new(lesson.title).size(15.0).strong();
        ui.add(Label::new(title.color(theme.text)).wrap());
    };
    let explain = |ui: &mut Ui| {
        let what = RichText::new(lesson.what).color(theme.text);
        ui.add(Label::new(what).wrap());
        for note in lesson.notes {
            bullet(ui, note, theme);
        }
    };
    let practice = |ui: &mut Ui| {
        let without = lesson.without.filter(|_| page.is_scarce);
        let text = without.unwrap_or(lesson.attempt);
        attempt(ui, text, page.done[page.step as usize], theme);
    };
    let guide = |ui: &mut Ui| {
        if fit.is_clipped {
            practice(ui);
        }
        caption(ui, tr_tutorial!(click), theme);
        let click = RichText::new(lesson.click).color(theme.text);
        ui.add(Label::new(click).wrap());
        caption(ui, tr_tutorial!(press), theme);
        keycaps(ui, lesson.keys, theme);
        if !fit.is_clipped {
            practice(ui);
        }
    };
    let shown = ScrollArea::vertical()
        .id_salt(("awp-tutorial", page.step as u8))
        .max_height(fit.tallest)
        .min_scrolled_height(0.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if fit.is_wide {
                ui.spacing_mut().item_spacing.x = 20.0;
                ui.columns(2, |columns| {
                    let left = Layout::top_down(Align::Min);
                    for column in columns.iter_mut() {
                        column.spacing_mut().item_spacing.x = 6.0;
                    }
                    columns[0].with_layout(left, |ui| {
                        title(ui);
                        explain(ui);
                    });
                    columns[1].with_layout(left, guide);
                });
            } else if fit.is_clipped {
                title(ui);
                guide(ui);
                explain(ui);
            } else {
                title(ui);
                explain(ui);
                guide(ui);
            }
        });
    let action = footer(ui, page.step, theme).or(action);
    (action, shown.content_size.y, shown.inner_rect.height())
}

fn header(
    ui: &mut Ui,
    page: &TutorialPage<'_>,
    fit: &Fit,
    theme: &Theme,
) -> Option<TutorialAction> {
    let total = TutorialStep::ALL.len();
    let step = page.step as usize + 1;
    let mut action = None;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
        paint_icon(ui.painter(), rect, IconKind::Help, theme.accent, 1.5);
        let count = format!(tr_tutorial!(count_fmt), step = step, total = total);
        ui.label(meta(count, theme).strong());
        if fit.is_wide {
            action = pills(ui, page, 30.0, theme);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let close = tr_tutorial!(close);
            if icon_button(ui, IconKind::Close, 22.0, false, close, theme).clicked() {
                action = Some(TutorialAction::Close);
            }
        });
    });
    let size = Vec2::new(ui.available_width(), 3.0);
    let (track, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(track, cr(1.5), theme.stroke);
    let mut bar = track;
    bar.set_width(track.width() * step as f32 / total as f32);
    ui.painter().rect_filled(bar, cr(1.5), theme.accent);
    if !fit.is_wide && !fit.is_clipped {
        let gaps = 3.0 * (total as f32 - 1.0);
        let width = ((ui.available_width() - gaps) / total as f32).floor();
        action = pills(ui, page, width, theme).or(action);
    }
    action
}

fn pills(
    ui: &mut Ui,
    page: &TutorialPage<'_>,
    width: f32,
    theme: &Theme,
) -> Option<TutorialAction> {
    let mut action = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for (step, is_done) in TutorialStep::ALL.into_iter().zip(page.done) {
            let number = step as usize + 1;
            let is_here = step == page.step;
            let size = Vec2::new(width, 22.0);
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            let name = format!(tr_tutorial!(jump_fmt), step = number, title = step.title());
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, is_here, &name));
            let tone = if *is_done { theme.ok } else { theme.text_dim };
            let (fill, border, color) = match is_here {
                true => (with_alpha(theme.accent, 0.26), theme.accent, theme.text),
                false if *is_done => (with_alpha(theme.ok, 0.14), with_alpha(theme.ok, 0.5), tone),
                false => (theme.surface_hi, theme.stroke, tone),
            };
            let is_near = response.hovered() || response.has_focus();
            let border = if is_near { theme.accent } else { border };
            let line = Stroke::new(1.0_f32, border);
            ui.painter()
                .rect(rect, cr(6.0), fill, line, StrokeKind::Inside);
            let font = FontId::proportional(11.0);
            let center = egui::Align2::CENTER_CENTER;
            ui.painter()
                .text(rect.center(), center, number, font, color);
            let response = response.on_hover_cursor(CursorIcon::PointingHand);
            if response.on_hover_text(name).clicked() {
                action = Some(TutorialAction::Go(step));
            }
        }
    });
    action
}

fn caption(ui: &mut Ui, text: &str, theme: &Theme) {
    ui.add_space(2.0);
    let text = RichText::new(text).size(11.0).strong();
    ui.label(text.color(theme.accent));
}

fn bullet(ui: &mut Ui, text: &str, theme: &Theme) {
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), Sense::hover());
        let center = Pos2::new(rect.left() + 3.0, rect.center().y);
        ui.painter().circle_filled(center, 2.0, theme.accent);
        ui.add(Label::new(meta(text, theme)).wrap());
    });
}

fn cap_text(ctx: &Context, cap: &KeyboardShortcut) -> String {
    let text = ctx.format_shortcut(cap);
    let key = cap.logical_key;
    let symbol = match key {
        Key::Backslash => "\\",
        Key::Comma => ",",
        Key::OpenBracket => "[",
        Key::CloseBracket => "]",
        _ => return text,
    };
    let start = text.strip_suffix(key.name());
    start.map_or(text.clone(), |start| [start, symbol].concat())
}

fn keycaps(ui: &mut Ui, groups: &[Keys], theme: &Theme) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        for group in groups {
            let caps = group.caps.iter().map(|cap| cap_text(ui.ctx(), cap));
            let caps: Vec<_> = caps.collect();
            let write = |text: &str, size: f32, color: Color32| {
                let font = FontId::proportional(size);
                ui.painter().layout_no_wrap(text.to_owned(), font, color)
            };
            let faces = caps.iter().map(|cap| write(cap, 11.0, theme.text));
            let faces: Vec<_> = faces.collect();
            let label = write(group.label, 11.5, theme.text_dim);
            let dash = group.is_range.then(|| write("–", 11.5, theme.text_dim));
            let between = dash.as_ref().map_or(3.0, |dash| dash.size().x + 6.0);
            let widths = faces.iter().map(|face| face.size().x + 12.0 + between);
            let width = widths.sum::<f32>() - between + 5.0 + label.size().x + 8.0;
            let (rect, response) = ui.allocate_exact_size(Vec2::new(width, CAP), Sense::hover());
            let spoken = [&caps.join(" "), group.label].join(" ");
            response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &spoken));
            let middle = rect.center().y;
            let mut left = rect.left();
            for (place, face) in faces.into_iter().enumerate() {
                let dash = dash.clone().filter(|_| place > 0);
                if let Some(dash) = dash {
                    paint_left(ui.painter(), Pos2::new(left - between + 3.0, middle), dash);
                }
                let size = Vec2::new(face.size().x + 12.0, CAP);
                keycap(
                    ui,
                    Rect::from_min_size(Pos2::new(left, rect.top()), size),
                    face,
                    theme,
                );
                left += size.x + between;
            }
            let place = Pos2::new(left - between + 5.0, middle);
            paint_left(ui.painter(), place, label);
        }
    });
}

fn keycap(ui: &Ui, rect: Rect, text: Arc<Galley>, theme: &Theme) {
    let painter = ui.painter();
    let edge = lerp_color(theme.stroke, theme.text_dim, 0.35);
    painter.rect_filled(rect, cr(5.0), edge);
    let face = Rect::from_min_max(rect.min, rect.max - Vec2::new(0.0, 1.5));
    let line = Stroke::new(1.0_f32, edge);
    painter.rect(face, cr(5.0), theme.surface_hi, line, StrokeKind::Inside);
    painter.galley(face.center() - text.size() * 0.5, text, theme.text);
}

fn attempt(ui: &mut Ui, text: &str, is_done: bool, theme: &Theme) {
    let color = if is_done { theme.ok } else { theme.accent };
    ui.add_space(2.0);
    Frame::new()
        .fill(with_alpha(color, 0.10))
        .stroke(Stroke::new(1.0_f32, with_alpha(color, 0.5)))
        .corner_radius(cr(8.0))
        .inner_margin(Margin::symmetric(9, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                let icon = if is_done {
                    IconKind::Check
                } else {
                    IconKind::Route
                };
                paint_icon(ui.painter(), rect, icon, color, 1.6);
                let title = RichText::new(tr_tutorial!(try_now)).size(11.5).strong();
                ui.label(title.color(theme.text));
                if is_done {
                    badge(ui, tr_tutorial!(done), theme.ok, theme);
                }
            });
            ui.add(Label::new(RichText::new(text).color(theme.text)).wrap());
        });
}

fn step_button(
    ui: &mut Ui,
    (icon, label): (IconKind, &str),
    (width, is_active): (f32, bool),
    theme: &Theme,
) -> Response {
    if width < SLIM {
        return icon_button(ui, icon, CAP + 6.0, is_active, label, theme);
    }
    let icon = (width >= ROOMY).then_some(icon);
    pill_button(ui, icon, label, is_active, theme)
}

fn footer(ui: &mut Ui, step: TutorialStep, theme: &Theme) -> Option<TutorialAction> {
    let mut action = None;
    let width = ui.available_width();
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        let previous = step.previous();
        ui.add_enabled_ui(previous.is_some(), |ui| {
            let face = (IconKind::Back, tr_tutorial!(back));
            if step_button(ui, face, (width, false), theme).clicked() {
                action = previous.map(TutorialAction::Go);
            }
        });
        let face = (IconKind::Vision, tr_tutorial!(show));
        let show = step_button(ui, face, (width, false), theme);
        if show.on_hover_text(tr_tutorial!(show_hint)).clicked() {
            action = Some(TutorialAction::Show);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (face, next) = match step.next() {
                Some(next) => (
                    (IconKind::Forward, tr_tutorial!(next)),
                    TutorialAction::Go(next),
                ),
                None => (
                    (IconKind::Check, tr_tutorial!(finish)),
                    TutorialAction::Finish,
                ),
            };
            if step_button(ui, face, (width, true), theme).clicked() {
                action = Some(next);
            }
        });
    });
    action
}
