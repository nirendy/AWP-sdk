use crate::delivery_why::{guard_facts, status_color};
use crate::facts::{fact, lazily, masonry, tenets};
use crate::icons::IconKind;
use crate::remote::scope_badge;
use crate::theme::Theme;
use crate::view_filter::{Index, ViewFilter};
use crate::widgets::{badge, card, empty_state, pill_button, section_header};
use crate::{UiEvent, labels, tr, tr_remote};
use awp_core::{AnyEntityId, Guard, GuardId, GuardMode, PrincipleId, WorkspaceSnapshot};
use egui::{Color32, RichText, Ui};

const CARD_WIDTH: f32 = 360.0;

fn mode_color(mode: &GuardMode, theme: &Theme) -> Color32 {
    match mode {
        GuardMode::Block => theme.danger,
        GuardMode::Warn | GuardMode::Ratchet => theme.warn,
        GuardMode::Audit | GuardMode::Custom(_) | GuardMode::Unspecified => theme.accent,
    }
}

fn merged(tenets: &[AnyEntityId], principles: &[PrincipleId]) -> Vec<AnyEntityId> {
    let mut ids = tenets.to_vec();
    for id in principles.iter().cloned().map(AnyEntityId::from) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

fn guard_card(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    index: &Index<'_>,
    (guard, is_open): (&Guard, bool),
    theme: &Theme,
) -> Option<UiEvent> {
    let id = AnyEntityId::from(guard.id.clone());
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 24.0;
        let mut event = None;
        ui.horizontal_wrapped(|ui| {
            let label = index.label(&id);
            if pill_button(ui, Some(IconKind::Guard), &label, is_open, theme).clicked() {
                event = Some(UiEvent::Select(id.clone()));
            }
            let color = mode_color(&guard.mode, theme);
            badge(ui, labels::guard_mode(&guard.mode), color, theme);
            let color = status_color(guard.status, theme);
            badge(ui, labels::tenet_status(guard.status), color, theme);
            let scope = index.scope(&id, &guard.span.file);
            event = scope_badge(ui, &scope, snapshot, theme).or(event.take());
            let label = tr_remote!(open_source);
            if is_open && pill_button(ui, Some(IconKind::Code), label, false, theme).clicked() {
                event = Some(UiEvent::Reveal(guard.span.clone()));
            }
        });
        ui.label(RichText::new(&guard.prevents).size(13.0).color(theme.text));
        fact(ui, tr!(field_runs_at), &guard.runs_at, theme);
        let check = guard.check.as_deref().unwrap_or_default();
        fact(ui, tr!(field_check), check, theme);
        guard_facts(ui, guard, theme);
        let served = merged(&guard.serves_tenets, &guard.serves);
        let strained = merged(&guard.tensions_tenets, &guard.tensions);
        tenets(ui, index, (&served, &strained), theme).or(event)
    })
}

pub fn guard_view(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    id: &GuardId,
    theme: &Theme,
) -> Option<UiEvent> {
    let guard = snapshot.guard(id)?;
    guard_card(ui, snapshot, &Index::new(snapshot), (guard, true), theme)
}

pub fn guard_overview(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: ViewFilter<'_>,
    theme: &Theme,
) -> Option<UiEvent> {
    let index = Index::new(snapshot);
    let guards = snapshot.guards.iter();
    let held: Vec<_> = guards
        .filter(|item| filter.holds_entity(&index, &item.id.clone().into(), &item.span.file))
        .collect();
    if held.is_empty() {
        let mut budgets = snapshot.budgets.iter();
        if !budgets.any(|item| filter.holds(item.file.as_str(), &item.scope)) {
            let (title, hint) = (tr!(no_items), tr!(no_items_hint));
            empty_state(ui, IconKind::Guard, title, hint, theme);
        }
        return None;
    }
    let mut event = None;
    let mut groups = std::collections::BTreeMap::new();
    for item in held {
        groups.entry(&item.mode).or_insert_with(Vec::new).push(item);
    }
    for (mode, members) in groups {
        let count = Some(members.len());
        section_header(ui, IconKind::Guard, labels::guard_mode(mode), count, theme);
        let chosen = masonry(ui, (members.len(), CARD_WIDTH), |ui, place| {
            let guard = members[place];
            lazily(ui, guard.id.as_str(), |ui| {
                guard_card(ui, snapshot, &index, (guard, false), theme)
            })
        });
        event = chosen.or(event);
        ui.add_space(6.0);
    }
    event
}
