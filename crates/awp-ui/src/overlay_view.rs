use crate::base_view::{BaseState, UpstreamBases, upstream_page};
use crate::catalog_view::{add_ons, contracts, coverage, state_badges};
use crate::facts::{Link, fact, lazily, links, masonry};
use crate::grouping::{Fold, Folds, MANY_ITEMS, fold_all};
use crate::icons::IconKind;
use crate::overlay_records::{External, Records};
use crate::page_views::{document_page, source_button};
use crate::patch_view::{series_view, unified_diff};
use crate::remote::short_revision;
use crate::theme::Theme;
use crate::view_filter::ViewFilter;
use crate::widgets::{badge, card, empty_state, meta, pill_button, search_field, section_header};
use crate::{UiEvent, labels, tr, tr_remote, tr_views};
use awp_core::{
    FileId, LoadoutId, OverlayId, PatchEntry, PatchKind, PatchSeriesRecord, WorkspaceSnapshot,
    upstream_repo_key, upstream_repo_titles,
};
use egui::{RichText, Ui};
use std::collections::{BTreeMap, BTreeSet};

const CARD_WIDTH: f32 = 360.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OverlayTab {
    #[default]
    External,
    Patches,
    AddOns,
    Contracts,
    Coverage,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GroupBy {
    #[default]
    Upstream,
    Loadout,
    Mode,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlayState {
    pub tab: OverlayTab,
    pub search: String,
    pub series: Option<String>,
    pub patch: Option<String>,
    pub group_by: GroupBy,
    pub collapsed_groups: Folds,
    pub base: BaseState,
    pub opened: Option<FileId>,
}

impl OverlayState {
    pub(crate) fn choose(&mut self, patch: &str) {
        self.patch = Some(patch.to_owned());
        self.base.rewind();
    }
}

fn external_card(
    ui: &mut Ui,
    records: &Records<'_>,
    (item, is_open): (&External<'_>, bool),
    state: &mut OverlayState,
    theme: &Theme,
) -> Option<UiEvent> {
    let overlay = item.overlay;
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 24.0;
        let mut event = None;
        let name = item.add_on.map_or(&overlay.symbol, |item| &item.name);
        ui.horizontal_wrapped(|ui| {
            let icon = Some(IconKind::Overlay);
            if pill_button(ui, icon, name, is_open, theme).clicked() {
                event = Some(UiEvent::Select(overlay.id.clone().into()));
            }
            badge(ui, labels::overlay_mode(overlay.mode), theme.accent, theme);
            if let Some(add_on) = item.add_on {
                state_badges(ui, add_on, theme);
                for harness in &add_on.compatibility {
                    badge(ui, harness, theme.accent2, theme);
                }
            }
        });
        if let Some(add_on) = item.add_on {
            for text in [&add_on.description, &add_on.reason] {
                if !text.is_empty() {
                    ui.label(RichText::new(text).color(theme.text));
                }
            }
        }
        if is_open {
            fact(ui, tr!(field_upstream), &overlay.upstream, theme);
        }
        fact(ui, tr!(field_path), &overlay.path, theme);
        let pin = match is_open {
            true => overlay.pin.clone(),
            false => short_revision(&overlay.pin),
        };
        fact(ui, tr!(field_pin), &pin, theme);
        for (place, dropped) in overlay.drops.iter().enumerate() {
            let name = if place == 0 { tr!(field_drops) } else { "" };
            let value = [dropped.item.as_str(), &dropped.reason].join(" · ");
            fact(ui, name, &value, theme);
        }
        let owners = item.loadouts.iter().cloned().map(Into::into);
        let owners = owners.map(|id| Link::symbol(&records.index, &id).tinted(theme.warn));
        event = links(ui, tr!(loadouts), owners.collect(), theme).or(event);
        let target = overlay.target.clone().into();
        if records.index.symbol(&target).is_some() {
            let target = Link::symbol(&records.index, &target);
            event = links(ui, tr!(field_target), vec![target], theme).or(event);
        }
        ui.horizontal_wrapped(|ui| {
            let patches = item.patches();
            if let Some(series) = item.series.filter(|_| !patches.is_empty()) {
                let label = format!(tr_views!(patches_fmt), count = patches.len());
                let icon = Some(IconKind::Split);
                if !is_open && pill_button(ui, icon, &label, false, theme).clicked() {
                    state.tab = OverlayTab::Patches;
                    state.search.clear();
                    state.series = Some(series.index_file.to_string());
                    state.patch = patches.first().map(|patch| patch.id.clone());
                }
            }
            let label = tr_remote!(open_source);
            if pill_button(ui, Some(IconKind::Code), label, false, theme).clicked() {
                event = Some(UiEvent::Reveal(overlay.span.clone()));
            }
        });
        event
    })
}

#[derive(Default)]
struct Cluster<'a> {
    key: String,
    title: String,
    hint: &'a str,
    items: Vec<&'a External<'a>>,
}

fn clusters<'a>(
    records: &Records<'_>,
    items: &'a [External<'a>],
    group_by: GroupBy,
) -> Vec<Cluster<'a>> {
    let mut clusters: BTreeMap<(bool, String, String), Cluster<'a>> = BTreeMap::new();
    let mut add = |key: &str, title: String, hint: &'a str, item: &'a External<'a>| {
        let place = (key.is_empty(), title.to_lowercase(), key.to_owned());
        let cluster = clusters.entry(place).or_default();
        cluster.key = key.to_owned();
        cluster.title = title;
        cluster.hint = hint;
        cluster.items.push(item);
    };
    let overlays = records.snapshot.overlays.iter();
    let titles = upstream_repo_titles(overlays.map(|item| item.upstream.as_str()));
    for item in items {
        let overlay = item.overlay;
        match group_by {
            GroupBy::Upstream => {
                let key = upstream_repo_key(&overlay.upstream);
                let title = titles.get(&key).unwrap_or(&key).clone();
                add(&key, title, &overlay.upstream, item);
            }
            GroupBy::Mode => {
                let title = labels::overlay_mode(overlay.mode);
                add(title, title.to_owned(), "", item);
            }
            GroupBy::Loadout => {
                let is_kept = |id: &&LoadoutId| records.keeps_loadout(id);
                let kept: Vec<_> = item.loadouts.iter().filter(is_kept).collect();
                let shown = match kept.is_empty() {
                    true => item.loadouts.iter().collect(),
                    false => kept,
                };
                for id in shown {
                    let title = records.index.label(&id.clone().into());
                    add(id.as_str(), title, id.as_str(), item);
                }
                if item.loadouts.is_empty() {
                    let title = tr_views!(no_loadout);
                    add("", title.to_owned(), "", item);
                }
            }
        }
    }
    clusters.into_values().collect()
}

fn pins(ui: &mut Ui, items: &[&External<'_>], theme: &Theme) {
    let patched = items.iter().filter(|item| item.is_patched()).count();
    if patched > 0 {
        let text = format!(tr_views!(patched_fmt), count = patched);
        badge(ui, &text, theme.accent2, theme);
    }
    let pins: BTreeSet<_> = items.iter().map(|item| &item.overlay.pin).collect();
    for pin in pins.into_iter().filter(|pin| !pin.is_empty()).take(3) {
        ui.scope(|ui| badge(ui, &short_revision(pin), theme.accent, theme))
            .response
            .on_hover_text(pin);
    }
}

fn external(
    ui: &mut Ui,
    records: &Records<'_>,
    items: &[External<'_>],
    state: &mut OverlayState,
    theme: &Theme,
) -> Option<UiEvent> {
    if items.is_empty() {
        let (title, hint) = (tr_views!(no_external), tr_views!(no_external_hint));
        empty_state(ui, IconKind::Overlay, title, hint, theme);
        return None;
    }
    let mut group_by = state.group_by;
    let is_searching = !state.search.trim().is_empty();
    ui.horizontal_wrapped(|ui| {
        ui.label(meta(tr_views!(group_by), theme));
        for (kind, label) in [
            (GroupBy::Upstream, tr!(field_upstream)),
            (GroupBy::Loadout, tr!(kind_loadout)),
            (GroupBy::Mode, tr_views!(import_mode)),
        ] {
            if pill_button(ui, None, label, group_by == kind, theme).clicked() {
                group_by = kind;
            }
        }
        ui.separator();
        let clusters = clusters(records, items, group_by);
        let keys = clusters.iter().map(|cluster| cluster.key.as_str());
        let folds = (&mut state.collapsed_groups, is_searching);
        fold_all(ui, keys, folds, theme);
    });
    state.group_by = group_by;
    let mut event = None;
    for cluster in clusters(records, items, group_by) {
        let fold = Fold {
            key: &cluster.key,
            title: &cluster.title,
            hint: cluster.hint,
            count: cluster.items.len(),
            is_open: items.len() <= MANY_ITEMS,
            is_searching,
        };
        let folds = &mut state.collapsed_groups;
        let (is_open, _) = fold.show(ui, folds, theme, |ui| {
            pins(ui, &cluster.items, theme);
            None
        });
        if !is_open {
            continue;
        }
        let chosen = masonry(ui, (cluster.items.len(), CARD_WIDTH), |ui, place| {
            let item = cluster.items[place];
            let salt = [cluster.key.as_str(), item.overlay.id.as_str()].join("/");
            lazily(ui, &salt, |ui| {
                external_card(ui, records, (item, false), state, theme)
            })
        });
        event = chosen.or(event);
    }
    event
}

fn patches(
    ui: &mut Ui,
    records: &Records<'_>,
    all: &[&PatchSeriesRecord],
    (state, bases): (&mut OverlayState, &mut UpstreamBases),
    theme: &Theme,
) -> Option<UiEvent> {
    let Some(first) = all.first() else {
        let (title, hint) = (tr_views!(no_patches), tr_views!(no_patches_hint));
        empty_state(ui, IconKind::Split, title, hint, theme);
        return None;
    };
    let is_open = |file: &str| state.series.as_deref() == Some(file);
    let current = all.iter().find(|item| is_open(item.index_file.as_str()));
    let current = *current.unwrap_or(first);
    let mut opened = None;
    ui.horizontal_wrapped(|ui| {
        for item in all {
            let count = item.patches.len().to_string();
            let label = [records.series_title(item).as_str(), &count].join(" · ");
            let active = item.index_file == current.index_file;
            if pill_button(ui, Some(IconKind::Loadout), &label, active, theme).clicked() {
                opened = Some(item.index_file.to_string());
            }
        }
    });
    if opened.is_some() {
        state.series = opened;
        state.patch = None;
    }
    let mut event = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(meta(current.index_file.as_str(), theme).monospace());
        let label = tr_remote!(open_source);
        if pill_button(ui, Some(IconKind::Code), label, false, theme).clicked() {
            event = Some(UiEvent::OpenDocument(current.index_file.clone()));
        }
    });
    let entries: Vec<_> = current.patches.iter().collect();
    let listed = (current, &entries[..], None);
    series_view(ui, records, listed, (state, bases), theme).or(event)
}

pub fn overlay_overview(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: ViewFilter<'_>,
    (state, bases): (&mut OverlayState, &mut UpstreamBases),
    theme: &Theme,
) -> Option<UiEvent> {
    let records = Records::new(snapshot, filter);
    let search = state.search.trim().to_lowercase();
    let selected = records.filtered(&search);
    let mut event = None;
    ui.horizontal_wrapped(|ui| {
        let coverage = selected.tracked.len() + selected.ignored.len();
        let agreements = selected.contracts.len() + selected.interactions.len();
        for (tab, title, count) in [
            (
                OverlayTab::External,
                tr_views!(external_skills),
                selected.externals.len(),
            ),
            (
                OverlayTab::Patches,
                tr_views!(patch_series),
                selected.series.len(),
            ),
            (
                OverlayTab::AddOns,
                tr_views!(other_add_ons),
                selected.add_ons.len(),
            ),
            (OverlayTab::Contracts, tr_views!(agreements), agreements),
            (OverlayTab::Coverage, tr_views!(document_coverage), coverage),
        ] {
            let label = [title, &count.to_string()].join(" · ");
            if pill_button(ui, None, &label, state.tab == tab, theme).clicked() {
                state.tab = tab;
            }
        }
        let hint = tr_views!(search_overlays);
        search_field(ui, &mut state.search, hint, 170.0, theme);
        let label = tr_views!(import_skill);
        if pill_button(ui, Some(IconKind::Import), label, true, theme).clicked() {
            event = Some(UiEvent::BeginImport);
        }
    });
    let chosen = match state.tab {
        OverlayTab::External => external(ui, &records, &selected.externals, state, theme),
        OverlayTab::Patches => {
            let state = (state, bases);
            patches(ui, &records, &selected.series, state, theme)
        }
        OverlayTab::AddOns => add_ons(ui, &records, &selected, theme),
        OverlayTab::Contracts => contracts(ui, &records, &selected, theme),
        OverlayTab::Coverage => coverage(ui, &selected, theme),
    };
    chosen.or(event)
}

pub fn overlay_view(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    id: &OverlayId,
    (state, bases): (&mut OverlayState, &mut UpstreamBases),
    theme: &Theme,
) -> Option<UiEvent> {
    let records = Records::new(snapshot, ViewFilter::everything());
    let item = records.external(snapshot.overlay(id)?);
    let event = external_card(ui, &records, (&item, true), state, theme);
    let entries = item.patches();
    let Some(series) = item.series.filter(|_| !entries.is_empty()) else {
        upstream_page(ui, item.overlay, (&mut state.base, bases), theme);
        return event;
    };
    let listed = (series, &entries[..], Some(item.overlay));
    let chosen = series_view(ui, &records, listed, (state, bases), theme);
    chosen.or(event)
}

fn holds(series: &PatchSeriesRecord, file: &FileId) -> bool {
    series.index_file == *file || series.patches.iter().any(|entry| owns(entry, file))
}

fn owns(entry: &PatchEntry, file: &FileId) -> bool {
    entry.patch_files.contains(file) || entry.readme_file.as_ref() == Some(file)
}

pub fn patch_series_view(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    file: &FileId,
    (state, bases): (&mut OverlayState, &mut UpstreamBases),
    theme: &Theme,
) -> Option<UiEvent> {
    let records = Records::new(snapshot, ViewFilter::everything());
    let series = snapshot.patch_series_for_file(file);
    let series = series.or_else(|| snapshot.patch_series.iter().find(|item| holds(item, file)));
    let Some(series) = series else {
        let source = snapshot.file(file)?;
        badge(ui, tr_views!(no_upstream), theme.neutral, theme);
        return unified_diff(ui, (file, &source.content), theme);
    };
    if series.patch_kind() == PatchKind::Software {
        return document_page(ui, snapshot, file, theme);
    }
    if state.opened.as_ref() != Some(file) {
        state.opened = Some(file.clone());
        if let Some(entry) = series.patches.iter().find(|entry| owns(entry, file)) {
            state.choose(&entry.id);
        }
    }
    let entries: Vec<_> = series.patches.iter().collect();
    let title = records.series_title(series);
    let count = Some(entries.len());
    let event = ui.horizontal_wrapped(|ui| {
        section_header(ui, IconKind::Split, &title, count, theme);
        source_button(ui, file, theme)
    });
    let listed = (series, &entries[..], None);
    let chosen = series_view(ui, &records, listed, (state, bases), theme);
    chosen.or(event.inner)
}
