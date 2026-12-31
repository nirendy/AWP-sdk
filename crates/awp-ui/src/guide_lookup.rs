use crate::icons::{IconKind, paint_icon};
use crate::theme::{Theme, cr, with_alpha};
use crate::tutorial_view::corner;
use crate::widgets::{named_search_field, pill_button};
use crate::{Concept, TutorialAction, TutorialPage, TutorialStep, tr, tr_tutorial};
use awp_core::Term;
use awp_spotlight::{CardResponse, Fit};
use egui::collapsing_header::{CollapsingHeader, CollapsingState};
use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{
    Align, Context, FocusDirection, Frame, Id, Key, LayerId, Layout, Margin, Modifiers, Order,
    RichText, ScrollArea, Sense, Stroke, Ui, Vec2,
};

mod prose;

pub(crate) use prose::prose;

const TALLEST: f32 = 360.0;
const TIGHT: f32 = 180.0;

pub struct HelpEntry {
    pub key: String,
    pub group: &'static str,
    pub label: &'static str,
    pub caps: Vec<String>,
    pub detail: String,
    pub step: Option<TutorialStep>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LookupState {
    pub query: String,
    pub selected: usize,
    pub focus: bool,
    generation: u64,
    down: usize,
    up: usize,
    enter: bool,
}

impl LookupState {
    pub fn reset(&mut self) {
        *self = Self {
            focus: true,
            generation: self.generation + 1,
            ..Self::default()
        };
    }

    fn field_id(&self) -> Id {
        let card = crate::tutorial_card_id();
        card.with(("lookup", self.generation))
    }

    pub fn read(&mut self, ctx: &Context) {
        cycle_focus(ctx);
        let focused = ctx.memory(|memory| memory.focused());
        if !self.focus && focused.is_some_and(|id| id != self.field_id()) {
            return;
        }
        ctx.input_mut(|input| {
            self.up = input.count_and_consume_key(Modifiers::NONE, Key::ArrowUp);
            self.down = input.count_and_consume_key(Modifiers::NONE, Key::ArrowDown);
            self.enter = input.consume_key(Modifiers::NONE, Key::Enter);
        });
    }

    fn step(&mut self, count: usize) -> bool {
        let (down, up) = (std::mem::take(&mut self.down), std::mem::take(&mut self.up));
        let start = self.selected.min(count.saturating_sub(1)) + down;
        self.selected = match count {
            0 => 0,
            _ => (start + count - up % count) % count,
        };
        down + up > 0
    }
}

fn cycle_focus(ctx: &Context) {
    let (back, ahead) = ctx.input_mut(|input| {
        let back = input.count_and_consume_key(Modifiers::SHIFT, Key::Tab);
        (back, input.count_and_consume_key(Modifiers::NONE, Key::Tab))
    });
    if back + ahead == 0 {
        return;
    }
    let card = LayerId::new(Order::Foreground, crate::tutorial_card_id());
    let stops: Vec<_> = ctx.viewport(|viewport| {
        let widgets = viewport.prev_pass.widgets.get_layer(card);
        let stops = widgets.filter(|widget| widget.enabled && widget.sense.is_focusable());
        stops.map(|widget| widget.id).collect()
    });
    ctx.memory_mut(|memory| {
        memory.move_focus(FocusDirection::None);
        let count = stops.len();
        if count == 0 {
            return;
        }
        let here = stops.iter().position(|id| memory.has_focus(*id));
        let start = here.map_or(ahead.saturating_sub(1), |here| here + ahead);
        memory.request_focus(stops[(start + count - back % count) % count]);
    });
}

fn follow_focus(ui: &Ui) {
    let focused = ui.memory(|memory| memory.focused());
    let focused = focused.and_then(|id| ui.ctx().read_response(id));
    let area = ui.min_rect();
    if let Some(item) = focused.filter(|item| item.gained_focus() && area.contains_rect(item.rect))
    {
        item.scroll_to_me(None);
    }
}

pub(crate) fn selected_term(ui: &mut Ui, page: &TutorialPage<'_>) {
    if let Some(term) = page.selected {
        ui.weak(tr_tutorial!(workspace_terms));
        ui.push_id(&term.id, |ui| {
            collapsing(ui, &term.label, false, |ui| workspace_term(ui, term));
        });
    }
}

fn workspace_term(ui: &mut Ui, term: &Term) {
    ui.weak(term.id.as_str());
    ui.label(&term.definition);
    if !term.avoid.is_empty() {
        ui.weak(tr!(field_avoid));
        ui.label(term.avoid.join(", "));
    }
}

fn collapsing(ui: &mut Ui, label: &str, toggles: bool, body: impl FnOnce(&mut Ui)) {
    let state = CollapsingState::load(ui.ctx(), ui.make_persistent_id(label));
    let is_open = state.is_some_and(|state| state.is_open());
    CollapsingHeader::new(label)
        .id_salt(label)
        .open(toggles.then_some(!is_open))
        .show(ui, body);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Exact,
    Prefix,
    Label,
    Body,
}

struct Query {
    text: String,
    words: Vec<String>,
}

impl Query {
    fn new(text: &str) -> Self {
        let words: Vec<_> = text
            .to_lowercase()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        Self {
            text: words.join(" "),
            words,
        }
    }

    fn rank<'a>(
        &self,
        label: &str,
        caps: &[String],
        body: impl IntoIterator<Item = &'a str>,
    ) -> Option<Rank> {
        let label = label.to_lowercase();
        let mut texts: Vec<_> = caps.iter().map(|cap| cap.to_lowercase()).collect();
        if label == self.text || texts.contains(&self.text) {
            return Some(Rank::Exact);
        }
        if label.starts_with(&self.text) {
            return Some(Rank::Prefix);
        }
        if self.words.iter().all(|word| label.contains(word)) {
            return Some(Rank::Label);
        }
        texts.extend(body.into_iter().map(str::to_lowercase));
        texts.push(label);
        let is_held = |word: &String| texts.iter().any(|text| text.contains(word));
        self.words.iter().all(is_held).then_some(Rank::Body)
    }
}

#[derive(Clone, Copy)]
enum Target<'a> {
    Lesson(TutorialStep),
    Product(Concept),
    Workspace(&'a Term),
    Help(&'a HelpEntry),
}

struct Hit<'a> {
    group: &'static str,
    rank: Rank,
    target: Target<'a>,
}

fn find<'a>(page: &TutorialPage<'a>, help: &'a [HelpEntry], query: &str) -> Vec<Hit<'a>> {
    let query = Query::new(query);
    let lessons = page.tour.iter().map(|&step| {
        let lesson = step.lesson();
        let body = [&lesson.what, &lesson.click, &lesson.attempt];
        let body = body.into_iter().chain(&lesson.notes).map(AsRef::as_ref);
        let rank = query.rank(&lesson.title, &[], body.chain(lesson.without));
        (tr_tutorial!(lessons), rank, Target::Lesson(step))
    });
    let product = Concept::ALL.iter().map(|&term| {
        let (label, definition) = term.text();
        let symbol = term.kind().map(|kind| kind.as_str());
        let rank = query.rank(label, &[], [definition].into_iter().chain(symbol));
        (tr_tutorial!(product_terms), rank, Target::Product(term))
    });
    let workspace = page.workspace.iter().map(|term| {
        let body = [term.id.as_str(), &term.symbol, &term.definition];
        let names = term.avoid.iter().chain(&term.related).map(String::as_str);
        let rank = query.rank(&term.label, &[], body.into_iter().chain(names));
        (tr_tutorial!(workspace_terms), rank, Target::Workspace(term))
    });
    let help = help.iter().map(|entry| {
        let rank = query.rank(entry.label, &entry.caps, [entry.detail.as_str()]);
        (entry.group, rank, Target::Help(entry))
    });
    let mut found: Vec<_> = lessons
        .chain(product)
        .chain(workspace)
        .chain(help)
        .filter_map(|(group, rank, target)| {
            rank.map(|rank| Hit {
                group,
                rank,
                target,
            })
        })
        .collect();
    for group in found.chunk_by_mut(|a, b| a.group == b.group) {
        group.sort_by_key(|hit| hit.rank);
    }
    found
}

pub(crate) fn search_card(
    ui: &mut Ui,
    page: &TutorialPage<'_>,
    state: &mut LookupState,
    fit: &Fit,
    theme: &Theme,
) -> CardResponse<Option<TutorialAction>> {
    let is_tight = fit.room < TIGHT;
    let mut has_moved = state.focus;
    let mut action = None;
    ui.horizontal(|ui| {
        if !is_tight {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            paint_icon(ui.painter(), rect, IconKind::Search, theme.accent, 1.5);
            let title = RichText::new(tr_tutorial!(lookup)).size(15.0).strong();
            ui.label(title.color(theme.text));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            action = corner(ui, page, theme);
            if is_tight {
                has_moved |= field(ui, state, theme);
            }
        });
    });
    if !is_tight {
        has_moved |= field(ui, state, theme);
    }
    let help = (page.help)();
    let found = find(page, &help, &state.query);
    has_moved |= state.step(found.len());
    let enter = std::mem::take(&mut state.enter);
    let mut area = ScrollArea::vertical()
        .id_salt("lookup")
        .max_height(fit.max_body_height)
        .min_scrolled_height(0.0)
        .auto_shrink([false, true]);
    if has_moved && state.selected == 0 {
        area = area.vertical_scroll_offset(0.0);
    }
    let shown = area.show(ui, |ui| {
        let chosen = match found.is_empty() {
            true => no_results(ui, theme),
            false => results(ui, page, &found, (state.selected, has_moved, enter), theme),
        };
        let back = is_tight.then(|| back(ui, theme)).flatten();
        follow_focus(ui);
        chosen.or(back)
    });
    let footer = (!is_tight).then(|| back(ui, theme)).flatten();
    CardResponse {
        inner: footer.or(shown.inner).or(action),
        body_height: shown.content_size.y.min(TALLEST),
        visible_body_height: shown.inner_rect.height(),
    }
}

fn field(ui: &mut Ui, state: &mut LookupState, theme: &Theme) -> bool {
    let id = state.field_id();
    if state.focus {
        let mut edit = TextEditState::load(ui.ctx(), id).unwrap_or_default();
        let end = CCursor::new(state.query.chars().count());
        let all = CCursorRange::two(CCursor::default(), end);
        edit.cursor.set_char_range(Some(all));
        edit.store(ui.ctx(), id);
        ui.memory_mut(|memory| memory.request_focus(id));
    }
    let width = (ui.available_width() - 18.0).max(0.0);
    let hint = (tr_tutorial!(search_hint), width);
    let field = named_search_field(ui, id, &mut state.query, hint, theme);
    if state.focus {
        state.focus = !field.has_focus();
        ui.ctx().request_repaint();
    }
    if field.changed() {
        state.selected = 0;
    }
    field.changed()
}

fn back(ui: &mut Ui, theme: &Theme) -> Option<TutorialAction> {
    let label = tr_tutorial!(back_to_lesson);
    let button = pill_button(ui, Some(IconKind::Back), label, false, theme);
    button.clicked().then_some(TutorialAction::Lookup)
}

fn no_results(ui: &mut Ui, theme: &Theme) -> Option<TutorialAction> {
    ui.strong(tr_tutorial!(no_results));
    ui.label(tr_tutorial!(no_results_hint));
    let label = tr_tutorial!(open_palette);
    let button = pill_button(ui, Some(IconKind::Palette), label, false, theme);
    button.clicked().then_some(TutorialAction::OpenPalette)
}

fn results(
    ui: &mut Ui,
    page: &TutorialPage<'_>,
    found: &[Hit<'_>],
    (selected, has_moved, enter): (usize, bool, bool),
    theme: &Theme,
) -> Option<TutorialAction> {
    let mut action = None;
    let mut group = None;
    for (index, hit) in found.iter().enumerate() {
        if group.replace(hit.group) != Some(hit.group) {
            ui.label(RichText::new(hit.group).strong().color(theme.text_dim));
        }
        let is_here = index == selected;
        let is_chosen = is_here && enter;
        let (fill, line) = match is_here {
            true => (0.08, 0.6),
            false => (0.0, 0.0),
        };
        let row = Frame::new()
            .fill(with_alpha(theme.accent, fill))
            .stroke(Stroke::new(1.0_f32, with_alpha(theme.accent, line)))
            .corner_radius(cr(6.0))
            .inner_margin(Margin::symmetric(5, 2))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                result(ui, page, (hit.target, is_chosen), theme)
            });
        if is_here && (has_moved || enter) {
            row.response.scroll_to_me(None);
        }
        action = row.inner.or(action);
    }
    action
}

fn lesson_link(ui: &mut Ui, step: TutorialStep, theme: &Theme) -> Option<TutorialAction> {
    let label = format!(tr_tutorial!(lesson_link_fmt), title = step.title());
    let text = RichText::new(label).size(11.0).underline();
    let link = ui.link(text.color(theme.text_dim));
    link.clicked().then_some(TutorialAction::Go(step))
}

fn result(
    ui: &mut Ui,
    page: &TutorialPage<'_>,
    (target, is_chosen): (Target<'_>, bool),
    theme: &Theme,
) -> Option<TutorialAction> {
    let mut action = None;
    match target {
        Target::Lesson(step) => {
            if ui.link(step.title().as_ref()).clicked() || is_chosen {
                action = Some(TutorialAction::Go(step));
            }
        }
        Target::Product(term) => {
            let (label, definition) = term.text();
            ui.push_id(term, |ui| {
                collapsing(ui, label, is_chosen, |ui| {
                    ui.label(definition);
                    for &step in page.tour {
                        if step.lesson().concepts().contains(&term) {
                            action = lesson_link(ui, step, theme).or(action.take());
                        }
                    }
                });
            });
        }
        Target::Workspace(term) => {
            ui.push_id(&term.id, |ui| {
                collapsing(ui, &term.label, is_chosen, |ui| workspace_term(ui, term));
            });
        }
        Target::Help(entry) => {
            ui.horizontal_wrapped(|ui| {
                if ui.link(entry.label).clicked() || is_chosen {
                    action = Some(TutorialAction::ChooseHelp(entry.key.clone()));
                }
                if !entry.detail.is_empty() {
                    ui.weak(&entry.detail);
                }
                if let Some(step) = entry.step {
                    action = lesson_link(ui, step, theme).or(action.take());
                }
            });
        }
    }
    action
}
