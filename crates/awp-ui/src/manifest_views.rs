use crate::catalog_view::state_color;
use crate::facts::{Link, chips, fact, lazily, links, masonry, row};
use crate::icons::IconKind;
use crate::lookup::Lookup;
use crate::record::Node;
use crate::theme::{Theme, cr, with_alpha};
use crate::tiles::{MatrixRow, Tile, matrix, tiles};
use crate::widgets::{badge, card, empty_state, meta, pill_button, section_header};
use crate::workflow_choice::is_short;
use crate::{UiEvent, labels, tr, tr_remote, tr_views};
use awp_core::{AddOnKind, FileId, SymbolKind};
use egui::{Color32, Frame, Margin, RichText, Ui};
use std::collections::BTreeMap;

const CARD_WIDTH: f32 = 380.0;
const DEEPEST: usize = 5;

pub(crate) fn phrase(ui: &mut Ui, text: &str, color: Color32, theme: &Theme) {
    if is_short(text) && !text.contains('\n') {
        badge(ui, text, color, theme);
        return;
    }
    Frame::new()
        .fill(with_alpha(color, 0.13))
        .corner_radius(cr(7.0))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).color(theme.text));
        });
}

fn plain(label: &str) -> Link {
    Link {
        label: label.to_owned(),
        icon: IconKind::Document,
        color: None,
        hint: String::new(),
        event: None,
    }
}

fn texts(ui: &mut Ui, lookup: &Lookup<'_>, values: &[&str], theme: &Theme) -> Option<UiEvent> {
    let (short, long): (Vec<&str>, Vec<&str>) = values.iter().partition(|text| is_short(text));
    let mut event = None;
    if !short.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for text in short {
                match lookup.reference(text) {
                    Some(link) => event = chips(ui, vec![link], theme).or(event.take()),
                    None => badge(ui, text, theme.neutral, theme),
                }
            }
        });
    }
    for text in long {
        match lookup.reference(text) {
            Some(link) => event = chips(ui, vec![link], theme).or(event),
            None => {
                ui.label(RichText::new(text).color(theme.text));
            }
        }
    }
    event
}

pub(crate) fn node_rows(
    ui: &mut Ui,
    lookup: &Lookup<'_>,
    (node, skipped): (&Node, &[&str]),
    depth: usize,
    theme: &Theme,
) -> Option<UiEvent> {
    let mut event = None;
    for (place, (key, value)) in node.entries().iter().enumerate() {
        if skipped.contains(&key.as_str()) || value.is_empty() {
            continue;
        }
        let is_flat = match value {
            Node::Text(_) => true,
            Node::List(items) => items.iter().all(|item| matches!(item, Node::Text(_))),
            Node::Map(_) => false,
        };
        match value {
            Node::Text(text) if lookup.reference(text).is_none() => fact(ui, key, text, theme),
            _ if is_flat => {
                row(ui, key, theme, |ui| {
                    event = texts(ui, lookup, &value.texts(), theme).or(event.take());
                });
            }
            _ if depth >= DEEPEST => fact(ui, key, "…", theme),
            _ => {
                ui.label(RichText::new(key).color(theme.text_faint));
                let inner = ui.indent((key, place, depth), |ui| {
                    nested(ui, lookup, value, depth + 1, theme)
                });
                event = inner.inner.or(event);
            }
        }
    }
    event
}

fn nested(
    ui: &mut Ui,
    lookup: &Lookup<'_>,
    node: &Node,
    depth: usize,
    theme: &Theme,
) -> Option<UiEvent> {
    let Node::List(items) = node else {
        return node_rows(ui, lookup, (node, &[]), depth, theme);
    };
    let mut event = None;
    for (place, item) in items.iter().enumerate() {
        if place > 0 {
            ui.separator();
        }
        let shown = ui.push_id(place, |ui| match item {
            Node::Text(text) => texts(ui, lookup, &[text.as_str()], theme),
            Node::List(_) if depth >= DEEPEST => None,
            Node::List(_) => nested(ui, lookup, item, depth + 1, theme),
            Node::Map(_) => node_rows(ui, lookup, (item, &[]), depth, theme),
        });
        event = shown.inner.or(event);
    }
    event
}

fn cards(
    ui: &mut Ui,
    lookup: &Lookup<'_>,
    (title, node): (&str, &Node),
    theme: &Theme,
) -> Option<UiEvent> {
    let items = node.named();
    section_header(ui, IconKind::Folder, title, Some(items.len()), theme);
    masonry(ui, (items.len(), CARD_WIDTH), |ui, place| {
        let (name, item) = items[place];
        lazily(ui, &[title, &place.to_string()].join("/"), |ui| {
            card(ui, theme, |ui| {
                ui.set_width(ui.available_width());
                if !name.is_empty() {
                    ui.label(RichText::new(name).strong().color(theme.text));
                }
                match item {
                    Node::Map(_) => node_rows(ui, lookup, (item, &["id"]), 0, theme),
                    _ => nested(ui, lookup, item, 0, theme),
                }
            })
        })
    })
}

fn is_plain(node: &Node) -> bool {
    match node {
        Node::Text(_) => true,
        Node::List(items) => items.iter().all(|item| matches!(item, Node::Text(_))),
        Node::Map(entries) => entries
            .iter()
            .all(|(_, item)| matches!(item, Node::Text(_))),
    }
}

fn record(
    ui: &mut Ui,
    lookup: &Lookup<'_>,
    (node, skipped): (&Node, &[&str]),
    theme: &Theme,
) -> Option<UiEvent> {
    if let Node::Text(_) | Node::List(_) = node {
        return match is_plain(node) {
            true => card(ui, theme, |ui| {
                ui.set_width(ui.available_width());
                texts(ui, lookup, &node.texts(), theme)
            }),
            false => cards(ui, lookup, (tr_views!(entries), node), theme),
        };
    }
    let entries = node.entries().iter();
    let entries =
        entries.filter(|(key, item)| !skipped.contains(&key.as_str()) && !item.is_empty());
    let (flat, deep): (Vec<_>, Vec<_>) = entries.partition(|(_, item)| is_plain(item));
    let mut event = None;
    if !flat.is_empty() {
        let flat = Node::Map(flat.into_iter().cloned().collect());
        event = card(ui, theme, |ui| {
            ui.set_width(ui.available_width());
            node_rows(ui, lookup, (&flat, &[]), 0, theme)
        });
    }
    for (key, item) in deep {
        event = cards(ui, lookup, (key, item), theme).or(event);
    }
    event
}

fn nothing(ui: &mut Ui, theme: &Theme) {
    let (title, hint) = (tr!(preview_empty), tr_views!(no_match));
    empty_state(ui, IconKind::Document, title, hint, theme);
}

pub(crate) fn checks_of(node: &Node) -> &Node {
    match node.get("checks") {
        checks if checks.is_empty() => node,
        checks => checks,
    }
}

pub(crate) fn check_rules(
    ui: &mut Ui,
    lookup: &Lookup<'_>,
    check: &Node,
    theme: &Theme,
) -> Option<UiEvent> {
    let rules = match check {
        Node::List(rules) => &rules[..],
        rule => std::slice::from_ref(rule),
    };
    let mut event = None;
    for (place, rule) in rules.iter().enumerate() {
        if place > 0 {
            ui.separator();
        }
        event = assertion(ui, lookup, rule, theme).or(event);
    }
    event
}

pub(crate) fn verification(
    ui: &mut Ui,
    lookup: &Lookup<'_>,
    node: &Node,
    theme: &Theme,
) -> Option<UiEvent> {
    let checks = checks_of(node).named();
    let title = tr_views!(document_checks);
    section_header(ui, IconKind::Check, title, Some(checks.len()), theme);
    masonry(ui, (checks.len(), CARD_WIDTH), |ui, place| {
        let (name, check) = checks[place];
        lazily(ui, &["check", &place.to_string()].join("/"), |ui| {
            card(ui, theme, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(name).strong().color(theme.text));
                check_rules(ui, lookup, check, theme)
            })
        })
    })
}

fn assertion(ui: &mut Ui, lookup: &Lookup<'_>, rule: &Node, theme: &Theme) -> Option<UiEvent> {
    let files = ["path", "file", "target"];
    let wanted = ["contains", "must_contain", "mustContain", "includes"];
    let banned = ["excludes", "must_exclude", "mustExclude", "not_contains"];
    let path = rule.first(&files);
    if !path.is_empty() {
        ui.label(meta(path, theme).monospace().color(theme.accent));
    }
    for (label, keys, color) in [
        (tr_views!(must_contain), wanted, theme.ok),
        (tr_views!(must_exclude), banned, theme.danger),
    ] {
        let values = keys.iter().flat_map(|key| rule.get(key).texts());
        let values: Vec<_> = values.collect();
        if !values.is_empty() {
            row(ui, label, theme, |ui| {
                for text in values {
                    phrase(ui, text, color, theme);
                }
            });
        }
    }
    let shown = [&files[..], &wanted, &banned, &["id", "name"]].concat();
    match rule {
        Node::Map(_) => node_rows(ui, lookup, (rule, &shown), 1, theme),
        _ => nested(ui, lookup, rule, 1, theme),
    }
}

pub(crate) fn retired(
    ui: &mut Ui,
    lookup: &Lookup<'_>,
    node: &Node,
    theme: &Theme,
) -> Option<UiEvent> {
    let skills = match node.get("skills") {
        skills if skills.is_empty() => node,
        skills => skills,
    };
    let mut groups: BTreeMap<&str, Vec<(&str, &Node)>> = BTreeMap::new();
    let entries = skills.named().into_iter();
    for (name, item) in entries.filter(|(name, _)| *name != "meta") {
        let decision = item.first(&["decision", "status"]);
        groups.entry(decision).or_default().push((name, item));
    }
    let mut event = None;
    if let about @ Node::Map(_) = node.get("meta") {
        event = card(ui, theme, |ui| {
            ui.set_width(ui.available_width());
            node_rows(ui, lookup, (about, &[]), 0, theme)
        });
    }
    if groups.is_empty() {
        nothing(ui, theme);
    }
    for (decision, items) in groups {
        ui.add_space(4.0);
        let title = match decision {
            "" => tr_views!(no_state),
            decision => decision,
        };
        section_header(ui, IconKind::Skill, title, Some(items.len()), theme);
        let chosen = masonry(ui, (items.len(), CARD_WIDTH), |ui, place| {
            let (name, item) = items[place];
            lazily(ui, name, |ui| {
                card(ui, theme, |ui| {
                    ui.set_width(ui.available_width());
                    let mut event = None;
                    ui.horizontal_wrapped(|ui| {
                        match lookup.named(SymbolKind::Skill, name) {
                            Some(link) => event = chips(ui, vec![link], theme),
                            None => {
                                ui.label(RichText::new(name).strong().color(theme.text));
                            }
                        }
                        badge(ui, title, state_color(decision, theme), theme);
                    });
                    fact(ui, tr_views!(intent), item.get("intent").text(), theme);
                    fact(ui, tr_views!(reason), item.get("why").text(), theme);
                    let homes = item.get("need_lives_in").texts();
                    if !homes.is_empty() {
                        row(ui, tr_views!(need_lives_in), theme, |ui| {
                            event = texts(ui, lookup, &homes, theme).or(event.take());
                        });
                    }
                    let shown = ["decision", "status", "intent", "why", "need_lives_in", "id"];
                    node_rows(ui, lookup, (item, &shown), 0, theme).or(event)
                })
            })
        });
        event = chosen.or(event);
    }
    event
}

pub(crate) fn rubric(
    ui: &mut Ui,
    lookup: &Lookup<'_>,
    node: &Node,
    theme: &Theme,
) -> Option<UiEvent> {
    let criteria = node.get("criteria").named();
    if criteria.is_empty() {
        return record(ui, lookup, (node, &[]), theme);
    }
    let mut event = record(ui, lookup, (node, &["criteria"]), theme);
    let title = tr_views!(criteria);
    section_header(ui, IconKind::Gate, title, Some(criteria.len()), theme);
    let chosen = masonry(ui, (criteria.len(), CARD_WIDTH), |ui, place| {
        let (id, item) = criteria[place];
        lazily(ui, &["criterion", &place.to_string()].join("/"), |ui| {
            card(ui, theme, |ui| criterion(ui, lookup, (id, item), theme))
        })
    });
    event = chosen.or(event);
    event
}

fn criterion(
    ui: &mut Ui,
    lookup: &Lookup<'_>,
    (id, item): (&str, &Node),
    theme: &Theme,
) -> Option<UiEvent> {
    ui.set_width(ui.available_width());
    ui.horizontal_wrapped(|ui| {
        let name = match item.first(&["name", "title"]) {
            "" => id,
            name => name,
        };
        ui.label(RichText::new(name).size(13.0).strong().color(theme.text));
        if name != id {
            ui.label(meta(id, theme).monospace());
        }
        let kind = item.get("type").text();
        if !kind.is_empty() {
            badge(ui, kind, theme.accent2, theme);
        }
        for target in item.get("applies_to").texts() {
            badge(ui, target, theme.accent, theme);
        }
    });
    let levels = match item.get("levels") {
        Node::List(levels) => levels
            .iter()
            .enumerate()
            .map(|(place, level)| {
                let mark = match level.first(&["score", "level", "value"]) {
                    "" => (place + 1).to_string(),
                    mark => mark.to_owned(),
                };
                let text = level.first(&["text", "label", "description", "name"]);
                let text = if text.is_empty() { level.text() } else { text };
                (mark, text)
            })
            .collect(),
        Node::Map(levels) => levels
            .iter()
            .map(|(mark, level)| (mark.clone(), level.text()))
            .collect(),
        Node::Text(_) => Vec::new(),
    };
    let last = levels.len().saturating_sub(1).max(1) as f32;
    for (place, (mark, text)) in levels.iter().enumerate() {
        ui.horizontal_top(|ui| {
            let tone = crate::theme::lerp_color(theme.danger, theme.ok, place as f32 / last);
            badge(ui, mark, tone, theme);
            ui.vertical(|ui| ui.label(RichText::new(*text).color(theme.text)));
        });
    }
    let reasons = item.get("reasons").texts();
    let mut event = None;
    if !reasons.is_empty() {
        row(ui, tr_views!(reasons), theme, |ui| {
            event = texts(ui, lookup, &reasons, theme);
        });
    }
    let shown = [
        "id",
        "name",
        "title",
        "type",
        "applies_to",
        "levels",
        "reasons",
    ];
    node_rows(ui, lookup, (item, &shown), 0, theme).or(event)
}

fn members(node: &Node) -> Vec<(&str, &str)> {
    let members = node.get("members").items().iter();
    members
        .map(|member| match member {
            Node::Text(name) => (name.as_str(), ""),
            member => (
                member.first(&["ref", "id", "name"]),
                member.get("kind").text(),
            ),
        })
        .filter(|(name, _)| !name.is_empty())
        .collect()
}

fn membership(
    ui: &mut Ui,
    lookup: &Lookup<'_>,
    (title, kind, owners): (&str, SymbolKind, &[(&str, &Node)]),
    theme: &Theme,
) -> Option<UiEvent> {
    let held: Vec<_> = owners.iter().map(|(_, node)| members(node)).collect();
    let mut names: Vec<_> = held.iter().flatten().copied().collect();
    names.sort_unstable();
    names.dedup();
    if names.is_empty() {
        return None;
    }
    let columns = owners.iter().map(|(name, node)| {
        let label = match node.first(&["name", "label"]) {
            "" => *name,
            label => label,
        };
        let found = lookup
            .named(kind, name)
            .or_else(|| lookup.named(kind, label));
        found.unwrap_or_else(|| plain(label))
    });
    let columns: Vec<_> = columns.collect();
    let rows = names.iter().map(|(name, _)| {
        let slug = crate::view_filter::slug(name);
        let found = lookup.named(SymbolKind::Loadout, slug);
        let found = found.or_else(|| lookup.reference(name));
        MatrixRow {
            link: found.unwrap_or_else(|| plain(name)),
            cells: held
                .iter()
                .map(|held| held.iter().any(|(other, _)| other == name))
                .collect(),
        }
    });
    let rows: Vec<_> = rows.collect();
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        section_header(ui, IconKind::Profile, title, Some(owners.len()), theme);
        matrix(ui, title, (&columns, &rows), theme)
    })
}

fn policy(ui: &mut Ui, lookup: &Lookup<'_>, node: &Node, theme: &Theme) -> Option<UiEvent> {
    let shared = node.get("hostGlobalProject");
    let hosts = match shared.get("hosts") {
        hosts if hosts.is_empty() => node.get("hosts"),
        hosts => hosts,
    };
    let profiles = node.get("profiles").named();
    let hosts = hosts.named();
    let mut event = None;
    for (title, kind, owners) in [
        (tr!(profiles), SymbolKind::Profile, &profiles),
        (tr_views!(hosts), SymbolKind::Profile, &hosts),
    ] {
        event = membership(ui, lookup, (title, kind, owners), theme).or(event);
    }
    record(ui, lookup, (node, &["profiles"]), theme).or(event)
}

fn fleet(ui: &mut Ui, lookup: &Lookup<'_>, node: &Node, theme: &Theme) -> Option<UiEvent> {
    let hosts = node.items();
    let held = hosts.iter().map(|host| host.get("harnesses").texts());
    let held: Vec<_> = held.collect();
    let mut names: Vec<_> = held.iter().flatten().copied().collect();
    names.sort_unstable();
    names.dedup();
    let columns: Vec<_> = names.iter().map(|name| plain(name)).collect();
    let rows = hosts.iter().zip(&held).map(|(host, held)| MatrixRow {
        link: plain(host.first(&["label", "name", "id"])),
        cells: names.iter().map(|name| held.contains(name)).collect(),
    });
    let rows: Vec<_> = rows.collect();
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        let title = tr_views!(hosts);
        section_header(ui, IconKind::Profile, title, Some(rows.len()), theme);
        matrix(ui, title, (&columns, &rows), theme);
    });
    record(ui, lookup, (node, &[]), theme)
}

fn seats(ui: &mut Ui, lookup: &Lookup<'_>, node: &Node, theme: &Theme) -> Option<UiEvent> {
    let seats = node.get("advisers").named();
    let mut names: Vec<_> = seats
        .iter()
        .flat_map(|(_, seat)| seat.get("loadouts").texts())
        .collect();
    names.sort_unstable();
    names.dedup();
    let mounted = |name: &&str| {
        let found = lookup.named(SymbolKind::Loadout, crate::view_filter::slug(name));
        found.unwrap_or_else(|| plain(name))
    };
    let columns: Vec<_> = names.iter().map(mounted).collect();
    let rows = seats.iter().map(|(id, seat)| {
        let held = seat.get("loadouts").texts();
        let found = lookup.named(SymbolKind::Adviser, id);
        MatrixRow {
            link: found.unwrap_or_else(|| plain(seat.first(&["name", "id"]))),
            cells: names.iter().map(|name| held.contains(name)).collect(),
        }
    });
    let rows: Vec<_> = rows.collect();
    let event = card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        let title = tr_remote!(scope_advisers);
        section_header(ui, IconKind::Profile, title, Some(rows.len()), theme);
        matrix(ui, title, (&columns, &rows), theme)
    });
    record(ui, lookup, (node, &["advisers"]), theme).or(event)
}

fn registries(ui: &mut Ui, lookup: &Lookup<'_>, node: &Node, theme: &Theme) -> Option<UiEvent> {
    let items = node.get("registries").named();
    let title = tr_views!(registries);
    section_header(ui, IconKind::Globe, title, Some(items.len()), theme);
    let event = masonry(ui, (items.len(), CARD_WIDTH), |ui, place| {
        let (name, item) = items[place];
        card(ui, theme, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(name).strong().color(theme.text));
                let kind = item.get("type").text();
                if !kind.is_empty() {
                    badge(ui, kind, theme.accent2, theme);
                }
                match item.get("enabled").text() {
                    "true" => badge(ui, tr_views!(enabled), theme.ok, theme),
                    "false" => badge(ui, tr_views!(disabled), theme.neutral, theme),
                    _ => {}
                }
            });
            let shown = ["id", "type", "enabled"];
            node_rows(ui, lookup, (item, &shown), 0, theme)
        })
    });
    record(ui, lookup, (node, &["registries"]), theme).or(event)
}

fn assets(ui: &mut Ui, lookup: &Lookup<'_>, id: &FileId, theme: &Theme) -> Option<UiEvent> {
    let items = lookup.snapshot.catalog_add_ons.iter();
    let items: Vec<_> = items.filter(|item| item.span.file == *id).collect();
    let kinds = [
        AddOnKind::Skill,
        AddOnKind::Hook,
        AddOnKind::Instruction,
        AddOnKind::Mcp,
        AddOnKind::Subagent,
        AddOnKind::Patch,
    ];
    let count = |kind| items.iter().filter(|item| item.kind == kind).count();
    let shown = kinds.map(|kind| Tile {
        icon: IconKind::Bolt,
        label: labels::add_on_kind(kind),
        count: count(kind),
        color: theme.accent,
        event: None,
    });
    let shown = shown.into_iter().filter(|tile| tile.count > 0);
    let mut event = tiles(ui, shown.collect(), theme);
    let mut states: BTreeMap<&str, usize> = BTreeMap::new();
    for item in &items {
        *states.entry(&item.status).or_default() += 1;
    }
    ui.horizontal_wrapped(|ui| {
        for (state, count) in states.iter().filter(|(state, _)| !state.is_empty()) {
            let text = [state, count.to_string().as_str()].join(" · ");
            badge(ui, &text, state_color(state, theme), theme);
        }
    });
    let kinds: Vec<_> = kinds.into_iter().filter(|kind| count(*kind) > 0).collect();
    let chosen = masonry(ui, (kinds.len(), CARD_WIDTH), |ui, place| {
        let kind = kinds[place];
        let title = labels::add_on_kind(kind);
        lazily(ui, title, |ui| {
            card(ui, theme, |ui| {
                ui.set_width(ui.available_width());
                section_header(ui, IconKind::Bolt, title, Some(count(kind)), theme);
                let mut event = None;
                ui.horizontal_wrapped(|ui| {
                    for item in items.iter().filter(|item| item.kind == kind) {
                        let icon = Some(IconKind::Bolt);
                        let button = pill_button(ui, icon, &item.name, false, theme);
                        if button.on_hover_text(&item.description).clicked() {
                            let target = lookup.reference(&item.id).and_then(|link| link.event);
                            event = target.or_else(|| Some(UiEvent::Reveal(item.span.clone())));
                        }
                    }
                });
                event
            })
        })
    });
    event = chosen.or(event);
    event
}

pub(crate) fn manifest(
    ui: &mut Ui,
    lookup: &Lookup<'_>,
    (id, node): (&FileId, &Node),
    theme: &Theme,
) -> Option<UiEvent> {
    let has = |key: &str| !node.get(key).is_empty();
    let is_fleet = node
        .items()
        .iter()
        .any(|host| !host.get("harnesses").is_empty());
    if has("assets") {
        let event = assets(ui, lookup, id, theme);
        return record(ui, lookup, (node, &["assets"]), theme).or(event);
    }
    if has("advisers") {
        return seats(ui, lookup, node, theme);
    }
    if has("registries") {
        return registries(ui, lookup, node, theme);
    }
    if is_fleet {
        return fleet(ui, lookup, node, theme);
    }
    if has("profiles") || has("hostGlobalProject") {
        return policy(ui, lookup, node, theme);
    }
    if node.is_empty() {
        nothing(ui, theme);
        return None;
    }
    let own = lookup.snapshot.loadouts.iter();
    let own = own.filter(|item| item.span.file == *id);
    let own = own.map(|item| Link::symbol(&lookup.index, &item.id.clone().into()));
    let event = links(ui, tr!(loadouts), own.collect(), theme);
    record(ui, lookup, (node, &[]), theme).or(event)
}
