use super::finding_groups::SurfaceFilter;
use super::{facts, inspector::scrolled, tree::listed_count};
use crate::scope::Filter;
use crate::session::{Compared, Panes, Session};
use crate::state::{Action, Section};
use awp_core::{
    AnyEntityId, DecisionId, DocumentKind, FileId, GuardId, InstructionSurface, OverlayId, SkillId,
    SkillKind, TermId, WorkflowId, WorkspaceSnapshot,
};
use awp_ui::{
    IconKind, LineageScope, LoadoutScope, NavKey, PageOutput, Retiring, Surfaces, SurfacesPage,
    TREE_ROW, Theme, TreeItem, UiEvent, ViewFilter, adviser_overview, budget_overview,
    decision_overview, decision_view, document_page, empty_state, global_overview, glossary_view,
    guard_overview, guard_view, harness_card, harness_overview, labels, lineage_canvas,
    loadout_overview, loadout_panel, overlay_overview, overlay_view, patch_series_view,
    pill_button, policy_overview, project_overview, reason_modes, reasons_overview, skill_page,
    skill_rail, skills_overview, software_patches_view, surfaces_view, term_view, tr, tr_delivery,
    tree_row, what_if_panel, workflow_catalog, workflow_overview, workflow_view, workflows_in,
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
        AnyEntityId::SoftwarePatch(_)
        | AnyEntityId::Project(_)
        | AnyEntityId::Adviser(_)
        | AnyEntityId::Policy(_)
        | AnyEntityId::Module(_) => View::Facts(id.clone()),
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
    (keys, is_focused, today): (&[NavKey], bool, &str),
    theme: &Theme,
    actions: &mut Vec<Action>,
) -> PageOutput {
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
    if is_overview && matches!(listed_count(session, section, filter), (0, 1..)) {
        empty_state(
            ui,
            IconKind::Filter,
            &format!(tr_delivery!(hidden_all_fmt), view = tr_delivery!(view_as)),
            tr_delivery!(hidden_all_hint),
            theme,
        );
        ui.vertical_centered(|ui| {
            let icon = Some(IconKind::Vision);
            if pill_button(ui, icon, tr_delivery!(show_all), false, theme).clicked() {
                actions.push(Action::Filter(Filter::default()));
            }
        });
        return PageOutput::default();
    }
    if is_overview && section == Section::Surfaces {
        return surfaces(ui, session, filter, (keys, is_focused), theme);
    }
    let reasons = &mut session.panes.reasons;
    if is_overview && section == Section::Tenets {
        reason_modes(ui, reasons, theme);
        if !reasons.shows_map {
            let walk = (keys, is_focused, reasons);
            return reasons_overview(ui, (&session.snapshot, today), kept, walk, theme);
        }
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
            page(ui, (session, today), (&view, kept), &mut panes, theme)
        });
        session.panes = panes;
        event.inner
    };
    actions.extend(event.map(Action::Ui));
    PageOutput::default()
}

pub fn surface_at_cursor(session: &Session) -> Option<&InstructionSurface> {
    let state = &session.panes.surfaces;
    let id = state.pointed(session.surfaces())?;
    let mut surfaces = session.surfaces().surfaces.iter();
    surfaces.find(|item| item.id == id)
}

fn surfaces(
    ui: &mut Ui,
    session: &mut Session,
    filter: &Filter,
    (keys, is_focused): (&[NavKey], bool),
    theme: &Theme,
) -> PageOutput {
    let mut state = std::mem::take(&mut session.panes.surfaces);
    let known = session.compared.take();
    let shown = SurfaceFilter::new(&session.snapshot, filter);
    let report = session.surfaces();
    let surfaces = Surfaces::new(report, &|item| shown.holds(item));
    let compared = session.compare(known, state.chosen(report, &surfaces));
    let page = SurfacesPage {
        snapshot: &session.snapshot,
        report,
        surfaces: &surfaces,
        compared: compared.as_ref().map_or(&[], Compared::lines),
        problem: session.ruling_problem(),
        is_focused,
    };
    let output = surfaces_view(ui, &page, keys, &mut state, theme);
    session.compared = compared;
    session.panes.surfaces = state;
    output
}

fn page(
    ui: &mut Ui,
    (session, today): (&Session, &str),
    (view, filter): (&View, ViewFilter<'_>),
    panes: &mut Panes,
    theme: &Theme,
) -> Option<UiEvent> {
    let snapshot = &session.snapshot;
    let falsified = session.falsified.as_ref();
    let retiring = Retiring { today, falsified };
    match view {
        View::Phases(id) => skill_rail(ui, snapshot, id, theme),
        View::Workflow(id) => workflow_view(ui, snapshot, id, &mut panes.workflow, theme),
        View::Loadout(scope) => {
            loadout_panel(ui, snapshot, scope, session.falsified.as_ref(), theme)
        }
        View::Term(id) => term_view(ui, (snapshot, session.relations()), id, theme),
        View::Decision(id) => decision_view(ui, (snapshot, today), id, theme),
        View::Guard(id) => guard_view(ui, snapshot, id, theme),
        View::Overlay(id) => {
            let state = (&mut panes.overlays, &mut panes.upstream);
            overlay_view(ui, snapshot, id, state, theme)
        }
        View::Skill(id) => skill_page(ui, snapshot, id, theme),
        View::Facts(id) => facts::card_for(ui, (snapshot, retiring), id, theme),
        View::Overview(Section::WhatIf) => {
            what_if_panel(ui, snapshot, filter, session.falsified.as_ref(), theme)
        }
        View::Overview(Section::SoftwarePatches) => {
            software_patches_view(ui, snapshot, filter, retiring, theme)
        }
        View::Overview(section) => summary(ui, (session, today), (*section, filter), panes, theme),
        View::Harness(id) => harness_card(ui, snapshot, snapshot.harness(id)?, theme),
        View::Document(id) => document(ui, (snapshot, today), id, panes, theme),
        View::Lineage(_) | View::Missing => {
            let (title, hint) = (tr!(missing_scope), tr!(missing_scope_hint));
            empty_state(ui, IconKind::Search, title, hint, theme);
            None
        }
    }
}

fn summary(
    ui: &mut Ui,
    (session, today): (&Session, &str),
    (section, filter): (Section, ViewFilter<'_>),
    panes: &mut Panes,
    theme: &Theme,
) -> Option<UiEvent> {
    let (snapshot, relations) = (&session.snapshot, session.relations());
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
        Section::Glossary => glossary_view(
            ui,
            (snapshot, relations),
            filter,
            &mut panes.glossary,
            theme,
        ),
        Section::Workflows => workflow_overview(ui, snapshot, filter, &mut panes.workflow, theme),
        Section::Decisions => {
            decision_overview(ui, (snapshot, today), filter, &mut panes.decisions, theme)
        }
        Section::Overlays => {
            let state = (&mut panes.overlays, &mut panes.upstream);
            overlay_overview(ui, snapshot, filter, state, theme)
        }
        Section::Policies => policy_overview(ui, (snapshot, today), filter, theme),
        Section::Guards => {
            let event = guard_overview(ui, snapshot, filter, theme);
            budget_overview(ui, snapshot, filter, theme).or(event)
        }
        Section::Tenets
        | Section::WhatIf
        | Section::Surfaces
        | Section::SoftwarePatches
        | Section::Findings
        | Section::Changes
        | Section::Search
        | Section::Sources
        | Section::Settings => None,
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
    (snapshot, today): (&WorkspaceSnapshot, &str),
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
                return decision_view(ui, (snapshot, today), &item.id, theme);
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
