use super::canvas::decision;
use super::*;
use crate::chart::layers;
use crate::patch_view::{Mark, mark_of};
use crate::reasons_view::ranked;

pub const TODAY: &str = "2030-06-15";

fn term(label: &str, related: &[&str], status: Option<&str>) -> Term {
    Term {
        related: related.iter().map(|name| (*name).to_owned()).collect(),
        imports: Vec::new(),
        status: status.map(str::to_owned),
        id: TermId::canonical(&module(), label),
        symbol: label.into(),
        module: module(),
        label: label.into(),
        definition: ["about", label].join("-"),
        avoid: vec!["patch".into()],
        span: span(0, 1),
    }
}

fn glossary() -> WorkspaceSnapshot {
    let bed = term("Bed", &["Row"], None);
    let hit = Diagnostic {
        code: DiagnosticCode::GlossaryAvoidTerm {
            term_id: bed.id.clone(),
            avoided: "patch".into(),
            preferred: "Bed".into(),
        },
        severity: DiagnosticSeverity::Warning,
        span: span(4, 9),
        quick_fix: None,
    };
    WorkspaceSnapshot {
        diagnostics: vec![hit],
        terms: vec![
            bed,
            term("Row", &[], Some("proposed")),
            term("Alone", &[], None),
        ],
        ..Default::default()
    }
}

#[test]
fn glossary_filters_combine_and_the_map_links_related_labels() {
    let snapshot = glossary();
    let relations = RelationIndex::default();
    let mut state = GlossaryState::default();
    let shown = |state: &mut GlossaryState| {
        let texts = Stage::new().texts(|ui, theme| {
            glossary_view(
                ui,
                (&snapshot, &relations),
                ViewFilter::everything(),
                state,
                theme,
            )
        });
        ["Bed", "Row", "Alone"].map(|name| texts.iter().filter(|text| *text == name).count())
    };
    assert_eq!(shown(&mut state), [2, 3, 1]);
    state.filter = GlossaryFilter::WithHits;
    assert_eq!(shown(&mut state), [1, 1, 0]);
    state.filter = GlossaryFilter::Proposed;
    assert_eq!(shown(&mut state), [0, 1, 0]);
    state.filter = GlossaryFilter::All;
    state.search = "about-al".into();
    assert_eq!(shown(&mut state), [0, 0, 1]);

    let row = TermId::canonical(&module(), "Row");
    let bed = TermId::canonical(&module(), "Bed");
    let event = Stage::new().press(("Bed", 2), |ui, theme| {
        term_view(ui, (&snapshot, &relations), &row, theme)
    });
    assert_eq!(event, Some(UiEvent::Select(bed.into())));
}

pub fn step(name: &str, order: usize) -> WorkflowStep {
    WorkflowStep {
        note: None,
        tenets: Vec::new(),
        entry: order == 1,
        loadout: None,
        triggers: Vec::new(),
        overlay: None,
        skill_ref: None,
        order,
        symbol: name.to_lowercase(),
        title: name.into(),
        skill: None,
        manual_gate: false,
        next: Vec::new(),
        span: span(order, order + 1),
    }
}

pub fn workflow(file: &str, steps: Vec<WorkflowStep>, edges: Vec<WorkflowEdge>) -> Workflow {
    let place = Span {
        file: FileId::new(file),
        ..span(0, 1)
    };
    Workflow {
        group: None,
        kind: None,
        backing_doc: None,
        triggers: Vec::new(),
        loadout: None,
        edges,
        id: WorkflowId::canonical(&module(), "Flow"),
        symbol: "Flow".into(),
        module: module(),
        title: "Flow".into(),
        goal: None,
        steps,
        principles: Vec::new(),
        premises: Vec::new(),
        span: place,
    }
}

#[test]
fn a_stage_graph_names_its_edges_and_a_loop_does_not_move_its_target() {
    let edge = |from: &str, to: &str, kind: &str, label: Option<&str>| WorkflowEdge {
        from: from.into(),
        to: to.into(),
        kind: kind.into(),
        label: label.map(str::to_owned),
    };
    let steps = vec![step("Sort", 1), step("Weigh", 2), step("Ship", 3)];
    let edges = vec![
        edge("sort", "weigh", "optional", None),
        edge("sort", "ship", "branch", Some("light")),
        edge("weigh", "ship", "next", None),
        edge("ship", "sort", "loop-back", Some("retry")),
    ];
    let flow = workflow("flow.ts", steps, edges);
    let id = flow.id.clone();
    let snapshot = WorkspaceSnapshot {
        workflows: vec![flow],
        ..Default::default()
    };
    let mut state = WorkflowState::default();
    let texts =
        Stage::new().texts(|ui, theme| workflow_view(ui, &snapshot, &id, &mut state, theme));
    let retry = ["loop-back", "retry"].join(" · ");
    for wanted in ["optional", &["branch", "light"].join(" · "), &retry] {
        assert!(texts.iter().any(|text| text == wanted), "{wanted}{texts:?}");
    }
    assert_eq!(layers(3, &[(0, 1), (0, 2), (1, 2), (2, 0)]), [0, 1, 2]);

    Stage::new().press(("Weigh", 1), |ui, theme| {
        workflow_view(ui, &snapshot, &id, &mut state, theme)
    });
    assert_eq!(state.stage.as_deref(), Some("weigh"));
}

#[test]
fn a_markdown_step_links_its_guides_and_the_page_renders_whole() {
    let text = [
        "##·Read",
        "Open·[tone](../tone.md).",
        "##·Send",
        "Then·`mail`·it.",
    ];
    let text = text.join("\n").replace('·', " ");
    let file = FileId::new("guides/flow.md");
    let at = |start: usize, end: usize| Span {
        file: file.clone(),
        ..span(start, end)
    };
    let send = text.find("## Send").unwrap();
    let mut steps = vec![step("Read", 1), step("Send", 2)];
    steps[0].span = at(0, 7);
    steps[1].span = at(send, send + 7);
    let flow = workflow("guides/flow.md", steps, Vec::new());
    let id = flow.id.clone();
    let tone = FileId::new("tone.md");
    let snapshot = WorkspaceSnapshot {
        files: vec![SourceFile::local(file, "flow.md", text.as_str(), 1)],
        documents: vec![RuleDocument {
            id: tone.clone(),
            title: "Tone".into(),
            scope: Scope::Global,
            kind: DocumentKind::StandingRule,
            relative_path: "tone.md".into(),
            token_count: 1,
        }],
        workflows: vec![flow],
        ..Default::default()
    };
    let mut state = WorkflowState::default();
    let event = Stage::new().press(("Tone", 1), |ui, theme| {
        workflow_view(ui, &snapshot, &id, &mut state, theme)
    });
    assert_eq!(event, Some(UiEvent::OpenDocument(tone)));
    Stage::new().press((tr_views!(rendered), 1), |ui, theme| {
        workflow_view(ui, &snapshot, &id, &mut state, theme)
    });
    assert!(state.is_rendered);
}

#[test]
fn a_decision_opens_its_spec_and_tenets_and_the_overview_filters_by_status() {
    let low = entity(PremiseId::canonical(&module(), "Low"));
    let high = entity(PremiseId::canonical(&module(), "High"));
    let spec = FileId::new("plan.spec.md");
    let mut plan = decision("Plan", vec![low.clone()], vec![high.clone()]);
    plan.spec_file = Some(spec.clone());
    plan.body_lines = 40;
    let mut later = decision("Later", vec![low.clone()], Vec::new());
    later.status = DecisionStatus::Proposed;
    let id = plan.id.clone();
    let mut snapshot = snapshot();
    let known = |id: &AnyEntityId| SymbolInfo {
        id: id.clone(),
        symbol: id.as_str().rsplit(':').next().unwrap().into(),
        module: module(),
        kind: id.kind(),
        scope: Scope::Global,
        display_name: None,
        summary: String::new(),
        span: Some(span(0, 1)),
    };
    snapshot.symbols = [&low, &high].map(known).into();
    snapshot.decisions = vec![plan, later];
    let press = |text: &str| {
        Stage::new().press((text, 1), |ui, theme| {
            decision_view(ui, (&snapshot, TODAY), &id, theme)
        })
    };
    assert_eq!(press("low"), Some(UiEvent::Select(low)));
    assert_eq!(press("high"), Some(UiEvent::Select(high)));
    let opened = press(tr_views!(open_spec));
    assert_eq!(opened, Some(UiEvent::OpenDocument(spec)));

    let mut state = DecisionState {
        filter: DecisionFilter::Proposed,
        is_map_hidden: true,
        ..Default::default()
    };
    let texts = Stage::new().texts(|ui, theme| {
        decision_overview(
            ui,
            (&snapshot, TODAY),
            ViewFilter::everything(),
            &mut state,
            theme,
        )
    });
    let has = |name: &str| texts.iter().any(|text| text == name);
    assert!(has("Later") && !has("Plan"));
}

#[test]
fn diff_marks_tell_headers_from_changes() {
    let marks = ["--- a", "+++ b", "@@ -1 +1 @@", "-old", "+new", " same", ""].map(mark_of);
    let (header, context) = (Mark::Header, Mark::Context);
    let changes = [Mark::Hunk, Mark::Removed, Mark::Added];
    assert_eq!(marks[..2], [header, header]);
    assert_eq!(marks[2..5], changes);
    assert_eq!(marks[5..], [context, context]);
}

pub fn patched() -> WorkspaceSnapshot {
    let index = FileId::new("patches/index.json");
    let diff = FileId::new("patches/fix/change.patch");
    let loadout = LoadoutId::canonical(&module(), "tools");
    let add_on = |id: &str, kind, requires: &[&str]| CatalogAddOn {
        id: id.into(),
        kind,
        name: id.into(),
        install_name: id.into(),
        description: String::new(),
        reason: String::new(),
        ownership: String::new(),
        status: "active".into(),
        triage: None,
        compatibility: Vec::new(),
        source: AddOnSource::Repository {
            url: "https://example.org/tasks".into(),
            path: "sort".into(),
            revision: None,
            patches_index: None,
        },
        requires: requires.iter().map(|id| (*id).to_owned()).collect(),
        loadouts: vec![loadout.clone()],
        patch_series: Some(index.clone()),
        span: span(0, 1),
    };
    let patch = |id: &str, requires: &str| PatchEntry {
        id: id.into(),
        add_on_id: Some(["patch:", id].concat()),
        readme_file: None,
        patch_files: vec![diff.clone()],
        behavior_checks: vec!["sorted".into()],
        requires: vec![requires.into()],
    };
    let content = "@@ -1 +1 @@\n-old\n+new\n";
    WorkspaceSnapshot {
        files: vec![SourceFile::local(diff.clone(), "change.patch", content, 1)],
        catalog_add_ons: vec![
            add_on(&["skill", "sort"].join(":"), AddOnKind::Skill, &[]),
            add_on(&["hook", "tidy"].join(":"), AddOnKind::Hook, &[]),
        ],
        overlays: vec![Overlay {
            id: OverlayId::canonical(&module(), "sort"),
            symbol: "sort".into(),
            module: module(),
            upstream: "https://example.org/tasks".into(),
            pin: "0123456789abcdef".into(),
            path: "sort".into(),
            mode: OverlayMode::Patched,
            drops: Vec::new(),
            target: SkillId::canonical(&module(), "sort"),
            span: span(0, 1),
        }],
        patch_series: vec![PatchSeriesRecord {
            upstream_url: None,
            upstream_pin: None,
            id: "tool".into(),
            product_id: "tool".into(),
            artifact: "skill".into(),
            index_file: index.clone(),
            loadout: Some(loadout),
            checks_file: None,
            patches: vec![
                patch("fix", &["skill", "sort"].join(":")),
                patch("polish", &["patch", "fix"].join(":")),
            ],
        }],
        ..Default::default()
    }
}

#[test]
fn an_external_skill_leads_to_its_patches_and_their_diffs() {
    let snapshot = patched();
    let mut state = OverlayState::default();
    let mut stage = Stage::new();
    let show = |ui: &mut Ui, state: &mut OverlayState, theme: &Theme| {
        let state = (state, &mut UpstreamBases::default());
        overlay_overview(ui, &snapshot, ViewFilter::everything(), state, theme)
    };
    let label = format!(tr_views!(patches_fmt), count = 2);
    stage.press((&label, 1), |ui, theme| show(ui, &mut state, theme));
    assert_eq!(state.tab, OverlayTab::Patches);
    assert_eq!(state.patch.as_deref(), Some("fix"));
    let texts = stage.texts(|ui, theme| show(ui, &mut state, theme));
    assert!(texts.iter().any(|text| text == "+new"));
    let second = ["2", "polish"].join(" · ");
    stage.press((&second, 1), |ui, theme| show(ui, &mut state, theme));
    assert_eq!(state.patch.as_deref(), Some("polish"));
    stage.press(("fix", 1), |ui, theme| show(ui, &mut state, theme));
    assert_eq!(state.patch.as_deref(), Some("fix"));
    let event = stage.press((tr_views!(import_skill), 1), |ui, theme| {
        show(ui, &mut state, theme)
    });
    assert_eq!(event, Some(UiEvent::BeginImport));
}

#[test]
fn an_import_waits_for_every_needed_field() {
    let mut state = ImportState {
        open: true,
        ..Default::default()
    };
    let press = |state: &mut ImportState| {
        Stage::new().press((tr_views!(import_preview), 1), |ui, theme| {
            import_modal(ui.ctx(), state, &[], theme)
        })
    };
    assert_eq!(press(&mut state), None);
    let draft = &mut state.draft;
    for text in [
        &mut draft.name,
        &mut draft.repo_url,
        &mut draft.revision,
        &mut draft.path,
        &mut draft.description,
        &mut draft.reason,
    ] {
        *text = "x".into();
    }
    assert_eq!(press(&mut state), Some(ImportAction::Stage));
}

#[test]
fn a_step_excerpt_shows_link_names_without_markdown_marks() {
    let text = "\n[y]·Read·[one](a.md),·`two`·and·[**three**](b.md)·[x]\nnow\n\nLater";
    let text = text.replace('·', " ");
    let expected = "[y]·Read·one,·two·and·three·[x]·now".replace('·', " ");
    assert_eq!(crate::workflow_text::excerpt(&text), expected);
}

#[test]
fn a_workflow_step_opens_the_external_overlay_without_an_installed_skill() {
    let mut snapshot = patched();
    let overlay = snapshot.overlays[0].id.clone();
    let mut external = step("Arrange", 1);
    external.overlay = Some(overlay.clone());
    external.skill_ref = Some(["skill", "sort"].join(":"));
    let flow = workflow("flow.ts", vec![external], Vec::new());
    let id = flow.id.clone();
    snapshot.workflows.push(flow);
    snapshot.symbols.push(SymbolInfo {
        id: overlay.clone().into(),
        symbol: "sort".into(),
        module: module(),
        kind: SymbolKind::Overlay,
        scope: Scope::Global,
        display_name: None,
        summary: String::new(),
        span: Some(span(0, 1)),
    });
    let mut state = WorkflowState::default();
    let event = Stage::new().press(("sort", 1), |ui, theme| {
        workflow_view(ui, &snapshot, &id, &mut state, theme)
    });
    assert_eq!(event, Some(UiEvent::Select(overlay.into())));
}

#[test]
fn project_loadouts_limit_overlay_tabs_and_contract_interactions() {
    let mut snapshot = patched();
    let loadout = snapshot.catalog_add_ons[0].loadouts[0].clone();
    snapshot.projects = super::remote::federated().projects;
    snapshot.projects[0].bound_loadouts = vec![loadout.clone()];
    snapshot.loadouts.push(Loadout {
        extends: None,
        exclude: Vec::new(),
        inherited: Vec::new(),
        policies: Vec::new(),
        id: loadout,
        symbol: "tools".into(),
        module: module(),
        use_principles: vec![],
        use_bundles: vec![],
        skills: vec![],
        nested_loadouts: vec![],
        add_ons: vec![],
        span: span(0, 1),
    });
    let mut outside = snapshot.catalog_add_ons[1].clone();
    outside.id = "outside".into();
    outside.loadouts.clear();
    snapshot.catalog_add_ons.push(outside);
    for (id, provider) in [("here", 1), ("elsewhere", 2)] {
        snapshot.add_on_contracts.push(AddOnContract {
            id: id.into(),
            title: id.into(),
            summary: String::new(),
            file: FileId::new("terms.json"),
            providers: vec![snapshot.catalog_add_ons[provider].id.clone()],
        });
        snapshot.add_on_interactions.push(AddOnInteraction {
            id: [id, "link"].join("-"),
            kind: "bridge".into(),
            severity: "info".into(),
            summary: String::new(),
            guidance: String::new(),
            contract_ids: vec![id.into()],
            file: FileId::new("links.json"),
        });
    }
    let tracked = ["tools", "other"].map(|name| TrackedUpstream {
        loadout: name.into(),
        url: name.into(),
        root: name.into(),
        pin: "v1".into(),
    });
    snapshot.skill_coverage.push(SkillCoverageRecord {
        file: None,
        tracked: tracked.into(),
        ignored: vec![],
    });
    let project = &snapshot.projects[0].scope;
    let keep = |scope: &Scope| scope == project;
    let filter = ViewFilter {
        keep: &keep,
        ..ViewFilter::everything()
    };
    let mut state = OverlayState {
        tab: OverlayTab::Contracts,
        ..Default::default()
    };
    let mut show = |search: &str| {
        state.search = search.into();
        Stage::new().texts(|ui, theme| {
            let state = (&mut state, &mut UpstreamBases::default());
            overlay_overview(ui, &snapshot, filter, state, theme)
        })
    };
    let texts = show("");
    for title in [
        tr_views!(external_skills),
        tr_views!(patch_series),
        tr_views!(other_add_ons),
        tr_views!(document_coverage),
    ] {
        assert!(texts.contains(&[title, "1"].join(" · ")), "{texts:?}");
    }
    assert!(texts.contains(&[tr_views!(agreements), "2"].join(" · ")));
    assert!(texts.iter().any(|text| text == "here-link"));
    assert!(!texts.iter().any(|text| text.contains("elsewhere")));
    let filtered = show("link");
    assert!(filtered.contains(&[tr_views!(agreements), "1"].join(" · ")));
    assert!(filtered.contains(&[tr_views!(other_add_ons), "0"].join(" · ")));
}

#[test]
fn a_ranking_puts_the_surest_first_and_unrated_reasons_last() {
    let mut reasons = ["unrated", "low", "high", "gone"].map(super::fixture::premise);
    for (reason, confidence) in reasons.iter_mut().zip([None, Some(10), Some(90), Some(99)]) {
        reason.confidence = confidence;
        reason.status = PremiseStatus::Accepted;
    }
    reasons[1].review_by = Some(TODAY.into());
    reasons[3].status = PremiseStatus::Falsified;
    let names = |sort| {
        let groups = ranked(reasons.iter().collect(), sort, |item| Standing::from(*item));
        let items = groups.iter().flat_map(|(_, items)| items);
        items.map(|item| item.symbol.clone()).collect::<Vec<_>>()
    };
    let kept = ["unrated", "low", "high", "gone"];
    assert_eq!(names(ReasonSort::Default), kept);
    let surest = ["high", "low", "unrated", "gone"];
    assert_eq!(names(ReasonSort::Confidence), surest);
    let due = ["low", "unrated", "high", "gone"];
    assert_eq!(names(ReasonSort::ReviewDue), due);
    let low = Standing::from(&reasons[1]);
    assert!(!low.is_overdue(TODAY) && low.is_overdue("2030-06-16"));
}
