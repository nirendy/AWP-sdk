use crate::chart::{Press, chart};
use crate::decision_map::DecisionMap;
use crate::facts::{Link, fact, lazily, links, masonry, tenets};
use crate::icons::IconKind;
use crate::markdown::markdown_preview;
use crate::reasons_view::{ReasonSort, ranked, sort_picker};
use crate::remote::scope_badge;
use crate::standing::{Standing, standing_badges};
use crate::theme::Theme;
use crate::view_filter::{Index, ViewFilter};
use crate::widgets::{badge, card, empty_state, meta, pill_button, search_field, section_header};
use crate::workflow_text::body;
use crate::{UiEvent, labels, tr, tr_relations, tr_remote, tr_views};
use awp_core::{AnyEntityId, Decision, DecisionId, DecisionStatus, WorkspaceSnapshot};
use egui::{RichText, Ui};
use std::collections::BTreeMap;

const CARD_WIDTH: f32 = 380.0;
const MAP_HEIGHT: f32 = 360.0;
const LINE_GUIDELINE: usize = 35;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DecisionFilter {
    #[default]
    All,
    Accepted,
    Proposed,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecisionState {
    pub filter: DecisionFilter,
    pub search: String,
    pub focus: Option<AnyEntityId>,
    pub is_map_hidden: bool,
    pub sort: ReasonSort,
}

impl DecisionFilter {
    fn holds(self, decision: &Decision) -> bool {
        match self {
            Self::All => true,
            Self::Accepted => decision.status == DecisionStatus::Accepted,
            Self::Proposed => decision.status == DecisionStatus::Proposed,
        }
    }
}

fn upstream<'a>(snapshot: &'a WorkspaceSnapshot, decision: &Decision) -> Vec<&'a Decision> {
    let names = decision.upstream.iter();
    names
        .filter_map(|name| snapshot.decision_named(&decision.module, name))
        .filter(|other| other.id != decision.id)
        .collect()
}

fn decision_card(
    ui: &mut Ui,
    (snapshot, today): (&WorkspaceSnapshot, &str),
    index: &Index<'_>,
    (decision, is_open): (&Decision, bool),
    theme: &Theme,
) -> Option<UiEvent> {
    let id = AnyEntityId::from(decision.id.clone());
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 24.0;
        let mut event = None;
        ui.horizontal_wrapped(|ui| {
            let icon = Some(IconKind::Decision);
            if pill_button(ui, icon, &decision.title, is_open, theme).clicked() {
                event = Some(UiEvent::Select(id.clone()));
            }
            let standing = Standing::from(decision);
            standing_badges(ui, &standing, today, theme);
            for (value, name) in [
                (standing.priority, tr_views!(priority_fmt)),
                (standing.confidence, tr_views!(confidence_fmt)),
            ] {
                if let Some(value) = value {
                    badge(
                        ui,
                        &name.replace("{value}", &value.to_string()),
                        theme.accent,
                        theme,
                    );
                }
            }
            if !decision.area.is_empty() {
                badge(ui, &decision.area, theme.accent2, theme);
            }
            let is_long = decision.body_lines > LINE_GUIDELINE;
            let text = format!(
                tr_views!(body_lines_fmt),
                count = decision.body_lines,
                limit = LINE_GUIDELINE
            );
            let color = if is_long { theme.warn } else { theme.neutral };
            badge(ui, &text, color, theme);
            let scope = index.scope(&id, &decision.span.file);
            event = scope_badge(ui, &scope, snapshot, theme).or(event.take());
        });
        ui.label(
            RichText::new(&decision.summary)
                .size(13.0)
                .color(theme.text),
        );
        let date = decision.review_by.as_deref().unwrap_or_default();
        fact(ui, tr_relations!(review_by), date, theme);
        let review = decision.review_trigger.as_deref().unwrap_or_default();
        fact(ui, tr_views!(review_when), review, theme);
        let sides = (&decision.serves[..], &decision.tensions[..]);
        event = tenets(ui, index, sides, theme).or(event);
        let above = decision.upstream.iter().map(|name| {
            let found = snapshot.decision_named(&decision.module, name);
            found.map_or_else(
                || Link {
                    label: name.clone(),
                    icon: IconKind::Decision,
                    color: None,
                    hint: String::new(),
                    event: None,
                },
                |other| Link::symbol(index, &other.id.clone().into()),
            )
        });
        event = links(ui, tr!(field_upstream), above.collect(), theme).or(event);
        ui.horizontal_wrapped(|ui| {
            if let Some(spec) = &decision.spec_file {
                let label = tr_views!(open_spec);
                if pill_button(ui, Some(IconKind::Document), label, false, theme).clicked() {
                    event = Some(UiEvent::OpenDocument(spec.clone()));
                }
            }
            let label = tr_remote!(open_source);
            if is_open && pill_button(ui, Some(IconKind::Code), label, false, theme).clicked() {
                event = Some(UiEvent::Reveal(decision.span.clone()));
            }
        });
        event
    })
}

pub fn decision_view(
    ui: &mut Ui,
    (snapshot, today): (&WorkspaceSnapshot, &str),
    id: &DecisionId,
    theme: &Theme,
) -> Option<UiEvent> {
    let decision = snapshot.decision(id)?;
    let index = Index::new(snapshot);
    let mut event = decision_card(ui, (snapshot, today), &index, (decision, true), theme);
    let above = upstream(snapshot, decision);
    let others = snapshot.decisions.iter();
    let below: Vec<_> = others
        .filter(|other| upstream(snapshot, other).iter().any(|item| item.id == *id))
        .collect();
    let map = DecisionMap::around(decision, (&above, &below), &index, theme);
    if !map.chart.lines.is_empty() {
        let center = map.place(&id.clone().into());
        let salt = (id.as_str(), tr_views!(decision_map));
        let press = chart(ui, salt, &map.chart, (center, f32::INFINITY), theme);
        if let Some(Press::Once(place) | Press::Twice(place)) = press
            && Some(place) != center
        {
            event = Some(UiEvent::Select(map.ids[place].clone()));
        }
    }
    if let Some(file) = snapshot.file(&decision.span.file) {
        card(ui, theme, |ui| {
            ui.set_width(ui.available_width());
            markdown_preview(ui, body(&file.content), theme);
        });
    }
    event
}

pub fn decision_overview(
    ui: &mut Ui,
    (snapshot, today): (&WorkspaceSnapshot, &str),
    filter: ViewFilter<'_>,
    state: &mut DecisionState,
    theme: &Theme,
) -> Option<UiEvent> {
    let index = Index::new(snapshot);
    let decisions = snapshot.decisions.iter();
    let held: Vec<_> = decisions
        .filter(|item| filter.holds_entity(&index, &item.id.clone().into(), &item.span.file))
        .collect();
    if held.is_empty() {
        let (title, hint) = (tr_views!(no_decisions), tr_views!(no_decisions_hint));
        empty_state(ui, IconKind::Decision, title, hint, theme);
        return None;
    }
    ui.horizontal_wrapped(|ui| {
        for (kind, title) in [
            (DecisionFilter::All, tr_views!(filter_all)),
            (DecisionFilter::Accepted, tr_views!(status_accepted)),
            (DecisionFilter::Proposed, tr_views!(status_proposed)),
        ] {
            let count = held.iter().filter(|item| kind.holds(item)).count();
            let label = [title, &count.to_string()].join(" · ");
            if pill_button(ui, None, &label, state.filter == kind, theme).clicked() {
                state.filter = kind;
            }
        }
        let hint = tr_views!(search_decisions);
        search_field(ui, &mut state.search, hint, 190.0, theme);
        ui.separator();
        let label = tr_views!(decision_map);
        let is_shown = !state.is_map_hidden;
        if pill_button(ui, Some(IconKind::Lineage), label, is_shown, theme).clicked() {
            state.is_map_hidden = is_shown;
        }
    });
    ui.horizontal_wrapped(|ui| sort_picker(ui, &mut state.sort, theme));
    let search = state.search.trim().to_lowercase();
    let shown: Vec<_> = held
        .into_iter()
        .filter(|item| state.filter.holds(item))
        .filter(|item| {
            let texts = [&item.title, &item.summary, &item.area];
            texts
                .iter()
                .any(|text| text.to_lowercase().contains(&search))
        })
        .collect();
    let mut event = None;
    let map = DecisionMap::overview(&shown, &index, theme);
    if !state.is_map_hidden && !map.chart.dots.is_empty() {
        ui.label(meta([&map.title(), tr_views!(map_hint)].join(" · "), theme));
        let center = state.focus.as_ref().and_then(|id| map.place(id));
        let salt = ("decisions", tr_views!(decision_map));
        match chart(ui, salt, &map.chart, (center, MAP_HEIGHT), theme) {
            Some(Press::Once(place)) => state.focus = Some(map.ids[place].clone()),
            Some(Press::Twice(place)) => event = Some(UiEvent::Select(map.ids[place].clone())),
            Some(Press::Empty) => state.focus = None,
            None => {}
        }
    }
    let focus = state.focus.as_ref();
    let is_near = |item: &Decision| {
        focus.is_none_or(|id| {
            let mut tenets = item.serves.iter().chain(&item.tensions);
            matches!(id, AnyEntityId::Decision(own) if *own == item.id)
                || tenets.any(|tenet| tenet == id)
        })
    };
    let near: Vec<_> = shown.into_iter().filter(|item| is_near(item)).collect();
    for (group, items) in ranked(near, state.sort, |item| Standing::from(*item)) {
        ui.add_space(6.0);
        let title = labels::approval_group(group);
        section_header(ui, IconKind::Decision, title, Some(items.len()), theme);
        let chosen = masonry(ui, (items.len(), CARD_WIDTH), |ui, place| {
            let item = items[place];
            lazily(ui, item.id.as_str(), |ui| {
                let shown = (snapshot, today);
                decision_card(ui, shown, &index, (item, false), theme)
            })
        });
        event = chosen.or(event);
    }
    event
}

pub(crate) fn area_counts<'a>(
    decisions: impl Iterator<Item = &'a Decision>,
) -> BTreeMap<&'a str, usize> {
    let mut areas = BTreeMap::new();
    for decision in decisions {
        *areas.entry(decision.area.as_str()).or_default() += 1;
    }
    areas
}
