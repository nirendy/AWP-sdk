use super::views::{patched, step, workflow};
use super::*;

fn show(
    snapshot: &WorkspaceSnapshot,
    state: &mut OverlayState,
) -> impl FnMut(&mut Ui, &Theme) -> Option<UiEvent> {
    move |ui: &mut Ui, theme: &Theme| {
        let state = (&mut *state, &mut UpstreamBases::default());
        overlay_overview(ui, snapshot, ViewFilter::everything(), state, theme)
    }
}

#[test]
fn externals_group_by_repository_loadout_and_mode() {
    let mut snapshot = patched();
    for (name, url) in [
        ("weigh", "https://example.org/tools/scale.git"),
        ("cut", "https://example.org/tools/scale.git"),
    ] {
        let mut overlay = snapshot.overlays[0].clone();
        overlay.id = OverlayId::canonical(&module(), name);
        overlay.symbol = name.into();
        overlay.upstream = url.into();
        overlay.mode = OverlayMode::AsIs;
        snapshot.overlays.push(overlay);
    }
    let mut state = OverlayState::default();
    let texts = Stage::new().texts(show(&snapshot, &mut state));
    let has = |texts: &[String], wanted: &str| texts.iter().any(|text| text == wanted);
    assert!(
        has(&texts, "tools/scale") && has(&texts, "weigh"),
        "{texts:?}"
    );
    let patched = format!(tr_views!(patched_fmt), count = 1);
    assert!(has(&texts, &patched));

    Stage::new().press(("tools/scale", 1), show(&snapshot, &mut state));
    let texts = Stage::new().texts(show(&snapshot, &mut state));
    assert!(!has(&texts, "weigh") && has(&texts, "sort"));
    Stage::new().press((tr_views!(collapse_all), 1), show(&snapshot, &mut state));
    assert!(!has(
        &Stage::new().texts(show(&snapshot, &mut state)),
        "sort"
    ));
    Stage::new().press((tr_views!(expand_all), 1), show(&snapshot, &mut state));
    assert!(has(
        &Stage::new().texts(show(&snapshot, &mut state)),
        "weigh"
    ));

    Stage::new().press((tr_views!(import_mode), 1), show(&snapshot, &mut state));
    assert_eq!(state.group_by, GroupBy::Mode);
    let texts = Stage::new().texts(show(&snapshot, &mut state));
    assert!(has(&texts, tr!(overlay_as_is)) && !has(&texts, "tools/scale"));
    Stage::new().press((tr!(kind_loadout), 1), show(&snapshot, &mut state));
    assert_eq!(state.group_by, GroupBy::Loadout);
    let texts = Stage::new().texts(show(&snapshot, &mut state));
    assert!(has(&texts, tr_views!(no_loadout)), "{texts:?}");
}

fn document(id: &str, title: &str, kind: DocumentKind) -> RuleDocument {
    RuleDocument {
        id: FileId::new(id),
        title: title.into(),
        scope: Scope::Global,
        kind,
        relative_path: id.into(),
        token_count: 3,
    }
}

fn press(
    snapshot: &WorkspaceSnapshot,
    text: &str,
    show: impl Fn(&mut Ui, &WorkspaceSnapshot, &Theme) -> Option<UiEvent>,
) -> Option<UiEvent> {
    Stage::new().press((text, 1), |ui, theme| show(ui, snapshot, theme))
}

#[test]
fn a_choice_workflow_shows_routes_instead_of_a_chain() {
    let tenet = entity(PremiseId::canonical(&module(), "Low"));
    let mut light = step("Light", 1);
    light.note = Some("from-shelf".into());
    light.triggers = vec!["pocket".into()];
    light.tenets = vec![tenet.clone()];
    light.manual_gate = true;
    let mut flow = workflow("names/paper.yaml", vec![light, step("Heavy", 2)], vec![]);
    flow.kind = Some("choose".into());
    flow.group = Some("Paper".into());
    flow.backing_doc = Some(FileId::new("guide.md"));
    let id = flow.id.clone();
    let mut snapshot = snapshot();
    snapshot.symbols = vec![SymbolInfo {
        id: tenet.clone(),
        symbol: "low".into(),
        module: module(),
        kind: SymbolKind::Premise,
        scope: Scope::Global,
        display_name: None,
        summary: String::new(),
        span: Some(span(0, 1)),
    }];
    snapshot.documents = vec![document("guide.md", "Guide", DocumentKind::WorkflowDoc)];
    snapshot.workflows = vec![flow];
    let show = |ui: &mut Ui, snapshot: &WorkspaceSnapshot, theme: &Theme| {
        workflow_view(ui, snapshot, &id, &mut WorkflowState::default(), theme)
    };
    let texts = Stage::new().texts(|ui, theme| show(ui, &snapshot, theme));
    let has = |wanted: &str| texts.iter().any(|text| text == wanted);
    for wanted in [
        tr_views!(format_yaml),
        tr_views!(choose_one),
        tr_views!(only_if),
        tr!(manual_gate),
        "Paper",
        "pocket",
        "from-shelf",
        "Heavy",
    ] {
        assert!(has(wanted), "{wanted}{texts:?}");
    }
    assert!(!has(tr!(steps)));
    assert_eq!(press(&snapshot, "low", show), Some(UiEvent::Select(tenet)));
    let guide = Some(UiEvent::OpenDocument(FileId::new("guide.md")));
    assert_eq!(press(&snapshot, "Guide", show), guide);
}

#[test]
fn a_catalog_page_lists_its_flows_and_the_overview_folds_large_groups() {
    let file = FileId::new("names/paper.yaml");
    let mut snapshot = WorkspaceSnapshot {
        documents: vec![document(file.as_str(), "paper", DocumentKind::WorkflowDoc)],
        ..Default::default()
    };
    for place in 0..60 {
        let mut flow = workflow(file.as_str(), vec![step("Cut", 1)], vec![]);
        let name = ["Flow", &place.to_string()].concat();
        flow.id = WorkflowId::canonical(&module(), &name);
        flow.title = name;
        flow.group = Some(if place < 30 { "Paper" } else { "Ink" }.into());
        snapshot.workflows.push(flow);
    }
    let first = Some(UiEvent::Select(snapshot.workflows[0].id.clone().into()));
    let page = |ui: &mut Ui, snapshot: &WorkspaceSnapshot, theme: &Theme| {
        workflow_catalog(ui, snapshot, &file, theme)
    };
    let texts = Stage::new().texts(|ui, theme| page(ui, &snapshot, theme));
    assert!(texts.iter().any(|text| text == tr_views!(workflow_catalog)));
    assert!(texts.iter().any(|text| text == "60"));
    let place = texts.iter().any(|text| text == "Flow30");
    assert!(place, "{texts:?}");

    let mut state = WorkflowState::default();
    let filter = ViewFilter::everything;
    let mut stage = Stage::new();
    let texts =
        stage.texts(|ui, theme| workflow_overview(ui, &snapshot, filter(), &mut state, theme));
    assert!(!texts.iter().any(|text| text == "Flow0"), "{texts:?}");
    let title = texts.iter().find(|text| text.starts_with("Paper"));
    let title = title.expect("group").clone();
    stage.press((&title, 1), |ui, theme| {
        workflow_overview(ui, &snapshot, filter(), &mut state, theme)
    });
    let event = stage.press(("Flow0", 1), |ui, theme| {
        workflow_overview(ui, &snapshot, filter(), &mut state, theme)
    });
    assert_eq!(event, first);
}

#[test]
fn an_exclusion_list_links_each_known_file() {
    let list = document(
        "names/not-workflows.yaml",
        "skipped",
        DocumentKind::WorkflowDoc,
    );
    let id = list.id.clone();
    let text = "-·old/notes.md\n-·old/lost.md\n".replace('·', " ");
    let snapshot = WorkspaceSnapshot {
        files: vec![SourceFile::local(id.clone(), "x.yaml", text.as_str(), 1)],
        documents: vec![
            list,
            document("old/notes.md", "Notes", DocumentKind::ProjectSpec),
        ],
        ..Default::default()
    };
    let page = |ui: &mut Ui, snapshot: &WorkspaceSnapshot, theme: &Theme| {
        document_page(ui, snapshot, &id, theme)
    };
    let texts = Stage::new().texts(|ui, theme| page(ui, &snapshot, theme));
    let lost = format!(tr_remote!(not_found_fmt), name = "old/lost.md");
    assert!(texts.contains(&lost), "{texts:?}");
    let notes = Some(UiEvent::OpenDocument(FileId::new("old/notes.md")));
    assert_eq!(press(&snapshot, "Notes", page), notes);
}

#[test]
fn an_exclusion_list_prefers_the_file_of_its_own_source() {
    let kind = DocumentKind::ProjectSpec;
    let place = |id: &str, title: &str, path: &str, kind| RuleDocument {
        relative_path: path.into(),
        ..document(id, title, kind)
    };
    let list = "names/not-workflows.yaml";
    let id = FileId::new(["own", list].join("/"));
    let text = "- a.md\n- b.md\n";
    let snapshot = WorkspaceSnapshot {
        files: vec![SourceFile::local(id.clone(), "x.yaml", text, 1)],
        documents: vec![
            place(id.as_str(), "skipped", list, DocumentKind::WorkflowDoc),
            place("own/a.md", "Near", "a.md", kind),
            place("far/a.md", "Away", "a.md", kind),
            place("far/b.md", "Left", "b.md", kind),
            place("old/b.md", "Right", "b.md", kind),
        ],
        ..Default::default()
    };
    let texts = Stage::new().texts(|ui, theme| document_page(ui, &snapshot, &id, theme));
    let has = |wanted: &str| texts.iter().any(|text| text == wanted);
    assert!(has("Near") && !has("Away") && !has("Left") && !has("Right"));
    assert!(has(&format!(tr_remote!(not_found_fmt), name = "b.md")));
}

#[test]
fn equal_repository_names_on_two_hosts_never_share_a_group() {
    let mut snapshot = patched();
    let mut twin = snapshot.overlays[0].clone();
    snapshot.overlays[0].upstream = "https://example.org/tools/scale.git".into();
    twin.id = OverlayId::canonical(&module(), "weigh");
    twin.symbol = "weigh".into();
    twin.upstream = "https://example.net/tools/scale".into();
    snapshot.overlays.push(twin);
    let mut state = OverlayState::default();
    let first = ["tools/scale", "example.net"].join(" · ");
    let second = ["tools/scale", "example.org"].join(" · ");
    let texts = Stage::new().texts(show(&snapshot, &mut state));
    assert!(
        texts.contains(&first) && texts.contains(&second),
        "{texts:?}"
    );
    Stage::new().press((&first, 1), show(&snapshot, &mut state));
    let texts = Stage::new().texts(show(&snapshot, &mut state));
    assert!(texts.iter().any(|text| text == "sort"));
    assert!(!texts.iter().any(|text| text == "weigh"));
}

#[test]
fn a_loadout_filter_hides_the_other_owners_of_a_shared_external() {
    let mut snapshot = patched();
    let other = LoadoutId::canonical(&module(), "spare");
    let owners = &mut snapshot.catalog_add_ons[0].loadouts;
    let kept = Scope::Loadout(owners[0].clone());
    owners.push(other);
    let mut state = OverlayState {
        group_by: GroupBy::Loadout,
        ..Default::default()
    };
    let mut titles = |keep: &dyn Fn(&Scope) -> bool| {
        let filter = ViewFilter {
            keep,
            ..ViewFilter::everything()
        };
        let texts = Stage::new().texts(|ui, theme| {
            let state = (&mut state, &mut UpstreamBases::default());
            overlay_overview(ui, &snapshot, filter, state, theme)
        });
        let count = |name: &str| texts.iter().filter(|text| *text == name).count();
        (count("tools"), count("spare"))
    };
    assert_eq!(titles(&|_| true), (1, 1));
    assert_eq!(titles(&|scope| *scope == kept), (1, 0));
}

#[test]
fn a_search_opens_folded_groups_without_changing_them() {
    let snapshot = patched();
    let mut state = OverlayState::default();
    Stage::new().press((tr_views!(collapse_all), 1), show(&snapshot, &mut state));
    let folds = state.collapsed_groups.clone();
    let has_card = |state: &mut OverlayState| {
        let texts = Stage::new().texts(show(&snapshot, state));
        texts.iter().any(|text| text == "sort")
    };
    assert!(!has_card(&mut state) && !folds.is_empty());
    state.search = "sor".into();
    assert!(has_card(&mut state));
    Stage::new().press(("https://example.org/tasks", 1), |ui, theme| {
        let texts = (&mut state, &mut UpstreamBases::default());
        overlay_overview(ui, &snapshot, ViewFilter::everything(), texts, theme)
    });
    assert_eq!(state.collapsed_groups, folds);
    state.search.clear();
    assert!(!has_card(&mut state));
}
