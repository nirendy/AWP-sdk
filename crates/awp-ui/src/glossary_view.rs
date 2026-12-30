use crate::chart::{Press, chart};
use crate::facts::{Link, chips, lazily, masonry, row};
use crate::glossary_map::Concepts;
use crate::icons::IconKind;
use crate::reasons_view::{ReasonSort, ranked};
use crate::relations_view::{relation_row, usage_groups, usage_link};
use crate::remote::scope_color;
use crate::standing::{Standing, group_color};
use crate::theme::Theme;
use crate::view_filter::{Index, ViewFilter};
use crate::widgets::{
    badge, card, diagnostic_row, empty_state, meta, pill_button, search_field, section_header,
};
use crate::{UiEvent, labels, tr, tr_relations, tr_views};
use awp_core::{
    Diagnostic, DiagnosticCode, GlossaryUsages, RelationIndex, Scope, Term, TermId,
    WorkspaceSnapshot,
};
use egui::{Label, RichText, Ui};
use std::collections::{BTreeMap, HashMap};

const CARD_WIDTH: f32 = 340.0;
const MAP_HEIGHT: f32 = 330.0;
const LISTED: usize = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GlossaryFilter {
    #[default]
    All,
    WithHits,
    Proposed,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GlossaryState {
    pub filter: GlossaryFilter,
    pub search: String,
    pub focus: Option<TermId>,
    pub is_map_hidden: bool,
}

type Hits<'a> = HashMap<&'a TermId, Vec<&'a Diagnostic>>;

pub fn avoid_hits(snapshot: &WorkspaceSnapshot) -> Hits<'_> {
    let mut hits = Hits::new();
    for diagnostic in &snapshot.diagnostics {
        if let DiagnosticCode::GlossaryAvoidTerm { term_id, .. } = &diagnostic.code {
            hits.entry(term_id).or_default().push(diagnostic);
        }
    }
    hits
}

fn is_proposed(term: &Term) -> bool {
    let status = term.status.as_deref().unwrap_or_default();
    ["proposed", "draft", "candidate"].contains(&status.to_lowercase().as_str())
}

fn holds(term: &Term, search: &str) -> bool {
    let texts = [&term.label, &term.definition, &term.symbol];
    let mut texts = texts.into_iter().chain(&term.avoid).chain(&term.related);
    texts.any(|text| text.to_lowercase().contains(search))
}

struct Glossary<'a> {
    concepts: Concepts<'a>,
    hits: Hits<'a>,
    relations: &'a RelationIndex,
    snapshot: &'a WorkspaceSnapshot,
    theme: &'a Theme,
}

impl<'a> Glossary<'a> {
    fn new(
        (snapshot, relations): (&'a WorkspaceSnapshot, &'a RelationIndex),
        theme: &'a Theme,
    ) -> Self {
        Self {
            relations,
            concepts: Concepts::new(snapshot, &Index::new(snapshot)),
            hits: avoid_hits(snapshot),
            snapshot,
            theme,
        }
    }

    fn hit_count(&self, id: &TermId) -> usize {
        let found = self.hits.get(id).map_or(0, Vec::len);
        let usages = self.relations.glossary_usages(id);
        usages.map_or(found, |usages| usages.avoided_hits.len().max(found))
    }

    fn select(&self, place: usize) -> UiEvent {
        UiEvent::Select(self.concepts.terms[place].id.clone().into())
    }

    fn named(&self, from: usize, names: &[String], is_scoped: bool) -> Vec<Link> {
        let links = names.iter().map(|name| {
            let Some(place) = self.concepts.resolve(from, name) else {
                return Link {
                    label: name.clone(),
                    icon: IconKind::Term,
                    color: None,
                    hint: String::new(),
                    event: None,
                };
            };
            let term = self.concepts.terms[place];
            let scope = &self.concepts.scopes[place];
            let label = if is_scoped {
                [&labels::scope(scope, Some(self.snapshot)), &term.label]
                    .map(String::as_str)
                    .join(" · ")
            } else {
                term.label.clone()
            };
            Link {
                label,
                icon: match is_scoped {
                    true => IconKind::Import,
                    false => IconKind::Term,
                },
                color: Some(scope_color(scope, self.theme)),
                hint: term.definition.clone(),
                event: Some(self.select(place)),
            }
        });
        links.collect()
    }

    fn card(&self, ui: &mut Ui, place: usize, is_open: bool, listed: usize) -> Option<UiEvent> {
        let theme = self.theme;
        let term = self.concepts.terms[place];
        let hits = self.hits.get(&term.id).map_or(&[][..], Vec::as_slice);
        let hit_count = self.hit_count(&term.id);
        card(ui, theme, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 24.0;
            let mut event = None;
            ui.horizontal_wrapped(|ui| {
                if pill_button(ui, Some(IconKind::Term), &term.label, is_open, theme).clicked() {
                    event = Some(self.select(place));
                }
                let standing = Standing::from(term);
                let group = labels::approval_group(standing.group);
                badge(ui, group, group_color(standing.group, theme), theme);
                if !standing.status.is_empty() {
                    badge(ui, standing.status, theme.neutral, theme);
                }
                let count = format!(tr!(hits_fmt), count = hit_count);
                let color = if hit_count == 0 { theme.ok } else { theme.warn };
                badge(ui, &count, color, theme);
            });
            ui.label(RichText::new(&term.definition).size(13.0).color(theme.text));
            for (name, values, is_scoped) in [
                (tr_views!(related), &term.related, false),
                (tr_views!(imports), &term.imports, true),
            ] {
                if !values.is_empty() {
                    let links = self.named(place, values, is_scoped);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(meta(name, theme));
                        event = chips(ui, links, theme).or(event.take());
                    });
                }
            }
            if !term.avoid.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(meta(tr!(field_avoid), theme));
                    for word in &term.avoid {
                        badge(ui, word, theme.danger, theme);
                    }
                });
            }
            for hit in hits.iter().take(listed) {
                event = diagnostic_row(ui, hit, hit.span.file.as_str(), theme).or(event);
            }
            let shown = hits.len().min(listed);
            if hit_count > shown && !is_open {
                let more = format!(tr_views!(more_fmt), count = hit_count - shown);
                if pill_button(ui, None, &more, false, theme).clicked() {
                    event = Some(self.select(place));
                }
            }
            event
        })
    }

    fn map(
        &self,
        ui: &mut Ui,
        shown: &[usize],
        focus: &mut Option<TermId>,
        height: f32,
    ) -> Option<UiEvent> {
        let center = focus.as_ref().and_then(|id| self.concepts.position(id));
        let map = self.concepts.map(shown, center, self.theme);
        if map.chart.lines.is_empty() {
            let is_overview = height.is_finite();
            if is_overview {
                ui.label(meta(tr_views!(no_relations), self.theme));
            }
            return None;
        }
        let selected = focus.as_ref();
        let selected = selected.and_then(|id| map.terms.iter().position(|term| term == id));
        let salt = ("glossary", tr_views!(concept_map));
        match chart(ui, salt, &map.chart, (selected, height), self.theme)? {
            Press::Once(dot) => *focus = Some(map.terms[dot].clone()),
            Press::Twice(dot) => return Some(UiEvent::Select(map.terms[dot].clone().into())),
            Press::Empty => *focus = None,
        }
        None
    }
}

pub fn glossary_view(
    ui: &mut Ui,
    (snapshot, relations): (&WorkspaceSnapshot, &RelationIndex),
    filter: ViewFilter<'_>,
    state: &mut GlossaryState,
    theme: &Theme,
) -> Option<UiEvent> {
    let glossary = Glossary::new((snapshot, relations), theme);
    let concepts = &glossary.concepts;
    let held: Vec<_> = (0..concepts.terms.len())
        .filter(|&place| filter.holds(concepts.terms[place].id.as_str(), &concepts.scopes[place]))
        .collect();
    if held.is_empty() {
        let (title, hint) = (tr!(no_items), tr!(no_items_hint));
        empty_state(ui, IconKind::Term, title, hint, theme);
        return None;
    }
    let has_hits = |place: usize| glossary.hit_count(&concepts.terms[place].id) > 0;
    let passes = |kind, place: usize| match kind {
        GlossaryFilter::All => true,
        GlossaryFilter::WithHits => has_hits(place),
        GlossaryFilter::Proposed => is_proposed(concepts.terms[place]),
    };
    ui.horizontal_wrapped(|ui| {
        for (kind, title) in [
            (GlossaryFilter::All, tr_views!(filter_all)),
            (GlossaryFilter::WithHits, tr_views!(filter_hits)),
            (GlossaryFilter::Proposed, tr_views!(status_proposed)),
        ] {
            let count = held.iter().filter(|&&place| passes(kind, place)).count();
            let label = [title, &count.to_string()].join(" · ");
            if pill_button(ui, None, &label, state.filter == kind, theme).clicked() {
                state.filter = kind;
            }
        }
        search_field(ui, &mut state.search, tr_views!(search_terms), 190.0, theme);
        ui.separator();
        let label = tr_views!(concept_map);
        let is_shown = !state.is_map_hidden;
        if pill_button(ui, Some(IconKind::Lineage), label, is_shown, theme).clicked() {
            state.is_map_hidden = is_shown;
        }
        if state.focus.is_some()
            && pill_button(
                ui,
                Some(IconKind::Close),
                tr_views!(whole_map),
                false,
                theme,
            )
            .clicked()
        {
            state.focus = None;
        }
    });
    let search = state.search.trim().to_lowercase();
    let shown: Vec<_> = held
        .into_iter()
        .filter(|&place| passes(state.filter, place) && holds(concepts.terms[place], &search))
        .collect();
    let mut event = None;
    if !state.is_map_hidden {
        event = glossary.map(ui, &shown, &mut state.focus, MAP_HEIGHT);
        ui.label(meta(tr_views!(map_hint), theme));
    }
    let center = state.focus.as_ref().and_then(|id| concepts.position(id));
    if let Some(place) = center {
        event = glossary.card(ui, place, true, LISTED).or(event);
    }
    let standing = |place: &usize| Standing::from(concepts.terms[*place]);
    let ranked = ranked(shown, ReasonSort::Default, standing);
    if ranked.is_empty() {
        let (title, hint) = (tr_views!(no_match), tr_views!(no_match_hint));
        empty_state(ui, IconKind::Search, title, hint, theme);
    }
    for (standing, places) in ranked {
        ui.add_space(6.0);
        let title = labels::approval_group(standing);
        section_header(ui, IconKind::Term, title, Some(places.len()), theme);
        let mut owners: BTreeMap<(bool, &Scope, _), Vec<usize>> = BTreeMap::new();
        for place in places {
            let scope = &concepts.scopes[place];
            let module = &concepts.terms[place].module;
            let owner = (*scope != Scope::Global, scope, module);
            owners.entry(owner).or_default().push(place);
        }
        for ((_, scope, module), places) in owners {
            ui.horizontal(|ui| {
                ui.label(meta(labels::scope(scope, Some(snapshot)), theme));
                badge(ui, module.as_str(), scope_color(scope, theme), theme);
            });
            let chosen = masonry(ui, (places.len(), CARD_WIDTH), |ui, index| {
                let place = places[index];
                let salt = concepts.terms[place].id.as_str();
                lazily(ui, salt, |ui| glossary.card(ui, place, false, LISTED))
            });
            event = chosen.or(event);
        }
    }
    event
}

impl Glossary<'_> {
    fn usages(&self, ui: &mut Ui, usages: &GlossaryUsages, id: &TermId) -> Option<UiEvent> {
        let theme = self.theme;
        let index = Index::new(self.snapshot);
        let fixes = self.hits.get(id).map_or(&[][..], Vec::as_slice);
        let groups = usage_groups(usages);
        masonry(ui, (groups.len(), CARD_WIDTH), |ui, place| {
            let (title, hint, usages) = groups[place];
            card(ui, theme, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 3.0;
                let count = [title, &usages.len().to_string()].join(" · ");
                ui.label(RichText::new(count).size(13.0).strong().color(theme.text));
                if !hint.is_empty() {
                    ui.add(Label::new(meta(hint, theme)).wrap());
                }
                if usages.is_empty() {
                    ui.label(meta(tr_relations!(no_usages), theme));
                }
                let mut event = None;
                for (place, usage) in usages.iter().enumerate() {
                    let fix = fixes.iter().find(|fix| fix.span == usage.span);
                    if let Some(fix) = fix {
                        let file = fix.span.file.as_str();
                        event = diagnostic_row(ui, fix, file, theme).or(event);
                        continue;
                    }
                    let key = [id.as_str(), title, &place.to_string()].join("|");
                    let link = usage_link(self.snapshot, &index, (key, usage));
                    if relation_row(ui, &link, false, theme).clicked() {
                        event = Some(link.event);
                    }
                }
                event
            })
        })
    }
}

pub fn term_view(
    ui: &mut Ui,
    (snapshot, relations): (&WorkspaceSnapshot, &RelationIndex),
    id: &TermId,
    theme: &Theme,
) -> Option<UiEvent> {
    let glossary = Glossary::new((snapshot, relations), theme);
    let place = glossary.concepts.position(id)?;
    let usages = relations.glossary_usages(id);
    let listed = usages.map_or(usize::MAX, |_| 0);
    let mut event = glossary.card(ui, place, true, listed);
    let scope = labels::scope(&glossary.concepts.scopes[place], Some(snapshot));
    row(ui, tr_views!(owner), theme, |ui| {
        let color = scope_color(&glossary.concepts.scopes[place], theme);
        badge(ui, &scope, color, theme);
    });
    if let Some(usages) = usages {
        section_header(ui, IconKind::Refs, tr_relations!(usages), None, theme);
        event = glossary.usages(ui, usages, id).or(event);
    }
    let mut focus = Some(id.clone());
    let mapped = glossary.map(ui, &[place], &mut focus, f32::INFINITY);
    let moved = focus.filter(|next| next != id);
    event
        .or(mapped)
        .or(moved.map(|next| UiEvent::Select(next.into())))
}
