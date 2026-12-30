use crate::session::avoid_hits;
use awp_core::{
    AnyEntityId, Guard, GuardMode, Overlay, PrincipleId, Skill, Term, WorkspaceSnapshot,
};
use awp_ui::{
    IconKind, RailScope, Theme, UiEvent, adviser_card, badge, card, diagnostic_row, labels,
    pill_button, project_card, section_header, symbol_row, tr, workflow_rail,
};
use egui::{Color32, RichText, Ui};

const NAME_WIDTH: f32 = 116.0;

pub fn card_for(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    id: &AnyEntityId,
    theme: &Theme,
) -> Option<UiEvent> {
    match id {
        AnyEntityId::Project(id) => {
            return project_card(ui, snapshot.project(id)?, snapshot, theme);
        }
        AnyEntityId::Adviser(id) => {
            return adviser_card(ui, snapshot.adviser(id)?, snapshot, theme);
        }
        _ => {}
    }
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        match id {
            AnyEntityId::Term(id) => term(ui, snapshot, snapshot.term(id)?, theme),
            AnyEntityId::Guard(id) => guard(ui, snapshot, snapshot.guard(id)?, theme),
            AnyEntityId::Overlay(id) => overlay(ui, snapshot, snapshot.overlay(id)?, theme),
            AnyEntityId::Skill(id) => skill(ui, snapshot, snapshot.skill(id)?, theme),
            AnyEntityId::Module(_) => module(ui, snapshot, id, theme),
            _ => None,
        }
    })
}

fn heading(ui: &mut Ui, icon: IconKind, title: &str, tag: Option<(&str, Color32)>, theme: &Theme) {
    ui.horizontal(|ui| {
        section_header(ui, icon, title, None, theme);
        if let Some((text, color)) = tag {
            badge(ui, text, color, theme);
        }
    });
}

fn prose(ui: &mut Ui, text: &str, theme: &Theme) {
    if text.is_empty() {
        return;
    }
    ui.label(RichText::new(text).size(13.0).color(theme.text));
}

fn fact(ui: &mut Ui, name: &str, value: &str, theme: &Theme) {
    if value.is_empty() {
        return;
    }
    ui.horizontal_top(|ui| {
        let left = ui.cursor().left();
        ui.label(RichText::new(name).color(theme.text_faint));
        ui.add_space((left + NAME_WIDTH - ui.cursor().left()).max(0.0));
        ui.vertical(|ui| ui.label(RichText::new(value).color(theme.text)));
    });
}

fn term(ui: &mut Ui, snapshot: &WorkspaceSnapshot, term: &Term, theme: &Theme) -> Option<UiEvent> {
    let hits: Vec<_> = avoid_hits(snapshot, term).collect();
    let count = format!(tr!(hits_fmt), count = hits.len());
    let color = if hits.is_empty() {
        theme.ok
    } else {
        theme.warn
    };
    heading(
        ui,
        IconKind::Term,
        &term.label,
        Some((&count, color)),
        theme,
    );
    prose(ui, &term.definition, theme);
    fact(ui, tr!(field_avoid), &term.avoid.join(", "), theme);
    let mut event = None;
    for hit in hits {
        event = diagnostic_row(ui, hit, hit.span.file.as_str(), theme).or(event);
    }
    event
}

fn guard(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    guard: &Guard,
    theme: &Theme,
) -> Option<UiEvent> {
    let color = match guard.mode {
        GuardMode::Block => theme.danger,
        GuardMode::Warn => theme.warn,
        GuardMode::Audit => theme.accent,
    };
    let mode = Some((labels::guard_mode(guard.mode), color));
    heading(ui, IconKind::Guard, &guard.symbol, mode, theme);
    prose(ui, &guard.prevents, theme);
    fact(ui, tr!(field_runs_at), &guard.runs_at, theme);
    fact(
        ui,
        tr!(field_check),
        guard.check.as_deref().unwrap_or_default(),
        theme,
    );
    let served = principles(ui, snapshot, tr!(field_serves), &guard.serves, theme);
    let tensioned = principles(ui, snapshot, tr!(field_tensions), &guard.tensions, theme);
    served.or(tensioned)
}

fn principles(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    name: &str,
    ids: &[PrincipleId],
    theme: &Theme,
) -> Option<UiEvent> {
    let ids = ids.iter().cloned().map(AnyEntityId::from);
    links(ui, snapshot, name, ids.collect(), theme)
}

fn links(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    name: &str,
    ids: Vec<AnyEntityId>,
    theme: &Theme,
) -> Option<UiEvent> {
    if ids.is_empty() {
        return None;
    }
    let mut event = None;
    ui.spacing_mut().interact_size.y = 26.0;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(name).size(11.5).color(theme.text_faint));
        for id in ids {
            let label = snapshot
                .symbol(&id)
                .map_or(id.as_str(), |symbol| symbol.symbol.as_str());
            let icon = IconKind::for_symbol(id.kind());
            if pill_button(ui, Some(icon), label, false, theme).clicked() {
                event = Some(UiEvent::Select(id));
            }
        }
    });
    event
}

fn overlay(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    overlay: &Overlay,
    theme: &Theme,
) -> Option<UiEvent> {
    let mode = Some((labels::overlay_mode(overlay.mode), theme.accent));
    heading(ui, IconKind::Overlay, &overlay.symbol, mode, theme);
    fact(ui, tr!(field_upstream), &overlay.upstream, theme);
    fact(ui, tr!(field_pin), &overlay.pin, theme);
    fact(ui, tr!(field_path), &overlay.path, theme);
    for (index, dropped) in overlay.drops.iter().enumerate() {
        let name = if index == 0 { tr!(field_drops) } else { "" };
        let value = format!("{} · {}", dropped.item, dropped.reason);
        fact(ui, name, &value, theme);
    }
    let target = vec![overlay.target.clone().into()];
    links(ui, snapshot, tr!(field_target), target, theme)
}

fn skill(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    skill: &Skill,
    theme: &Theme,
) -> Option<UiEvent> {
    let kind = Some((labels::skill_kind(skill.kind), theme.accent));
    heading(ui, IconKind::Skill, &skill.title, kind, theme);
    prose(ui, skill.description.as_deref().unwrap_or_default(), theme);
    fact(ui, tr!(field_trigger), &skill.trigger, theme);
    fact(
        ui,
        tr!(field_goal),
        skill.goal.as_deref().unwrap_or_default(),
        theme,
    );
    if skill.routes.is_empty() {
        return None;
    }
    ui.add_space(4.0);
    workflow_rail(ui, snapshot, &RailScope::Skill(skill.id.clone()), theme)
}

fn module(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    id: &AnyEntityId,
    theme: &Theme,
) -> Option<UiEvent> {
    heading(ui, IconKind::Module, id.as_str(), None, theme);
    let mut event = None;
    for symbol in &snapshot.symbols {
        let owned = symbol.module.as_str() == id.as_str() && symbol.id != *id;
        let kind = labels::symbol_kind(symbol.kind);
        if owned && symbol_row(ui, symbol, false, Some(kind), theme).clicked() {
            event = Some(UiEvent::Select(symbol.id.clone()));
        }
    }
    event
}
