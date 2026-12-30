use crate::facts::{Link, chips, fact, lazily, links, masonry, names, row};
use crate::icons::IconKind;
use crate::overlay_records::{Records, Selection, source_text};
use crate::remote::short_revision;
use crate::theme::Theme;
use crate::widgets::{badge, card, empty_state, meta, pill_button, section_header};
use crate::{UiEvent, labels, tr, tr_views};
use awp_core::{AddOnContract, AddOnInteraction, AddOnKind, AnyEntityId, CatalogAddOn};
use egui::{Color32, RichText, Ui};
use std::collections::BTreeMap;

const CARD_WIDTH: f32 = 360.0;

pub(crate) fn state_color(status: &str, theme: &Theme) -> Color32 {
    match status.to_lowercase().as_str() {
        "active" | "accepted" | "keep" | "kept" => theme.ok,
        "deprecated" | "retired" | "blocked" | "drop" => theme.danger,
        "" => theme.neutral,
        _ => theme.warn,
    }
}

pub(crate) fn state_badges(ui: &mut Ui, item: &CatalogAddOn, theme: &Theme) {
    for text in [Some(&item.status), item.triage.as_ref()]
        .into_iter()
        .flatten()
        .filter(|text| !text.is_empty())
    {
        badge(ui, text, state_color(text, theme), theme);
    }
}

fn nothing(ui: &mut Ui, theme: &Theme) {
    empty_state(
        ui,
        IconKind::Overlay,
        tr!(no_items),
        tr!(no_items_hint),
        theme,
    );
}

fn add_on_card(
    ui: &mut Ui,
    records: &Records<'_>,
    item: &CatalogAddOn,
    theme: &Theme,
) -> Option<UiEvent> {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 24.0;
        let mut event = None;
        ui.horizontal_wrapped(|ui| {
            if pill_button(ui, Some(IconKind::Bolt), &item.name, false, theme).clicked() {
                event = Some(UiEvent::Reveal(item.span.clone()));
            }
            state_badges(ui, item, theme);
            for harness in &item.compatibility {
                badge(ui, harness, theme.accent2, theme);
            }
        });
        for text in [&item.description, &item.reason] {
            if !text.is_empty() {
                ui.label(RichText::new(text).color(theme.text));
            }
        }
        let (source, revision) = source_text(&item.source);
        fact(ui, tr_views!(source), &source, theme);
        let pin = revision.map(short_revision).unwrap_or_default();
        fact(ui, tr!(field_pin), &pin, theme);
        names(ui, tr_views!(requires), &item.requires, theme);
        let owners = item.loadouts.iter().cloned().map(AnyEntityId::from);
        let owners = owners.map(|id| Link::symbol(&records.index, &id).tinted(theme.warn));
        links(ui, tr!(loadouts), owners.collect(), theme).or(event)
    })
}

pub(crate) fn add_ons(
    ui: &mut Ui,
    records: &Records<'_>,
    selected: &Selection<'_>,
    theme: &Theme,
) -> Option<UiEvent> {
    let items = &selected.add_ons;
    if items.is_empty() {
        nothing(ui, theme);
    }
    let mut event = None;
    for kind in [
        AddOnKind::Hook,
        AddOnKind::Instruction,
        AddOnKind::Mcp,
        AddOnKind::Subagent,
    ] {
        let members: Vec<_> = items.iter().filter(|item| item.kind == kind).collect();
        if members.is_empty() {
            continue;
        }
        ui.add_space(6.0);
        let count = Some(members.len());
        section_header(ui, IconKind::Bolt, labels::add_on_kind(kind), count, theme);
        let chosen = masonry(ui, (members.len(), CARD_WIDTH), |ui, place| {
            let item = members[place];
            lazily(ui, &item.id, |ui| add_on_card(ui, records, item, theme))
        });
        event = chosen.or(event);
    }
    event
}

fn contract_card(
    ui: &mut Ui,
    records: &Records<'_>,
    (contract, interactions): (&AddOnContract, &[&AddOnInteraction]),
    theme: &Theme,
) -> Option<UiEvent> {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 24.0;
        let mut event = None;
        ui.horizontal_wrapped(|ui| {
            let title = match contract.title.is_empty() {
                true => &contract.id,
                false => &contract.title,
            };
            if pill_button(ui, Some(IconKind::Gate), title, false, theme).clicked() {
                event = Some(UiEvent::OpenDocument(contract.file.clone()));
            }
            ui.label(meta(&contract.id, theme).monospace());
        });
        ui.label(RichText::new(&contract.summary).color(theme.text));
        let providers = contract.providers.iter();
        let providers = providers.map(|id| records.add_on_link(id)).collect();
        event = provider_links(ui, providers, theme).or(event);
        for item in interactions {
            ui.horizontal_wrapped(|ui| {
                badge(ui, &item.kind, theme.accent, theme);
                ui.label(RichText::new(&item.id).color(theme.text));
            });
        }
        event
    })
}

fn provider_links(ui: &mut Ui, providers: Vec<Link>, theme: &Theme) -> Option<UiEvent> {
    if providers.is_empty() {
        return None;
    }
    let mut event = None;
    row(ui, tr_views!(providers), theme, |ui| {
        ui.horizontal_wrapped(|ui| {
            let (known, unknown): (Vec<_>, Vec<_>) =
                providers.into_iter().partition(|link| link.event.is_some());
            event = chips(ui, known, theme);
            for link in unknown {
                badge(ui, &link.label, theme.neutral, theme);
            }
        });
    });
    event
}

fn interaction_card(
    ui: &mut Ui,
    records: &Records<'_>,
    item: &AddOnInteraction,
    theme: &Theme,
) -> Option<UiEvent> {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 24.0;
        let mut event = None;
        ui.horizontal_wrapped(|ui| {
            if pill_button(ui, Some(IconKind::Route), &item.id, false, theme).clicked() {
                event = Some(UiEvent::OpenDocument(item.file.clone()));
            }
            badge(ui, &item.kind, theme.accent, theme);
            let color = match item.severity.as_str() {
                "error" | "block" | "high" => theme.danger,
                "warning" | "warn" | "medium" => theme.warn,
                _ => theme.neutral,
            };
            badge(ui, &item.severity, color, theme);
        });
        for text in [&item.summary, &item.guidance] {
            if !text.is_empty() {
                ui.label(RichText::new(text).color(theme.text));
            }
        }
        let titles = item.contract_ids.iter().map(|id| {
            let contract = records.snapshot.add_on_contract(id);
            contract.map_or_else(
                || id.clone(),
                |contract| match contract.title.is_empty() {
                    true => id.clone(),
                    false => contract.title.clone(),
                },
            )
        });
        let titles: Vec<_> = titles.collect();
        names(ui, tr_views!(contracts), &titles, theme);
        event
    })
}

pub(crate) fn contracts(
    ui: &mut Ui,
    records: &Records<'_>,
    selected: &Selection<'_>,
    theme: &Theme,
) -> Option<UiEvent> {
    let contracts = &selected.contracts;
    let interactions = &selected.interactions;
    if contracts.is_empty() && interactions.is_empty() {
        nothing(ui, theme);
        return None;
    }
    let count = Some(contracts.len());
    section_header(ui, IconKind::Gate, tr_views!(contracts), count, theme);
    let mut event = masonry(ui, (contracts.len(), CARD_WIDTH), |ui, place| {
        let contract = contracts[place];
        let used = interactions
            .iter()
            .copied()
            .filter(|item| item.contract_ids.contains(&contract.id));
        let used: Vec<_> = used.collect();
        lazily(ui, &contract.id, |ui| {
            contract_card(ui, records, (contract, &used), theme)
        })
    });
    ui.add_space(6.0);
    let count = Some(interactions.len());
    section_header(ui, IconKind::Route, tr_views!(interactions), count, theme);
    let chosen = masonry(ui, (interactions.len(), CARD_WIDTH), |ui, place| {
        let item = interactions[place];
        lazily(ui, &item.id, |ui| {
            interaction_card(ui, records, item, theme)
        })
    });
    event = chosen.or(event);
    event
}

pub(crate) fn coverage(ui: &mut Ui, selected: &Selection<'_>, theme: &Theme) -> Option<UiEvent> {
    let tracked = &selected.tracked;
    let ignored = &selected.ignored;
    if tracked.is_empty() && ignored.is_empty() {
        nothing(ui, theme);
        return None;
    }
    let count = Some(tracked.len());
    section_header(ui, IconKind::Refs, tr_views!(tracked), count, theme);
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        for item in tracked {
            ui.horizontal_wrapped(|ui| {
                badge(ui, &item.loadout, theme.warn, theme);
                ui.label(RichText::new(&item.url).color(theme.text));
                ui.label(meta(&item.root, theme).monospace());
                let pin = short_revision(&item.pin);
                badge(ui, &pin, theme.accent, theme);
            });
        }
    });
    let mut drops: BTreeMap<&str, Vec<_>> = BTreeMap::new();
    let total = ignored.len();
    for item in ignored {
        drops.entry(&item.url).or_default().push(item);
    }
    ui.add_space(6.0);
    section_header(ui, IconKind::Close, tr_views!(ignored), Some(total), theme);
    for (url, items) in drops {
        card(ui, theme, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(url).strong().color(theme.text));
            for item in items {
                ui.horizontal_wrapped(|ui| {
                    ui.label(meta(&item.path, theme).monospace().color(theme.text));
                    ui.label(meta(&item.reason, theme));
                });
            }
        });
    }
    None
}
