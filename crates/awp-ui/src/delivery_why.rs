use crate::delivery_rows::{
    DeliveryState, RowKind, guard_summary, kind_icon, kind_name, owner_of, part_name, place_name,
};
use crate::delivery_view::{heading, loaded_name, opened, short, status_mark};
use crate::facts::{Link, fact, links};
use crate::icons::{IconKind, paint_icon};
use crate::policies_view::policy_links;
use crate::standing::{Standing, standing_badges};
use crate::theme::Theme;
use crate::view_filter::Index;
use crate::view_filter::ViewFilter;
use crate::widgets::{badge, empty_state, meta, pill_button, section_header};
use crate::{UiEvent, labels, tr_delivery, tr_relations};
use awp_core::{
    AnyEntityId, DeliveryItem, DeliveryReport, Guard, HarnessRecord, PremiseStatus, Scope,
    WorkspaceSnapshot,
};
use egui::{Label, RichText, Sense, Ui, Vec2};

fn wrapped(ui: &mut Ui, text: &str, theme: &Theme) {
    let text = RichText::new(text).size(12.5).color(theme.text);
    ui.add(Label::new(text).wrap());
}

fn title(ui: &mut Ui, (icon, name): (IconKind, &str), note: &str, theme: &Theme) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
        paint_icon(ui.painter(), rect, icon, theme.accent, 1.4);
        let name = RichText::new(name).size(14.0).strong().color(theme.text);
        ui.add(Label::new(name).truncate());
    });
    ui.label(meta(note, theme));
}

fn paths(ui: &mut Ui, snapshot: &WorkspaceSnapshot, paths: &[Vec<String>], theme: &Theme) {
    for (place, path) in paths.iter().enumerate() {
        ui.horizontal_top(|ui| {
            let number = (place + 1).to_string();
            ui.label(meta(number, theme).monospace());
            ui.vertical(|ui| {
                wrapped(ui, &place_name(snapshot, owner_of(path)), theme);
                if place == 0 && paths.len() > 1 {
                    ui.label(meta(tr_delivery!(counted_here), theme));
                }
            });
        });
    }
}

pub(crate) fn status_color(status: PremiseStatus, theme: &Theme) -> egui::Color32 {
    match status {
        PremiseStatus::Accepted => theme.ok,
        PremiseStatus::Deprecated | PremiseStatus::Superseded => theme.neutral,
        PremiseStatus::Falsified => theme.danger,
        _ => theme.warn,
    }
}

pub(crate) fn guard_facts(ui: &mut Ui, guard: &Guard, theme: &Theme) {
    let baseline = guard.baseline.as_deref();
    let baseline = baseline.unwrap_or(tr_delivery!(not_declared));
    fact(ui, tr_delivery!(baseline), baseline, theme);
    let review = guard.review_when.as_deref().unwrap_or_default();
    fact(ui, tr_delivery!(review_when), review, theme);
    let confidence = guard.confidence.map(|value| value.to_string());
    let confidence = confidence.unwrap_or_default();
    fact(ui, tr_delivery!(confidence), &confidence, theme);
}

fn guard_state(ui: &mut Ui, snapshot: &WorkspaceSnapshot, id: &str, theme: &Theme) {
    let mut guards = snapshot.guards.iter();
    let Some(guard) = guards.find(|item| item.id.as_str() == id) else {
        return;
    };
    ui.horizontal(|ui| {
        let status = labels::tenet_status(guard.status);
        badge(ui, status, status_color(guard.status, theme), theme);
        badge(ui, labels::guard_mode(&guard.mode), theme.accent, theme);
    });
    guard_facts(ui, guard, theme);
}

fn item_facts(ui: &mut Ui, limit: Option<u64>, item: &DeliveryItem, theme: &Theme) {
    if let Some((_, text, color)) = status_mark(item.status, theme) {
        badge(ui, text, color, theme);
    }
    if item.exceeds_limit {
        badge(ui, tr_delivery!(over_limit), theme.warn, theme);
    }
    let unknown = tr_delivery!(unknown);
    for (name, revision) in [
        (tr_delivery!(revision_source), &item.source_rev),
        (tr_delivery!(revision_installed), &item.installed_rev),
    ] {
        fact(ui, name, revision.as_deref().map_or(unknown, short), theme);
    }
    fact(
        ui,
        tr_delivery!(loaded),
        loaded_name(item.loaded_state, theme).0,
        theme,
    );
    let size = match (item.file_chars, limit) {
        (None, _) => unknown.to_owned(),
        (Some(count), None) => format!(tr_delivery!(chars_fmt), count = count),
        (Some(count), Some(limit)) => {
            format!(tr_delivery!(chars_limit_fmt), count = count, limit = limit)
        }
    };
    fact(ui, tr_delivery!(size), &size, theme);
}

fn skill_patches(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    item: &DeliveryItem,
    theme: &Theme,
) -> Option<UiEvent> {
    if item.skill_patches.is_empty() {
        return None;
    }
    let index = Index::new(snapshot);
    let patches = item.skill_patches.iter();
    let patches = patches.map(|id| Link {
        icon: IconKind::Fix,
        hint: tr_relations!(skill_patch_hint).to_owned(),
        ..Link::symbol(&index, &id.clone().into()).tinted(theme.accent2)
    });
    let title = tr_relations!(skill_patches);
    links(ui, title, patches.collect(), theme)
}

fn policy_of(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    item: &DeliveryItem,
    theme: &Theme,
) -> Option<UiEvent> {
    let (id, _) = item.id.rsplit_once('/')?;
    let policy = snapshot
        .policies
        .iter()
        .find(|item| item.id.as_str() == id)?;
    policy_links(ui, snapshot, std::slice::from_ref(&policy.id), theme)
}

#[derive(Default)]
pub struct WhyHere {
    pub source: Option<UiEvent>,
    pub event: Option<UiEvent>,
}

pub fn why_here(
    ui: &mut Ui,
    (snapshot, report): (&WorkspaceSnapshot, &DeliveryReport),
    state: &DeliveryState,
    theme: &Theme,
) -> WhyHere {
    let rows = state.rows(report);
    let row = rows.iter().find(|row| state.cursor.is_at(&row.stop.key));
    let Some(row) = row else {
        let hint = tr_delivery!(select_row_hint);
        empty_state(ui, IconKind::Info, tr_delivery!(select_row), hint, theme);
        return WhyHere::default();
    };
    let mut patched = None;
    match &row.kind {
        RowKind::Item(item) | RowKind::Path(item, _) => {
            let named = (kind_icon(item.kind), item.name.as_str());
            title(ui, named, kind_name(item.kind), theme);
            heading(ui, tr_delivery!(why_here), theme);
            paths(ui, snapshot, &item.paths, theme);
            ui.add_space(4.0);
            let harness = report
                .harness
                .as_deref()
                .and_then(|id| snapshot.harness(id));
            let limit = harness.and_then(|item| item.file_char_limit);
            item_facts(ui, limit, item, theme);
            guard_state(ui, snapshot, &item.id, theme);
            patched = skill_patches(ui, snapshot, item, theme);
            patched = policy_of(ui, snapshot, item, theme).or(patched);
        }
        RowKind::LeftOut(count) => {
            let text = format!(tr_delivery!(left_out_fmt), count = count);
            title(ui, (IconKind::Lock, &text), "", theme);
            for omission in &report.left_out_not_approved {
                let note = guard_summary(snapshot, &omission.id);
                let note = note.unwrap_or_else(|| omission.reason.clone());
                fact(ui, &part_name(snapshot, &omission.id), &note, theme);
            }
        }
        RowKind::Omission(omission) => {
            let name = part_name(snapshot, &omission.id);
            title(ui, (IconKind::Lock, &name), &omission.reason, theme);
            guard_state(ui, snapshot, &omission.id, theme);
            heading(ui, tr_delivery!(why_left_out), theme);
            paths(ui, snapshot, &omission.paths, theme);
        }
    }
    let source = opened(row);
    if source.is_none() && !matches!(row.kind, RowKind::LeftOut(_)) {
        ui.add_space(4.0);
        ui.label(meta(tr_delivery!(no_source), theme));
    }
    WhyHere {
        source,
        event: patched,
    }
}

pub fn open_source_button(ui: &mut Ui, event: UiEvent, theme: &Theme) -> Option<UiEvent> {
    ui.add_space(4.0);
    let label = tr_delivery!(open_source);
    pill_button(ui, Some(IconKind::Code), label, false, theme)
        .clicked()
        .then_some(event)
}

fn standing_facts(ui: &mut Ui, standing: &Standing<'_>, today: &str, theme: &Theme) {
    ui.horizontal_wrapped(|ui| standing_badges(ui, standing, today, theme));
    let number = |value: Option<u8>| value.map_or(String::new(), |value| value.to_string());
    let confidence = standing.confidence;
    let confidence = confidence.map(|value| format!(tr_relations!(percent_fmt), value = value));
    for (name, value) in [
        (tr_delivery!(priority), number(standing.priority).as_str()),
        (
            tr_delivery!(confidence),
            confidence.as_deref().unwrap_or_default(),
        ),
        (
            tr_relations!(review_by),
            standing.review_by.unwrap_or_default(),
        ),
        (
            tr_delivery!(review_when),
            standing.review_when.unwrap_or_default(),
        ),
    ] {
        fact(ui, name, value, theme);
    }
}

pub fn entity_facts(
    ui: &mut Ui,
    (snapshot, today): (&WorkspaceSnapshot, &str),
    id: &AnyEntityId,
    theme: &Theme,
) {
    let Some(symbol) = snapshot.symbol(id) else {
        return;
    };
    let named = (IconKind::for_symbol(symbol.kind), symbol.label());
    title(ui, named, labels::symbol_kind(symbol.kind), theme);
    if symbol.summary != symbol.label() && !symbol.summary.is_empty() {
        wrapped(ui, &symbol.summary, theme);
    }
    let standing = Standing::of(snapshot, id);
    if let AnyEntityId::Guard(id) = id
        && let (Some(guard), Some(standing)) = (snapshot.guard(id), standing)
    {
        badge(ui, labels::guard_mode(&guard.mode), theme.accent, theme);
        let rest = Standing {
            confidence: None,
            review_when: None,
            ..standing
        };
        standing_facts(ui, &rest, today, theme);
        guard_facts(ui, guard, theme);
    } else if let Some(standing) = standing {
        standing_facts(ui, &standing, today, theme);
    }
    let Some(span) = &symbol.span else {
        return;
    };
    let place = format!(
        tr_delivery!(location_fmt),
        path = span.file,
        line = span.start_line
    );
    fact(ui, tr_delivery!(source), &place, theme);
}

pub fn harness_card(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    harness: &HarnessRecord,
    theme: &Theme,
) -> Option<UiEvent> {
    let mut event = None;
    crate::widgets::card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        section_header(ui, IconKind::Bolt, &harness.name, None, theme);
        let unknown = tr_delivery!(not_declared);
        let listed = |items: &Option<Vec<String>>| match items.as_deref() {
            None => unknown.to_owned(),
            Some([]) => tr_delivery!(declared_empty).to_owned(),
            Some(items) => items.join(", "),
        };
        let limit = harness
            .file_char_limit
            .map(|limit| format!(tr_delivery!(chars_fmt), count = limit));
        let budget = harness
            .owned_token_budget
            .map(|tokens| format!(tr_delivery!(tokens_fmt), count = tokens));
        let or_unknown = |value: Option<String>| value.unwrap_or_else(|| unknown.to_owned());
        for (name, value) in [
            (tr_delivery!(file_order), listed(&harness.instruction_files)),
            (tr_delivery!(file_limit), or_unknown(limit)),
            (tr_delivery!(budget), or_unknown(budget)),
            (
                tr_delivery!(trust_rule),
                or_unknown(harness.trust_rule.clone()),
            ),
            (tr_delivery!(hook_events), listed(&harness.hook_events)),
            (
                tr_delivery!(supported_kinds),
                listed(&harness.supported_kinds),
            ),
            (
                tr_delivery!(independent_roles),
                listed(&harness.independent_roles),
            ),
        ] {
            fact(ui, name, &value, theme);
        }
        let users = snapshot.profiles.iter();
        let users = users.filter(|profile| profile.harnesses.contains(&harness.id));
        ui.horizontal_wrapped(|ui| {
            ui.label(meta(tr_delivery!(used_by_profiles), theme));
            for profile in users {
                let name = part_name(snapshot, profile.id.as_str());
                if pill_button(ui, Some(IconKind::Profile), &name, false, theme).clicked() {
                    event = Some(UiEvent::Select(profile.id.clone().into()));
                }
            }
        });
    });
    event
}

pub fn harness_overview(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: ViewFilter<'_>,
    theme: &Theme,
) -> Option<UiEvent> {
    if snapshot.harnesses.is_empty() {
        let hint = tr_delivery!(no_harnesses_hint);
        empty_state(ui, IconKind::Bolt, tr_delivery!(no_harnesses), hint, theme);
        return None;
    }
    let mut event = None;
    let harnesses = snapshot.harnesses.iter();
    for harness in harnesses.filter(|item| filter.holds(&item.id, &Scope::Workspace)) {
        event = harness_card(ui, snapshot, harness, theme).or(event);
        let label = tr_delivery!(view_effective);
        if pill_button(ui, Some(IconKind::Bolt), label, false, theme).clicked() {
            event = Some(UiEvent::OpenHarness(harness.id.clone()));
        }
        ui.add_space(6.0);
    }
    event
}
