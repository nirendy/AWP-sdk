use super::facts;
use crate::scope::Filter;
use crate::session::{Panes, Session};
use crate::state::{Action, Section};
use awp_core::{
    AnyEntityId, DecisionId, FileId, GuardId, OverlayId, SkillId, SkillKind, TermId, WorkflowId,
    WorkspaceSnapshot,
};
use awp_ui::{
    IconKind, LineageScope, LoadoutScope, Theme, UiEvent, ViewFilter, budget_card, budget_overview,
    decision_overview, decision_view, document_preview, empty_state, glossary_view, guard_overview,
    guard_view, lazily, lineage_canvas, loadout_panel, masonry, overlay_overview, overlay_view,
    patch_series_view, skill_rail, term_view, tr, workflow_overview, workflow_view,
};
use egui::{ScrollArea, Ui};

const CARD_WIDTH: f32 = 520.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    Lineage(LineageScope),
    Phases(SkillId),
    Workflow(WorkflowId),
    Loadout(LoadoutScope),
    Term(TermId),
    Decision(DecisionId),
    Guard(GuardId),
    Overlay(OverlayId),
    Facts(Vec<AnyEntityId>),
    Overview(Section),
    Document(FileId),
    Missing,
}

pub fn view_of(
    snapshot: &WorkspaceSnapshot,
    selected: Option<&AnyEntityId>,
    scope: (Section, &Filter),
) -> View {
    let Some(id) = selected else {
        return overview(snapshot, scope);
    };
    if snapshot.symbol(id).is_none() {
        return View::Missing;
    }
    match id {
        AnyEntityId::Premise(_) | AnyEntityId::Outcome(_) => View::Lineage(LineageScope::Workspace),
        AnyEntityId::Vision(id) => View::Lineage(LineageScope::Vision(id.clone())),
        AnyEntityId::Principle(id) => View::Lineage(LineageScope::Principle(id.clone())),
        AnyEntityId::Bundle(id) => View::Lineage(LineageScope::Bundle(id.clone())),
        AnyEntityId::Workflow(id) => View::Workflow(id.clone()),
        AnyEntityId::Loadout(id) => View::Loadout(LoadoutScope::Loadout(id.clone())),
        AnyEntityId::Profile(id) => View::Loadout(LoadoutScope::Profile(id.clone())),
        AnyEntityId::Term(id) => View::Term(id.clone()),
        AnyEntityId::Decision(id) => View::Decision(id.clone()),
        AnyEntityId::Guard(id) => View::Guard(id.clone()),
        AnyEntityId::Overlay(id) => View::Overlay(id.clone()),
        AnyEntityId::Skill(skill) => match snapshot.skill(skill) {
            Some(item) if item.kind == SkillKind::Workflow => View::Phases(skill.clone()),
            Some(item)
                if item.outcomes.is_empty()
                    && item.use_bundles.is_empty()
                    && item.use_principles.is_empty() =>
            {
                View::Facts(vec![id.clone()])
            }
            _ => View::Lineage(LineageScope::Skill(skill.clone())),
        },
        AnyEntityId::Project(_) | AnyEntityId::Adviser(_) | AnyEntityId::Module(_) => {
            View::Facts(vec![id.clone()])
        }
    }
}

fn overview(snapshot: &WorkspaceSnapshot, (section, filter): (Section, &Filter)) -> View {
    match section {
        Section::Projects | Section::Advisers => {
            let listed = snapshot
                .symbols
                .iter()
                .filter(|symbol| Section::holding(symbol.kind) == Some(section))
                .filter(|symbol| filter.holds_symbol(symbol));
            View::Facts(listed.map(|symbol| symbol.id.clone()).collect())
        }
        Section::Glossary
        | Section::Guards
        | Section::Overlays
        | Section::Workflows
        | Section::Decisions => View::Overview(section),
        _ => View::Lineage(LineageScope::Workspace),
    }
}

pub fn visual(
    ui: &mut Ui,
    session: &mut Session,
    (section, filter): (Section, &Filter),
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let keep = |scope: &awp_core::Scope| filter.holds(scope);
    let kept = ViewFilter {
        keep: &keep,
        focus: &filter.picked,
    };
    let view = match session.document() {
        Some(document) => View::Document(document.id.clone()),
        None => view_of(&session.snapshot, session.selected(), (section, filter)),
    };
    let event = if let View::Lineage(lineage) = &view {
        let mut state = std::mem::take(&mut session.lineage);
        let falsified = session.falsified.as_ref();
        let scope = (lineage, kept);
        let event = lineage_canvas(ui, &session.snapshot, scope, falsified, &mut state, theme);
        session.lineage = state;
        event
    } else {
        let mut panes = std::mem::take(&mut session.panes);
        let salt = (
            "visual",
            section.title(),
            session.selected().map(AnyEntityId::as_str),
            session.document().map(|document| document.id.as_str()),
        );
        let shown = ScrollArea::vertical().id_salt(salt).auto_shrink(false);
        let event = shown.show(ui, |ui| page(ui, session, (&view, kept), &mut panes, theme));
        session.panes = panes;
        event.inner
    };
    actions.extend(event.map(Action::Ui));
}

fn page(
    ui: &mut Ui,
    session: &Session,
    (view, filter): (&View, ViewFilter<'_>),
    panes: &mut Panes,
    theme: &Theme,
) -> Option<UiEvent> {
    let snapshot = &session.snapshot;
    match view {
        View::Phases(id) => skill_rail(ui, snapshot, id, theme),
        View::Workflow(id) => workflow_view(ui, snapshot, id, &mut panes.workflow, theme),
        View::Loadout(scope) => {
            loadout_panel(ui, snapshot, scope, session.falsified.as_ref(), theme)
        }
        View::Term(id) => term_view(ui, snapshot, id, theme),
        View::Decision(id) => decision_view(ui, snapshot, id, theme),
        View::Guard(id) => guard_view(ui, snapshot, id, theme),
        View::Overlay(id) => overlay_view(ui, snapshot, id, &mut panes.overlays, theme),
        View::Facts(ids) => cards(ui, snapshot, ids, theme),
        View::Overview(Section::Glossary) => {
            glossary_view(ui, snapshot, filter, &mut panes.glossary, theme)
        }
        View::Overview(Section::Workflows) => {
            workflow_overview(ui, snapshot, filter, &mut panes.workflow, theme)
        }
        View::Overview(Section::Decisions) => {
            decision_overview(ui, snapshot, filter, &mut panes.decisions, theme)
        }
        View::Overview(Section::Overlays) => {
            overlay_overview(ui, snapshot, filter, &mut panes.overlays, theme)
        }
        View::Overview(_) => {
            let event = guard_overview(ui, snapshot, filter, theme);
            budget_overview(ui, snapshot, filter, theme).or(event)
        }
        View::Document(id) => document(ui, snapshot, id, panes, theme),
        View::Lineage(_) | View::Missing => {
            let (title, hint) = (tr!(missing_scope), tr!(missing_scope_hint));
            empty_state(ui, IconKind::Search, title, hint, theme);
            None
        }
    }
}

fn cards(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    ids: &[AnyEntityId],
    theme: &Theme,
) -> Option<UiEvent> {
    if ids.is_empty() {
        let (title, hint) = (tr!(no_items), tr!(no_items_hint));
        empty_state(ui, IconKind::Folder, title, hint, theme);
    }
    if ids.len() > 1 {
        return masonry(ui, (ids.len(), CARD_WIDTH), |ui, place| {
            let id = &ids[place];
            lazily(ui, id.as_str(), |ui| {
                facts::card_for(ui, snapshot, id, theme)
            })
        });
    }
    let mut event = None;
    for id in ids {
        event = facts::card_for(ui, snapshot, id, theme).or(event);
        if let AnyEntityId::Skill(skill) = id
            && let Some(skill) = snapshot.skill(skill)
        {
            preview(ui, snapshot, &skill.span.file, theme);
        }
    }
    event
}

fn document(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    id: &FileId,
    panes: &mut Panes,
    theme: &Theme,
) -> Option<UiEvent> {
    if snapshot.patch_series_for_file(id).is_some() {
        return patch_series_view(ui, snapshot, id, &mut panes.overlays, theme);
    }
    let event = snapshot
        .budget_for_file(id)
        .and_then(|registry| budget_card(ui, registry, snapshot, theme));
    preview(ui, snapshot, id, theme);
    event
}

fn preview(ui: &mut Ui, snapshot: &WorkspaceSnapshot, id: &FileId, theme: &Theme) {
    if let (Some(document), Some(file)) = (snapshot.document(id), snapshot.file(id)) {
        document_preview(ui, document, &file.content, snapshot, theme);
    }
}
