use super::facts;
use crate::scope::Filter;
use crate::session::{Panes, Session};
use crate::state::{Action, Section};
use awp_core::{
    AnyEntityId, DecisionId, DocumentKind, FileId, GuardId, OverlayId, SkillId, SkillKind, TermId,
    WorkflowId, WorkspaceSnapshot,
};
use awp_ui::{
    IconKind, LineageScope, LoadoutScope, Theme, UiEvent, ViewFilter, adviser_overview,
    budget_overview, decision_overview, decision_view, document_page, empty_state, global_overview,
    glossary_view, guard_overview, guard_view, lineage_canvas, loadout_overview, loadout_panel,
    overlay_overview, overlay_view, patch_series_view, project_overview, skill_page, skill_rail,
    skills_overview, term_view, tr, workflow_catalog, workflow_overview, workflow_view,
    workflows_in,
};
use egui::{ScrollArea, Ui};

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
    Skill(SkillId),
    Facts(AnyEntityId),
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
        return overview(scope);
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
                View::Skill(skill.clone())
            }
            _ => View::Lineage(LineageScope::Skill(skill.clone())),
        },
        AnyEntityId::Project(_) | AnyEntityId::Adviser(_) | AnyEntityId::Module(_) => {
            View::Facts(id.clone())
        }
    }
}

fn overview((section, _): (Section, &Filter)) -> View {
    match section {
        Section::Tenets => View::Lineage(LineageScope::Workspace),
        _ => View::Overview(section),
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
        View::Overlay(id) => {
            let state = (&mut panes.overlays, &mut panes.upstream);
            overlay_view(ui, snapshot, id, state, theme)
        }
        View::Skill(id) => skill_page(ui, snapshot, id, theme),
        View::Facts(id) => facts::card_for(ui, snapshot, id, theme),
        View::Overview(section) => summary(ui, snapshot, (*section, filter), panes, theme),
        View::Document(id) => document(ui, snapshot, id, panes, theme),
        View::Lineage(_) | View::Missing => {
            let (title, hint) = (tr!(missing_scope), tr!(missing_scope_hint));
            empty_state(ui, IconKind::Search, title, hint, theme);
            None
        }
    }
}

fn summary(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    (section, filter): (Section, ViewFilter<'_>),
    panes: &mut Panes,
    theme: &Theme,
) -> Option<UiEvent> {
    match section {
        Section::Global => global_overview(ui, snapshot, filter, &mut panes.global, theme),
        Section::Loadouts => loadout_overview(ui, snapshot, filter, &mut panes.loadouts, theme),
        Section::Skills => skills_overview(ui, snapshot, filter, &mut panes.skills, theme),
        Section::Advisers => adviser_overview(ui, snapshot, filter, &mut panes.advisers, theme),
        Section::Projects => project_overview(ui, snapshot, filter, &mut panes.projects, theme),
        Section::Glossary => glossary_view(ui, snapshot, filter, &mut panes.glossary, theme),
        Section::Workflows => workflow_overview(ui, snapshot, filter, &mut panes.workflow, theme),
        Section::Decisions => decision_overview(ui, snapshot, filter, &mut panes.decisions, theme),
        Section::Overlays => {
            let state = (&mut panes.overlays, &mut panes.upstream);
            overlay_overview(ui, snapshot, filter, state, theme)
        }
        Section::Guards | Section::Tenets => {
            let event = guard_overview(ui, snapshot, filter, theme);
            budget_overview(ui, snapshot, filter, theme).or(event)
        }
    }
}

fn document(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    id: &FileId,
    panes: &mut Panes,
    theme: &Theme,
) -> Option<UiEvent> {
    let kind = snapshot.document(id)?.kind;
    match kind {
        DocumentKind::PatchSeries | DocumentKind::PatchDiff | DocumentKind::PatchReadme => {
            let state = (&mut panes.overlays, &mut panes.upstream);
            return patch_series_view(ui, snapshot, id, state, theme);
        }
        DocumentKind::Decision => {
            let mut decisions = snapshot.decisions.iter();
            if let Some(item) = decisions.find(|item| item.span.file == *id) {
                return decision_view(ui, snapshot, &item.id, theme);
            }
        }
        DocumentKind::SkillMarkdown => {
            let mut skills = snapshot.skills.iter();
            if let Some(item) = skills.find(|item| item.span.file == *id) {
                return skill_page(ui, snapshot, &item.id, theme);
            }
        }
        _ => {}
    }
    match workflows_in(snapshot, id)[..] {
        [] => document_page(ui, snapshot, id, theme),
        [flow] => workflow_view(ui, snapshot, &flow.id, &mut panes.workflow, theme),
        _ => workflow_catalog(ui, snapshot, id, theme),
    }
}
