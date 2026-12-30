use super::{facts, inspector::scrolled, tree::listed_count};
use crate::scope::Filter;
use crate::session::{Panes, Session};
use crate::state::{Action, Section};
use awp_core::{
    AnyEntityId, DecisionId, DocumentKind, FileId, GuardId, OverlayId, SkillId, SkillKind, TermId,
    WorkflowId, WorkspaceSnapshot,
};
use awp_ui::{
    IconKind, LineageScope, LoadoutScope, NavKey, TREE_ROW, Theme, TreeItem, UiEvent, ViewFilter,
    adviser_overview, budget_overview, decision_overview, decision_view, document_page,
    empty_state, global_overview, glossary_view, guard_overview, guard_view, harness_card,
    harness_overview, labels, lineage_canvas, loadout_overview, loadout_panel, overlay_overview,
    overlay_view, patch_series_view, pill_button, project_overview, skill_page, skill_rail,
    skills_overview, term_view, tr, tr_delivery, tree_row, what_if_panel, workflow_catalog,
    workflow_overview, workflow_view, workflows_in,
};
use egui::{Rect, ScrollArea, Ui, Vec2};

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
    Harness(String),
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
    keys: &[NavKey],
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let keep = |scope: &awp_core::Scope| filter.holds_scope(scope);
    let kept = ViewFilter {
        keep: &keep,
        focus: filter.focus(),
        reach: filter.reach(),
    };
    let view = if let Some(document) = session.document() {
        View::Document(document.id.clone())
    } else if let Some(harness) = session.opened_harness() {
        View::Harness(harness.id.clone())
    } else {
        view_of(&session.snapshot, session.selected(), (section, filter))
    };
    let is_overview = session.is_empty_handed();
    if is_overview && matches!(listed_count(&session.snapshot, section, filter), (0, 1..)) {
        let (title, hint) = (tr_delivery!(hidden_all), tr_delivery!(hidden_all_hint));
        empty_state(ui, IconKind::Filter, title, hint, theme);
        ui.vertical_centered(|ui| {
            let icon = Some(IconKind::Vision);
            if pill_button(ui, icon, tr_delivery!(show_all), false, theme).clicked() {
                actions.push(Action::Filter(Filter::default()));
            }
        });
        return;
    }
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
        let event = shown.show(ui, |ui| {
            ui.scroll_with_delta(scrolled(keys));
            page(ui, session, (&view, kept), &mut panes, theme)
        });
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
        View::Overview(Section::WhatIf) => {
            what_if_panel(ui, snapshot, filter, session.falsified.as_ref(), theme)
        }
        View::Overview(section) => summary(ui, snapshot, (*section, filter), panes, theme),
        View::Harness(id) => harness_card(ui, snapshot, snapshot.harness(id)?, theme),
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
        Section::Loadouts | Section::Profiles => {
            loadout_overview(ui, snapshot, filter, &mut panes.loadouts, theme)
        }
        Section::Harnesses => harness_overview(ui, snapshot, filter, theme),
        Section::Documents => documents(ui, snapshot, filter, theme),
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
        Section::Guards => {
            let event = guard_overview(ui, snapshot, filter, theme);
            budget_overview(ui, snapshot, filter, theme).or(event)
        }
        Section::Tenets | Section::WhatIf | Section::Findings | Section::Changes => None,
    }
}

fn documents(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: ViewFilter<'_>,
    theme: &Theme,
) -> Option<UiEvent> {
    let documents = snapshot.documents.iter();
    let documents = documents.filter(|item| Section::Documents.lists(item));
    let mut documents: Vec<_> = documents
        .filter(|item| filter.holds(item.id.as_str(), &item.scope))
        .collect();
    documents.sort_by_key(|item| (labels::document_kind(item.kind), &item.id));
    if documents.is_empty() {
        let (title, hint) = (tr_delivery!(no_documents), tr_delivery!(no_documents_hint));
        empty_state(ui, IconKind::Document, title, hint, theme);
        return None;
    }
    let mut event = None;
    for document in documents {
        let size = Vec2::new(ui.available_width(), TREE_ROW);
        let rect = Rect::from_min_size(ui.cursor().min, size);
        if !ui.is_rect_visible(rect) {
            ui.allocate_space(size);
            continue;
        }
        let kind = labels::document_kind(document.kind);
        let item = TreeItem {
            icon: IconKind::Document,
            label: &document.title,
            trailing: Some(kind),
            depth: 0,
            is_open: None,
            is_active: false,
            is_focused: false,
            is_strong: true,
        };
        let id = ui.make_persistent_id(("document", document.id.as_str()));
        let row = tree_row(ui, id, item, theme).response;
        if row.on_hover_text(&document.relative_path).clicked() {
            event = Some(UiEvent::OpenDocument(document.id.clone()));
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
