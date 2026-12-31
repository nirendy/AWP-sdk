use crate::guide_lookup::{self, prose};
use crate::icons::{IconKind, icon_button, paint_icon};
use crate::theme::{Theme, cr, lerp_color, with_alpha};
use crate::tutorial_steps::{Keys, TutorialStep};
use crate::widgets::{badge, meta, paint_left, pill_button};
use crate::{HelpEntry, LookupState, tr_tutorial};
use awp_spotlight::{CardResponse, Fit, Site, Spotlight};
use egui::{
    Align, Color32, Context, CursorIcon, FontId, Frame, Galley, Id, Key, KeyboardShortcut, LayerId,
    Layout, Margin, Pos2, Rect, Response, RichText, Role, ScrollArea, Sense, Shadow, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo,
};
use std::sync::Arc;

const TWO_COLUMNS: f32 = 560.0;
const ROOMY: f32 = 260.0;
const SLIM: f32 = 180.0;
const CAP: f32 = 20.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TutorialAction {
    Toggle,
    Lookup,
    Find,
    ChooseHelp(String),
    OpenPalette,
    Start,
    Restart,
    Go(TutorialStep),
    Back,
    Next,
    Show,
    Finish,
    Close,
}

pub struct TutorialPage<'a> {
    pub step: TutorialStep,
    pub done: &'a std::collections::HashSet<TutorialStep>,
    pub tour: &'a [TutorialStep],
    pub keys: &'a [Keys],
    pub page_keys: [Option<KeyboardShortcut>; 2],
    pub neighbours: [Option<TutorialStep>; 2],
    pub workspace: &'a [awp_core::Term],
    pub selected: Option<&'a awp_core::Term>,
    pub lookup: bool,
    pub help: &'a dyn Fn() -> Vec<HelpEntry>,
    pub is_scarce: bool,
    pub site: Site<'a>,
    pub drawer: Option<(LayerId, Rect)>,
}

pub fn tutorial_card_id() -> Id {
    Id::unique("awp-tutorial-card")
}

pub fn tutorial_view(
    ctx: &Context,
    page: &TutorialPage<'_>,
    lookup: &mut LookupState,
    theme: &Theme,
) -> Option<TutorialAction> {
    let scrim = match theme.dark {
        true => Color32::from_black_alpha(110),
        false => Color32::from_rgba_unmultiplied(20, 26, 40, 92),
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
        .inner_margin(Margin::same(12));
    let spotlight = Spotlight {
        id: tutorial_card_id(),
        site: page.site,
        drawer: page.drawer,
        frame,
        scrim,
        accent: theme.accent,
    };
    let content_key = (
        page.step,
        page.lookup,
        page.is_scarce,
        page.done.contains(&page.step),
    );
    spotlight.show(ctx, content_key, |ui, fit| {
        ui.style_mut().interaction.selectable_labels = false;
        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
        ui.visuals_mut().hyperlink_color = theme.accent;
        match page.lookup {
            true => guide_lookup::search_card(ui, page, lookup, fit, theme),
            false => contents(ui, page, fit, theme),
        }
    })
}

fn contents(
    ui: &mut Ui,
    page: &TutorialPage<'_>,
    fit: &Fit,
    theme: &Theme,
) -> CardResponse<Option<TutorialAction>> {
    if fit.is_bar {
        return CardResponse {
            inner: footer(ui, page, fit, theme),
            body_height: 0.0,
            visible_body_height: 0.0,
        };
    }
    let action = header(ui, page, fit, theme);
    let lesson = page.step.lesson();
    let title = |ui: &mut Ui| {
        let title = RichText::new(lesson.title.as_ref()).size(15.0).strong();
        prose(ui, title.color(theme.text), theme);
    };
    let explain = |ui: &mut Ui| {
        let what = RichText::new(lesson.what.as_ref()).color(theme.text);
        prose(ui, what, theme);
        for note in &lesson.notes {
            bullet(ui, note, theme);
        }
        guide_lookup::selected_term(ui, page);
    };
    let practice = |ui: &mut Ui| {
        let without = lesson.without.filter(|_| page.is_scarce);
        let text = without.unwrap_or(&lesson.attempt);
        attempt(ui, text, page.done.contains(&page.step), theme);
    };
    let guide = |ui: &mut Ui| {
        if fit.is_clipped {
            practice(ui);
        }
        caption(ui, tr_tutorial!(click), theme);
        let click = RichText::new(lesson.click.as_ref()).color(theme.text);
        prose(ui, click, theme);
        if !page.keys.is_empty() {
            caption(ui, tr_tutorial!(press), theme);
            keycaps(ui, page.keys, theme);
        }
        if !fit.is_clipped {
            practice(ui);
        }
    };
    let shown = ScrollArea::vertical()
        .id_salt(page.step)
        .max_height(fit.max_body_height)
        .min_scrolled_height(0.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if fit.width >= TWO_COLUMNS {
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
    CardResponse {
        inner: footer(ui, page, fit, theme).or(action),
        body_height: shown.content_size.y,
        visible_body_height: shown.inner_rect.height(),
    }
}

pub(crate) fn corner(
    ui: &mut Ui,
    page: &TutorialPage<'_>,
    theme: &Theme,
) -> Option<TutorialAction> {
    let mut action = None;
    let close = match page.lookup {
        true => tr_tutorial!(close),
        false => tr_tutorial!(close_hint),
    };
    if icon_button(ui, IconKind::Close, 22.0, false, close, theme).clicked() {
        action = Some(TutorialAction::Close);
    }
    let search = tr_tutorial!(lookup);
    if icon_button(ui, IconKind::Search, 22.0, page.lookup, search, theme).clicked() {
        action = Some(TutorialAction::Lookup);
    }
    action
}

fn header(
    ui: &mut Ui,
    page: &TutorialPage<'_>,
    fit: &Fit,
    theme: &Theme,
) -> Option<TutorialAction> {
    let (step, total) = page.progress();
    let mut action = None;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
        paint_icon(ui.painter(), rect, IconKind::Help, theme.accent, 1.5);
        progress(ui, page, theme);
        if fit.width >= TWO_COLUMNS {
            let width = ((ui.available_width() - 95.0) / total as f32 - 3.0).min(30.0);
            if width >= 16.0 {
                action = pills(ui, page, width, theme);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            action = corner(ui, page, theme).or(action.take());
        });
    });
    let size = Vec2::new(ui.available_width(), 3.0);
    let (track, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(track, cr(1.5), theme.stroke);
    let mut bar = track;
    bar.set_width(track.width() * step as f32 / total as f32);
    ui.painter().rect_filled(bar, cr(1.5), theme.accent);
    if fit.width < TWO_COLUMNS && ui.max_rect().height() >= SLIM {
        let gaps = 3.0 * (total as f32 - 1.0);
        let width = ((ui.available_width() - gaps) / total as f32).floor();
        action = pills(ui, page, width, theme).or(action);
    }
    action
}

fn progress(ui: &mut Ui, page: &TutorialPage<'_>, theme: &Theme) {
    let (step, total) = page.progress();
    let count = format!(tr_tutorial!(count_fmt), step = step, total = total);
    ui.label(meta(count, theme).strong());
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
        for (index, &step) in page.tour.iter().enumerate() {
            let number = index + 1;
            let is_done = page.done.contains(&step);
            let is_here = step == page.step;
            let size = Vec2::new(width, 22.0);
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            let name = format!(tr_tutorial!(jump_fmt), step = number, title = step.title());
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, is_here, &name));
            let tone = if is_done { theme.ok } else { theme.text_dim };
            let (fill, border, color) = match is_here {
                true => (with_alpha(theme.accent, 0.26), theme.accent, theme.text),
                false if is_done => (with_alpha(theme.ok, 0.14), with_alpha(theme.ok, 0.5), tone),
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
        prose(ui, meta(text, theme), theme);
    });
}

pub fn cap_text(ctx: &Context, cap: &KeyboardShortcut) -> String {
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
            let between = 3.0;
            let widths = faces.iter().map(|face| face.size().x + 12.0 + between);
            let width = widths.sum::<f32>() - between + 5.0 + label.size().x + 8.0;
            let (rect, response) = ui.allocate_exact_size(Vec2::new(width, CAP), Sense::hover());
            let spoken = [&caps.join(" "), group.label].join(" ");
            response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &spoken));
            let middle = rect.center().y;
            let mut left = rect.left();
            for face in faces {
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

fn page_key(
    ui: &mut Ui,
    button: Response,
    (cap, is_shown): (&Option<Arc<Galley>>, bool),
    theme: &Theme,
) -> Response {
    let Some(cap) = cap else { return button };
    if is_shown {
        let size = Vec2::new(cap.size().x + 12.0, CAP);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        keycap(ui, rect, cap.clone(), theme);
    }
    ui.ctx().accesskit_node_builder(button.id, |node| {
        node.set_keyboard_shortcut(cap.text());
    });
    button.on_hover_text(cap.text())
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
            prose(ui, RichText::new(text).color(theme.text), theme);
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

impl TutorialPage<'_> {
    fn index(&self) -> usize {
        self.tour
            .iter()
            .position(|step| *step == self.step)
            .unwrap_or(0)
    }

    fn progress(&self) -> (usize, usize) {
        (self.index() + 1, self.tour.len().max(1))
    }
}

fn footer(
    ui: &mut Ui,
    page: &TutorialPage<'_>,
    fit: &Fit,
    theme: &Theme,
) -> Option<TutorialAction> {
    let [previous, next] = page.neighbours;
    let mut action = None;
    let caps = page.page_keys.map(|key| {
        key.map(|key| {
            let text = cap_text(ui.ctx(), &key);
            let font = FontId::proportional(11.0);
            ui.painter().layout_no_wrap(text, font, theme.text)
        })
    });
    let gap = 12.0 + ui.spacing().item_spacing.x;
    let taken: f32 = caps.iter().flatten().map(|cap| cap.size().x + gap).sum();
    let width = match fit.is_bar {
        true => 0.0,
        false => ui.available_width(),
    };
    let has_caps = width - taken >= SLIM;
    let width = if has_caps { width - taken } else { width };
    if !fit.is_bar {
        ui.add_space(2.0);
    }
    ui.horizontal(|ui| {
        if fit.is_bar {
            progress(ui, page, theme);
        }
        ui.add_enabled_ui(previous.is_some(), |ui| {
            let face = (IconKind::Back, tr_tutorial!(back));
            let button = step_button(ui, face, (width, false), theme);
            if page_key(ui, button, (&caps[0], has_caps), theme).clicked() {
                action = Some(TutorialAction::Back);
            }
        });
        let face = (IconKind::Vision, tr_tutorial!(show));
        let show = step_button(ui, face, (width, false), theme);
        if show.on_hover_text(tr_tutorial!(show_hint)).clicked() {
            action = Some(TutorialAction::Show);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if fit.is_bar {
                action = corner(ui, page, theme).or(action.take());
            }
            let (face, next) = match next {
                Some(_) => (
                    (IconKind::Forward, tr_tutorial!(next)),
                    TutorialAction::Next,
                ),
                None => (
                    (IconKind::Check, tr_tutorial!(finish)),
                    TutorialAction::Finish,
                ),
            };
            let button = step_button(ui, face, (width, true), theme);
            if page_key(ui, button, (&caps[1], has_caps), theme).clicked() {
                action = Some(next);
            }
        });
    });
    action
}
