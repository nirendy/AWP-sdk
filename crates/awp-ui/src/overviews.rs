use crate::facts::{Link, chips, lazily, links, masonry};
use crate::grouping::{Fold, Folds, MANY_ITEMS, fold_all};
use crate::icons::IconKind;
use crate::loadout_panel::skill_costs;
use crate::lookup::Lookup;
use crate::overlay_records::Records;
use crate::page_views::{document_links, is_global, skill_card};
use crate::scope_cards::{AdviserGroup, adviser_card, project_card};
use crate::theme::Theme;
use crate::tiles::{MatrixRow, Tile, matrix, tiles};
use crate::view_filter::{Index, ViewFilter};
use crate::widgets::{
    badge, card, empty_state, meta, pill_button, search_field, section_header, token_stack,
};
use crate::{UiEvent, labels, tr, tr_remote, tr_views};
use awp_core::{
    AnyEntityId, DocumentKind, FileId, Loadout, Profile, Project, Scope, SkillKind, SymbolKind,
    Workflow, WorkspaceSnapshot,
};
use egui::Ui;
use std::collections::{BTreeMap, HashSet};

const CARD_WIDTH: f32 = 400.0;
const WIDE_CARD: f32 = 520.0;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverviewState {
    pub search: String,
    pub picked: Option<String>,
    pub collapsed_groups: Folds,
}

impl OverviewState {
    fn holds(&self, texts: &[&str]) -> bool {
        let search = self.search.trim().to_lowercase();
        texts
            .iter()
            .any(|text| text.to_lowercase().contains(&search))
    }
}

pub(crate) fn nothing(ui: &mut Ui, icon: IconKind, is_filtered: bool, theme: &Theme) {
    let (title, hint) = match is_filtered {
        true => (tr_views!(no_match), tr_views!(no_match_hint)),
        false => (tr!(no_items), tr!(no_items_hint)),
    };
    empty_state(ui, icon, title, hint, theme);
}

fn counted(snapshot: &WorkspaceSnapshot, kinds: &[SymbolKind]) -> usize {
    let symbols = snapshot.symbols.iter();
    symbols
        .filter(|item| item.scope == Scope::Global && kinds.contains(&item.kind))
        .count()
}

pub fn global_overview(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: ViewFilter<'_>,
    state: &mut OverviewState,
    theme: &Theme,
) -> Option<UiEvent> {
    if !is_global(filter) {
        nothing(ui, IconKind::Globe, true, theme);
        return None;
    }
    let shown = [
        (
            tr!(tenets),
            &[
                SymbolKind::Principle,
                SymbolKind::Premise,
                SymbolKind::Vision,
            ][..],
        ),
        (tr_views!(decisions), &[SymbolKind::Decision]),
        (tr!(glossary), &[SymbolKind::Term]),
        (tr!(workflows), &[SymbolKind::Workflow]),
        (tr!(guards), &[SymbolKind::Guard]),
        (tr!(skills), &[SymbolKind::Skill]),
        (tr!(loadouts), &[SymbolKind::Loadout]),
        (tr!(overlays), &[SymbolKind::Overlay]),
    ];
    let shown = shown.map(|(label, kinds)| Tile {
        icon: IconKind::for_symbol(kinds[0]),
        label,
        count: counted(snapshot, kinds),
        color: theme.accent,
        event: Some(UiEvent::Explore {
            scope: Scope::Global,
            kind: kinds[0],
        }),
    });
    let shown = shown.into_iter().filter(|tile| tile.count > 0);
    let mut event = tiles(ui, shown.collect(), theme);
    let icon = Some(IconKind::Lineage);
    ui.horizontal_wrapped(|ui| {
        if pill_button(ui, icon, tr_views!(open_lineage), true, theme).clicked() {
            event = Some(UiEvent::Explore {
                scope: Scope::Global,
                kind: SymbolKind::Principle,
            });
        }
    });
    let mut documents: BTreeMap<&str, Vec<_>> = BTreeMap::new();
    let kinds = [
        DocumentKind::StandingRule,
        DocumentKind::Rubric,
        DocumentKind::Budget,
        DocumentKind::CatalogManifest,
        DocumentKind::AddOnContract,
        DocumentKind::AddOnInteractions,
        DocumentKind::SkillCoverage,
        DocumentKind::RetiredSkills,
    ];
    for item in &snapshot.documents {
        if item.scope == Scope::Global && kinds.contains(&item.kind) {
            let title = labels::document_kind(item.kind);
            documents.entry(title).or_default().push(item);
        }
    }
    let groups: Vec<_> = documents.into_iter().collect();
    let chosen = masonry(ui, (groups.len(), CARD_WIDTH), |ui, place| {
        let (title, items) = &groups[place];
        lazily(ui, title, |ui| {
            card(ui, theme, |ui| {
                ui.set_width(ui.available_width());
                let count = Some(items.len());
                section_header(ui, IconKind::Document, title, count, theme);
                document_links(ui, snapshot, items, theme)
            })
        })
    });
    event = chosen.or(event);
    global_workflows(ui, snapshot, state, theme).or(event)
}

fn global_workflows(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    state: &mut OverviewState,
    theme: &Theme,
) -> Option<UiEvent> {
    let index = Index::new(snapshot);
    let mut groups: BTreeMap<&str, Vec<&Workflow>> = BTreeMap::new();
    for item in &snapshot.workflows {
        if index.scope(&item.id.clone().into(), &item.span.file) == Scope::Global {
            let group = item.group.as_deref().unwrap_or(tr!(workflows));
            groups.entry(group).or_default().push(item);
        }
    }
    if groups.is_empty() {
        return None;
    }
    let total: usize = groups.values().map(Vec::len).sum();
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            section_header(ui, IconKind::Workflow, tr!(workflows), Some(total), theme);
            fold_all(
                ui,
                groups.keys().copied(),
                (&mut state.collapsed_groups, false),
                theme,
            );
        });
        let mut event = None;
        for (group, items) in &groups {
            let fold = Fold {
                key: group,
                title: group,
                hint: "",
                count: items.len(),
                is_open: total <= MANY_ITEMS,
                is_searching: false,
            };
            let folds = &mut state.collapsed_groups;
            if fold.show(ui, folds, theme, |_| None).0 {
                let items = items.iter();
                let items = items.map(|item| Link::symbol(&index, &item.id.clone().into()));
                let items = items.collect();
                let shown = ui.horizontal_wrapped(|ui| chips(ui, items, theme));
                event = shown.inner.or(event);
            }
        }
        event
    })
}

fn keeps(index: &Index<'_>, filter: ViewFilter<'_>, loadout: &Loadout) -> bool {
    let id = AnyEntityId::from(loadout.id.clone());
    (filter.keep)(&Scope::Loadout(loadout.id.clone()))
        || filter.holds_entity(index, &id, &loadout.span.file)
}

fn coverage(
    ui: &mut Ui,
    index: &Index<'_>,
    (profiles, loadouts): (&[&Profile], &[&Loadout]),
    theme: &Theme,
) -> Option<UiEvent> {
    if profiles.is_empty() || loadouts.is_empty() {
        return None;
    }
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        let title = tr_views!(where_mounted);
        let count = Some(profiles.len());
        section_header(ui, IconKind::Profile, title, count, theme);
        let columns = profiles.iter().map(|profile| {
            let link = Link::symbol(index, &profile.id.clone().into());
            Link {
                hint: profile.harnesses.join(" · "),
                ..link
            }
        });
        let columns: Vec<_> = columns.collect();
        let rows = loadouts.iter().map(|loadout| MatrixRow {
            link: Link::symbol(index, &loadout.id.clone().into()),
            cells: profiles
                .iter()
                .map(|profile| profile.loadouts.contains(&loadout.id))
                .collect(),
        });
        let rows: Vec<_> = rows.filter(|row| row.cells.contains(&true)).collect();
        matrix(ui, title, (&columns, &rows), theme)
    })
}

fn loadout_card(
    ui: &mut Ui,
    records: &Records<'_>,
    loadout: &Loadout,
    theme: &Theme,
) -> Option<UiEvent> {
    let snapshot = records.snapshot;
    let id = AnyEntityId::from(loadout.id.clone());
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 24.0;
        let mut event = None;
        let costs = skill_costs(snapshot, &[loadout]);
        ui.horizontal_wrapped(|ui| {
            let label = records.index.label(&id);
            if pill_button(ui, Some(IconKind::Loadout), &label, false, theme).clicked() {
                event = Some(UiEvent::Select(id.clone()));
            }
            let text = format!(tr!(skills_count_fmt), count = costs.len());
            badge(ui, &text, theme.neutral, theme);
        });
        let measured = costs.iter().filter_map(|cost| cost.tokens);
        let trigger = measured.clone().map(|tokens| tokens.0).sum();
        let body = measured.map(|tokens| tokens.1).sum();
        if trigger + body > 0 {
            token_stack(ui, tr!(total_tokens), trigger, body, None, theme);
        }
        let named = |id| Link::symbol(&records.index, &id);
        let skills = loadout.skills.iter().cloned().map(AnyEntityId::from);
        let skills = skills.map(named).collect();
        event = links(ui, tr!(skills), skills, theme).or(event);
        let nested = loadout.nested_loadouts.iter().cloned();
        let nested = nested.map(AnyEntityId::from).map(named).collect();
        event = links(ui, tr_remote!(nested_loadouts), nested, theme).or(event);
        let add_ons = loadout.add_ons.iter().map(|id| records.add_on_link(id));
        let (known, other): (Vec<_>, Vec<_>) = add_ons.partition(|link| link.event.is_some());
        event = links(ui, tr_remote!(add_ons), known, theme).or(event);
        let other: Vec<_> = other.into_iter().map(|link| link.label).collect();
        crate::facts::names(ui, tr_views!(other_add_ons), &other, theme);
        event
    })
}

pub fn loadout_overview(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: ViewFilter<'_>,
    state: &mut OverviewState,
    theme: &Theme,
) -> Option<UiEvent> {
    let records = Records::new(snapshot, filter);
    let index = &records.index;
    ui.horizontal(|ui| {
        let hint = tr_views!(search_loadouts);
        search_field(ui, &mut state.search, hint, 220.0, theme);
    });
    let kept = snapshot.loadouts.iter();
    let kept: Vec<_> = kept.filter(|item| keeps(index, filter, item)).collect();
    let names: HashSet<_> = kept.iter().map(|item| &item.id).collect();
    let profiles = snapshot.profiles.iter().filter(|profile| {
        let id = AnyEntityId::from(profile.id.clone());
        profile.loadouts.iter().any(|id| names.contains(id))
            || filter.holds_entity(index, &id, &profile.span.file)
    });
    let profiles: Vec<_> = profiles.collect();
    let shown = kept.into_iter().filter(|item| {
        let label = index.label(&item.id.clone().into());
        state.holds(&[&label, &item.symbol])
    });
    let shown: Vec<_> = shown.collect();
    if shown.is_empty() {
        nothing(ui, IconKind::Loadout, !snapshot.loadouts.is_empty(), theme);
    }
    let event = coverage(ui, index, (&profiles, &shown), theme);
    let chosen = masonry(ui, (shown.len(), CARD_WIDTH), |ui, place| {
        let loadout = shown[place];
        lazily(ui, loadout.id.as_str(), |ui| {
            loadout_card(ui, &records, loadout, theme)
        })
    });
    chosen.or(event)
}

fn grouped(
    ui: &mut Ui,
    groups: &[(&str, Vec<AnyEntityId>)],
    (state, icon, hint): (&mut OverviewState, IconKind, &str),
    theme: &Theme,
    mut show: impl FnMut(&mut Ui, &AnyEntityId) -> Option<UiEvent>,
) -> Option<UiEvent> {
    let is_searching = !state.search.trim().is_empty();
    ui.horizontal_wrapped(|ui| {
        search_field(ui, &mut state.search, hint, 220.0, theme);
        let keys = groups.iter().map(|(title, _)| *title);
        fold_all(ui, keys, (&mut state.collapsed_groups, is_searching), theme);
    });
    let total: usize = groups.iter().map(|(_, members)| members.len()).sum();
    if total == 0 {
        nothing(ui, icon, is_searching, theme);
    }
    let mut event = None;
    for (title, members) in groups.iter().filter(|(_, members)| !members.is_empty()) {
        let fold = Fold {
            key: title,
            title,
            hint: "",
            count: members.len(),
            is_open: true,
            is_searching,
        };
        let folds = &mut state.collapsed_groups;
        if !fold.show(ui, folds, theme, |_| None).0 {
            continue;
        }
        let chosen = masonry(ui, (members.len(), CARD_WIDTH), |ui, place| {
            let id = &members[place];
            lazily(ui, id.as_str(), |ui| show(ui, id))
        });
        event = chosen.or(event);
    }
    event
}

pub fn skills_overview(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: ViewFilter<'_>,
    state: &mut OverviewState,
    theme: &Theme,
) -> Option<UiEvent> {
    let lookup = Lookup::new(snapshot, Scope::Global);
    let kept = snapshot.skills.iter().filter(|item| {
        let id = AnyEntityId::from(item.id.clone());
        let about = item.description.as_deref().unwrap_or_default();
        filter.holds_entity(&lookup.index, &id, &item.span.file)
            && state.holds(&[&item.title, &item.symbol, about, &item.trigger])
    });
    let kept: Vec<_> = kept.collect();
    let kinds = [
        SkillKind::Rule,
        SkillKind::Workflow,
        SkillKind::Prompt,
        SkillKind::Router,
        SkillKind::Reference,
        SkillKind::Template,
    ];
    let groups = kinds.map(|kind| {
        let members = kept.iter().filter(|item| item.kind == kind);
        let members = members.map(|item| item.id.clone().into());
        (labels::skill_kind(kind), members.collect())
    });
    let bar = (state, IconKind::Skill, tr_views!(search_skills));
    grouped(ui, &groups, bar, theme, |ui, id| match id {
        AnyEntityId::Skill(id) => skill_card(ui, &lookup, (id, false), theme),
        _ => None,
    })
}

pub fn adviser_overview(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: ViewFilter<'_>,
    state: &mut OverviewState,
    theme: &Theme,
) -> Option<UiEvent> {
    let kept = snapshot.advisers.iter().filter(|item| {
        filter.holds(item.id.as_str(), &item.scope)
            && state.holds(&[&item.name, &item.slug, &item.description])
    });
    let kept: Vec<_> = kept.collect();
    let groups = AdviserGroup::ALL.map(|group| {
        let members = kept.iter().filter(|item| AdviserGroup::of(item) == group);
        let members = members.map(|item| item.id.clone().into());
        (group.title(), members.collect())
    });
    let icon = IconKind::for_symbol(SymbolKind::Adviser);
    let bar = (state, icon, tr_views!(search_advisers));
    grouped(ui, &groups, bar, theme, |ui, id| match id {
        AnyEntityId::Adviser(id) => adviser_card(ui, snapshot.adviser(id)?, snapshot, theme),
        _ => None,
    })
}

fn facets(project: &Project) -> impl Iterator<Item = &str> {
    let facets = [project.status.as_deref(), project.category.as_deref()];
    facets.into_iter().flatten().filter(|text| !text.is_empty())
}

pub fn project_overview(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: ViewFilter<'_>,
    state: &mut OverviewState,
    theme: &Theme,
) -> Option<UiEvent> {
    let kept = snapshot.projects.iter();
    let kept: Vec<_> = kept
        .filter(|item| filter.holds(item.id.as_str(), &item.scope))
        .collect();
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for facet in kept.iter().flat_map(|item| facets(item)) {
        *counts.entry(facet).or_default() += 1;
    }
    if let Some(picked) = &state.picked
        && !counts.contains_key(picked.as_str())
    {
        state.picked = None;
    }
    ui.horizontal_wrapped(|ui| {
        let hint = tr_views!(search_projects);
        search_field(ui, &mut state.search, hint, 220.0, theme);
        for (facet, count) in &counts {
            let label = [facet, count.to_string().as_str()].join(" · ");
            let is_picked = state.picked.as_deref() == Some(facet);
            if pill_button(ui, None, &label, is_picked, theme).clicked() {
                state.picked = (!is_picked).then(|| (*facet).to_owned());
            }
        }
    });
    let shown = kept.into_iter().filter(|item| {
        let is_picked = |picked: &String| facets(item).any(|facet| facet == picked);
        state.holds(&[&item.name, &item.slug, &item.description])
            && state.picked.as_ref().is_none_or(is_picked)
    });
    let shown: Vec<_> = shown.collect();
    let count = format!(tr_views!(projects_fmt), count = shown.len());
    ui.label(meta(count, theme));
    if shown.is_empty() {
        let icon = IconKind::for_symbol(SymbolKind::Project);
        nothing(ui, icon, !snapshot.projects.is_empty(), theme);
    }
    masonry(ui, (shown.len(), WIDE_CARD), |ui, place| {
        let project = shown[place];
        lazily(ui, project.id.as_str(), |ui| {
            project_card(ui, project, snapshot, theme)
        })
    })
}

pub fn workflows_in<'a>(snapshot: &'a WorkspaceSnapshot, file: &FileId) -> Vec<&'a Workflow> {
    let workflows = snapshot.workflows.iter();
    workflows.filter(|item| item.span.file == *file).collect()
}
