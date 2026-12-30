use crate::catalog_view::{add_ons, contracts, coverage, state_badges};
use crate::facts::{Link, fact, lazily, links, masonry};
use crate::icons::IconKind;
use crate::overlay_records::{External, Records};
use crate::patch_view::series_view;
use crate::remote::short_revision;
use crate::theme::Theme;
use crate::view_filter::ViewFilter;
use crate::widgets::{badge, card, empty_state, meta, pill_button, search_field, section_header};
use crate::{UiEvent, labels, tr, tr_remote, tr_views};
use awp_core::{FileId, OverlayId, PatchSeriesRecord, WorkspaceSnapshot};
use egui::{RichText, Ui};
use std::collections::BTreeMap;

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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlayState {
    pub tab: OverlayTab,
    pub search: String,
    pub series: Option<String>,
    pub patch: Option<String>,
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

fn external(
    ui: &mut Ui,
    records: &Records<'_>,
    items: Vec<External<'_>>,
    state: &mut OverlayState,
    theme: &Theme,
) -> Option<UiEvent> {
    let mut groups: BTreeMap<&str, Vec<External<'_>>> = BTreeMap::new();
    for item in items {
        groups.entry(&item.overlay.upstream).or_default().push(item);
    }
    if groups.is_empty() {
        let (title, hint) = (tr_views!(no_external), tr_views!(no_external_hint));
        empty_state(ui, IconKind::Overlay, title, hint, theme);
    }
    let mut event = None;
    for (upstream, items) in groups {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            section_header(ui, IconKind::Globe, upstream, Some(items.len()), theme);
            let mut pins: Vec<_> = items.iter().map(|item| &item.overlay.pin).collect();
            pins.sort_unstable();
            pins.dedup();
            for pin in pins.into_iter().filter(|pin| !pin.is_empty()).take(3) {
                badge(ui, &short_revision(pin), theme.accent, theme);
            }
        });
        let chosen = masonry(ui, (items.len(), CARD_WIDTH), |ui, place| {
            let item = &items[place];
            lazily(ui, item.overlay.id.as_str(), |ui| {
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
    state: &mut OverlayState,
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
    series_view(ui, records, (current, &entries), &mut state.patch, theme).or(event)
}

pub fn overlay_overview(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: ViewFilter<'_>,
    state: &mut OverlayState,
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
        OverlayTab::External => external(ui, &records, selected.externals, state, theme),
        OverlayTab::Patches => patches(ui, &records, &selected.series, state, theme),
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
    state: &mut OverlayState,
    theme: &Theme,
) -> Option<UiEvent> {
    let records = Records::new(snapshot, ViewFilter::everything());
    let item = records.external(snapshot.overlay(id)?);
    let event = external_card(ui, &records, (&item, true), state, theme);
    let Some(series) = item.series else {
        return event;
    };
    let entries = item.patches();
    let chosen = series_view(ui, &records, (series, &entries), &mut state.patch, theme);
    chosen.or(event)
}

pub fn patch_series_view(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    file: &FileId,
    state: &mut OverlayState,
    theme: &Theme,
) -> Option<UiEvent> {
    let records = Records::new(snapshot, ViewFilter::everything());
    let series = snapshot.patch_series_for_file(file)?;
    let entries: Vec<_> = series.patches.iter().collect();
    let title = records.series_title(series);
    section_header(ui, IconKind::Split, &title, Some(entries.len()), theme);
    series_view(ui, &records, (series, &entries), &mut state.patch, theme)
}
