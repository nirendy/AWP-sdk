use super::facts;
use crate::session::Session;
use crate::state::{Action, Section};
use awp_core::{AnyEntityId, SkillKind, WorkspaceSnapshot};
use awp_ui::{
    IconKind, LineageScope, LoadoutScope, RailScope, Theme, UiEvent, empty_state, lineage_canvas,
    loadout_panel, tr, workflow_rail,
};
use egui::{ScrollArea, Ui};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    Lineage(LineageScope),
    Rail(RailScope),
    Loadout(LoadoutScope),
    Facts(Vec<AnyEntityId>),
    Missing,
}

pub fn view_of(
    snapshot: &WorkspaceSnapshot,
    selected: Option<&AnyEntityId>,
    section: Section,
) -> View {
    let Some(id) = selected else {
        return overview(snapshot, section);
    };
    if snapshot.symbol(id).is_none() {
        return View::Missing;
    }
    match id {
        AnyEntityId::Premise(_) | AnyEntityId::Outcome(_) => View::Lineage(LineageScope::Workspace),
        AnyEntityId::Principle(id) => View::Lineage(LineageScope::Principle(id.clone())),
        AnyEntityId::Bundle(id) => View::Lineage(LineageScope::Bundle(id.clone())),
        AnyEntityId::Workflow(id) => View::Rail(RailScope::Workflow(id.clone())),
        AnyEntityId::Loadout(id) => View::Loadout(LoadoutScope::Loadout(id.clone())),
        AnyEntityId::Profile(id) => View::Loadout(LoadoutScope::Profile(id.clone())),
        AnyEntityId::Skill(skill) => match snapshot.skill(skill) {
            Some(item) if item.kind == SkillKind::Workflow => {
                View::Rail(RailScope::Skill(skill.clone()))
            }
            Some(item)
                if item.outcomes.is_empty()
                    && item.use_bundles.is_empty()
                    && item.use_principles.is_empty() =>
            {
                View::Facts(vec![id.clone()])
            }
            _ => View::Lineage(LineageScope::Skill(skill.clone())),
        },
        AnyEntityId::Term(_)
        | AnyEntityId::Guard(_)
        | AnyEntityId::Overlay(_)
        | AnyEntityId::Module(_) => View::Facts(vec![id.clone()]),
    }
}

fn overview(snapshot: &WorkspaceSnapshot, section: Section) -> View {
    let listed: Vec<_> = match section {
        Section::Glossary | Section::Guards | Section::Overlays => snapshot
            .symbols
            .iter()
            .filter(|symbol| Section::holding(symbol.kind) == Some(section))
            .map(|symbol| symbol.id.clone())
            .collect(),
        _ => Vec::new(),
    };
    if listed.is_empty() {
        View::Lineage(LineageScope::Workspace)
    } else {
        View::Facts(listed)
    }
}

pub fn visual(
    ui: &mut Ui,
    session: &mut Session,
    section: Section,
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let view = view_of(&session.snapshot, session.selected(), section);
    let event = match view {
        View::Lineage(scope) => lineage_canvas(
            ui,
            &session.snapshot,
            &scope,
            session.falsified.as_ref(),
            &mut session.lineage,
            theme,
        ),
        View::Rail(scope) => scrolled(ui, session, |ui, session| {
            workflow_rail(ui, &session.snapshot, &scope, theme)
        }),
        View::Loadout(scope) => scrolled(ui, session, |ui, session| {
            let falsified = session.falsified.as_ref();
            loadout_panel(ui, &session.snapshot, &scope, falsified, theme)
        }),
        View::Facts(ids) => scrolled(ui, session, |ui, session| {
            let mut event = None;
            for id in &ids {
                event = facts::card_for(ui, &session.snapshot, id, theme).or(event);
            }
            event
        }),
        View::Missing => {
            empty_state(
                ui,
                IconKind::Search,
                tr!(missing_scope),
                tr!(missing_scope_hint),
                theme,
            );
            None
        }
    };
    actions.extend(event.map(Action::Ui));
}

fn scrolled(
    ui: &mut Ui,
    session: &Session,
    show: impl FnOnce(&mut Ui, &Session) -> Option<UiEvent>,
) -> Option<UiEvent> {
    ScrollArea::vertical()
        .id_salt(("visual", session.selected().map(AnyEntityId::as_str)))
        .auto_shrink(false)
        .show(ui, |ui| show(ui, session))
        .inner
}
