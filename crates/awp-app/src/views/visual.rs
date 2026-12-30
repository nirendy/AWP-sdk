use super::facts;
use crate::scope::ScopeFilter;
use crate::session::Session;
use crate::state::{Action, Section};
use awp_core::{AnyEntityId, FileId, SkillKind, WorkspaceSnapshot};
use awp_ui::{
    IconKind, LineageScope, LoadoutScope, RailScope, Theme, UiEvent, document_preview, empty_state,
    lineage_canvas, loadout_panel, tr, workflow_rail,
};
use egui::{ScrollArea, Ui};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    Lineage(LineageScope),
    Rail(RailScope),
    Loadout(LoadoutScope),
    Facts(Vec<AnyEntityId>),
    Document(FileId),
    Missing,
}

pub fn view_of(
    snapshot: &WorkspaceSnapshot,
    selected: Option<&AnyEntityId>,
    scope: (Section, ScopeFilter),
) -> View {
    let Some(id) = selected else {
        return overview(snapshot, scope);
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
        | AnyEntityId::Project(_)
        | AnyEntityId::Adviser(_)
        | AnyEntityId::Module(_) => View::Facts(vec![id.clone()]),
    }
}

fn overview(snapshot: &WorkspaceSnapshot, (section, filter): (Section, ScopeFilter)) -> View {
    let listed: Vec<_> = match section {
        Section::Projects
        | Section::Advisers
        | Section::Glossary
        | Section::Guards
        | Section::Overlays => snapshot
            .symbols
            .iter()
            .filter(|symbol| Section::holding(symbol.kind) == Some(section))
            .filter(|symbol| filter.holds_symbol(symbol))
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
    scope: (Section, ScopeFilter),
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let view = match session.document() {
        Some(document) => View::Document(document.id.clone()),
        None => view_of(&session.snapshot, session.selected(), scope),
    };
    let event = match view {
        View::Lineage(lineage) => {
            let filter = match lineage {
                LineageScope::Workspace if session.selected().is_none() => scope.1,
                _ => ScopeFilter::All,
            };
            let mut state = std::mem::take(&mut session.lineage);
            let falsified = session.falsified.clone();
            let shown = session.lineage_in(filter);
            let event = lineage_canvas(ui, shown, &lineage, falsified.as_ref(), &mut state, theme);
            session.lineage = state;
            event
        }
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
                if let AnyEntityId::Skill(skill) = id
                    && let Some(skill) = session.snapshot.skill(skill)
                {
                    document(ui, &session.snapshot, &skill.span.file, theme);
                }
            }
            event
        }),
        View::Document(id) => scrolled(ui, session, |ui, session| {
            document(ui, &session.snapshot, &id, theme);
            None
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

fn document(ui: &mut Ui, snapshot: &WorkspaceSnapshot, id: &FileId, theme: &Theme) {
    if let (Some(document), Some(file)) = (snapshot.document(id), snapshot.file(id)) {
        document_preview(ui, document, &file.content, theme);
    }
}

fn scrolled(
    ui: &mut Ui,
    session: &Session,
    show: impl FnOnce(&mut Ui, &Session) -> Option<UiEvent>,
) -> Option<UiEvent> {
    ScrollArea::vertical()
        .id_salt((
            "visual",
            session.selected().map(AnyEntityId::as_str),
            session.document().map(|document| document.id.as_str()),
        ))
        .auto_shrink(false)
        .show(ui, |ui| show(ui, session))
        .inner
}
