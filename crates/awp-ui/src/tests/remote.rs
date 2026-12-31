use super::*;
use crate::publish::visible_lines;

fn change(name: &str) -> FileDiff {
    let line = |kind, text: &str| DiffLine {
        old_line: None,
        new_line: None,
        kind,
        text: text.into(),
    };
    let mut lines = vec![line(DiffLineKind::Context, "same"); 20];
    lines.insert(10, line(DiffLineKind::Removed, "before"));
    lines.insert(11, line(DiffLineKind::Added, "after"));
    FileDiff {
        file: FileId::new(name),
        display_path: name.into(),
        lines,
        added: 1,
        removed: 1,
    }
}

fn preview(source: &str, mode: PublishMode) -> PublishPreview {
    PublishPreview {
        source_id: SourceId::new(source),
        target_label: source.into(),
        mode,
        changes: vec![change("a.yaml")],
        warnings: Vec::new(),
        blocked_reason: None,
    }
}

fn opened(previews: Vec<PublishPreview>) -> PublishModalState {
    let messages = previews
        .iter()
        .map(|preview| (preview.source_id.clone(), "Sharpen".to_owned()))
        .collect();
    PublishModalState {
        open: true,
        previews,
        messages,
        ..Default::default()
    }
}

struct Modal {
    stage: Stage,
    state: PublishModalState,
}

impl Modal {
    fn new(state: PublishModalState) -> Self {
        Self {
            stage: Stage::new(),
            state,
        }
    }

    fn frame(&mut self, events: Vec<Event>) -> (Option<PublishAction>, Vec<(String, Pos2)>) {
        let state = &mut self.state;
        self.stage
            .painted(events, |ui, theme| publish_modal(ui.ctx(), state, theme))
    }

    fn texts(&mut self) -> Vec<(String, Pos2)> {
        self.frame(Vec::new());
        self.frame(Vec::new()).1
    }

    fn shows(&mut self, text: &str) -> bool {
        self.texts().iter().any(|(shown, _)| shown.contains(text))
    }

    fn click(&mut self, label: &str) -> Option<PublishAction> {
        let texts = self.texts();
        let (_, pos) = texts.iter().find(|(shown, _)| shown.starts_with(label))?;
        let state = &mut self.state;
        self.stage
            .click(*pos, 1, |ui, theme| publish_modal(ui.ctx(), state, theme))
    }
}

#[test]
fn a_blocked_preview_explains_itself_and_offers_no_confirmation() {
    let mut blocked = preview("library", PublishMode::VaultCommit);
    blocked.blocked_reason = Some(PublishBlockReason::ReadOnlyPath {
        file: FileId::new("locked.md"),
    });
    let mut modal = Modal::new(opened(vec![blocked]));
    let reason = format!(
        tr_remote!(publish_blocked_fmt),
        reason = format_args!(tr_remote!(publish_locked_fmt), file = "locked.md")
    );
    assert!(modal.shows(&reason));
    assert!(modal.shows("+ after"));
    assert!(!modal.shows(tr_remote!(confirm_vault)));
    assert_eq!(modal.click(tr_remote!(cancel)), Some(PublishAction::Close));
}

#[test]
fn a_confirmation_needs_a_message_and_names_the_shown_source() {
    let mut modal = Modal::new(opened(vec![
        preview("library", PublishMode::VaultCommit),
        preview("market", PublishMode::GitPullRequest),
    ]));
    let library = SourceId::new("library");
    let market = SourceId::new("market");
    modal.state.messages.insert(library.clone(), " ".into());
    assert_eq!(modal.click(tr_remote!(confirm_vault)), None);
    modal
        .state
        .messages
        .insert(library.clone(), "Library".into());
    modal.state.messages.remove(&market);
    assert_eq!(modal.click("market"), None);
    assert_eq!(modal.state.selected_source, 1);
    assert_eq!(modal.click(tr_remote!(confirm_pull_request)), None);
    assert_eq!(modal.state.messages[&library], "Library");
    modal.state.messages.insert(market, "Sharpen ".into());
    assert_eq!(
        modal.click(tr_remote!(confirm_pull_request)),
        Some(PublishAction::Confirm {
            source_id: SourceId::new("market"),
            message: "Sharpen".into(),
        })
    );
}

#[test]
fn an_unknown_size_has_no_total_change_and_the_buttons_stay_in_the_window() {
    let item = |receiver: &str, has_unknown_sizes| TokenImpact {
        receiver: receiver.to_owned(),
        harness: None,
        before: DeliveredTokens::Known(21),
        after: DeliveredTokens::Known(30),
        budget: Some(25),
        is_over_budget: false,
        has_unknown_sizes,
    };
    let mut review = preview("library", PublishMode::VaultCommit);
    review.changes = vec![change("a.yaml"); 40];
    let mut modal = Modal::new(opened(vec![review]));
    let source = SourceId::new("library");
    let many = vec![item("Everyday", true); 40];
    modal
        .state
        .impacts
        .insert(source.clone(), Impact::Known(many));
    assert!(modal.shows(tr_delivery!(unknown)));
    assert!(!modal.shows("+9"));
    let texts = modal.texts();
    let mut buttons = texts
        .iter()
        .filter(|(text, _)| text == tr_remote!(confirm_vault));
    assert!(buttons.next().unwrap().1.y < 680.0);

    let known = Impact::Known(vec![item("Everyday", false)]);
    modal.state.impacts.insert(source, known);
    assert!(modal.shows("+9"));
    assert!(!modal.shows(tr_delivery!(unknown)));
}

#[test]
fn the_confirmation_stays_in_a_small_window_under_long_content() {
    let warning = |place: usize| PublishWarning::MissingRevision {
        file: FileId::new(format!("notes/{place}.md")),
    };
    let item = |place: usize| TokenImpact {
        receiver: format!("Receiver{place}"),
        harness: None,
        before: DeliveredTokens::Known(21),
        after: DeliveredTokens::Known(30),
        budget: Some(25),
        is_over_budget: true,
        has_unknown_sizes: false,
    };
    let source = SourceId::new("library");
    let message = ["Sharpen"; 40].join("\n");
    for size in [Vec2::new(760.0, 620.0), Vec2::new(420.0, 300.0)] {
        let mut review = preview("library", PublishMode::VaultCommit);
        review.changes = vec![change("a.yaml"); 40];
        review.warnings = (0..30).map(warning).collect();
        let mut modal = Modal::new(opened(vec![review]));
        modal.stage.size = size;
        modal.state.messages.insert(source.clone(), message.clone());
        let impacts = Impact::Known((0..40).map(item).collect());
        modal.state.impacts.insert(source.clone(), impacts);
        modal.state.result = Some(Err("refused".repeat(200)));
        let window = Rect::from_min_size(Pos2::ZERO, size).shrink(12.0);
        for label in [
            tr_remote!(publish_title),
            tr_remote!(confirm_vault),
            tr_remote!(cancel),
        ] {
            let texts = modal.texts();
            let (_, place) = texts.iter().find(|(text, _)| text == label).unwrap();
            assert!(window.contains(*place), "{label} {place:?}");
        }
        assert_eq!(
            modal.click(tr_remote!(confirm_vault)),
            Some(PublishAction::Confirm {
                source_id: source.clone(),
                message: message.clone(),
            })
        );
    }
}

#[test]
fn an_unresolved_receiver_is_unknown_and_a_removed_one_is_named_removed() {
    use DeliveredTokens::{Absent, Known, Unresolved};
    let source = SourceId::new("library");
    for (before, after, shown) in [
        (Known(21), Unresolved, tr_delivery!(unknown)),
        (Unresolved, Unresolved, tr_delivery!(unknown)),
        (Known(21), Absent, tr_studio!(impact_removed)),
        (Absent, Known(21), tr_studio!(impact_added)),
    ] {
        let mut modal = Modal::new(opened(vec![preview("library", PublishMode::VaultCommit)]));
        let item = TokenImpact {
            receiver: "Everyday".into(),
            harness: None,
            before,
            after,
            budget: None,
            is_over_budget: false,
            has_unknown_sizes: false,
        };
        let impact = Impact::Known(vec![item]);
        modal.state.impacts.insert(source.clone(), impact);
        let texts = modal.texts();
        let has = |wanted: &str| texts.iter().any(|(text, _)| text == wanted);
        assert!(has("Everyday") && has(shown), "{texts:?}");
        for wrong in ["−21", "+21", "0"] {
            assert!(!has(wrong), "{wrong} {texts:?}");
        }
    }
}

#[test]
fn a_running_publish_holds_the_window_and_its_result_moves_to_the_next_source() {
    let mut modal = Modal::new(opened(vec![
        preview("library", PublishMode::VaultCommit),
        preview("market", PublishMode::GitPullRequest),
    ]));
    modal.state.publishing = true;
    assert!(modal.shows(tr_remote!(publishing)));
    assert!(!modal.shows(tr_remote!(confirm_vault)));
    assert_eq!(modal.click(tr_remote!(cancel)), None);
    let escape = Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    assert_eq!(modal.frame(vec![escape.clone()]).0, None);

    let library = SourceId::new("library");
    let market = SourceId::new("market");
    modal.state.finish(&library, Err("refused".into()));
    assert!(modal.shows("refused"));
    modal.click("library");
    assert!(modal.shows("refused"));
    assert!(modal.shows(tr_remote!(confirm_vault)));
    let done = PublishResult {
        mode: PublishMode::VaultCommit,
        commit: Some("abc123".into()),
        pr_url: None,
        branch: None,
        files: Vec::new(),
    };
    modal.state.finish(&library, Ok(done.clone()));
    assert!(modal.shows("abc123"));
    assert!(modal.shows(&format!(tr_remote!(publish_done_fmt), target = "library")));
    assert!(!modal.shows(tr_remote!(confirm_vault)));
    assert!(modal.shows(tr_remote!(confirm_pull_request)));
    assert_eq!(modal.state.offered(&library), None);
    let left: Vec<_> = modal
        .state
        .previews
        .iter()
        .map(|p| p.source_id.as_str())
        .collect();
    assert_eq!((left, modal.state.selected_source), (vec!["market"], 0));
    modal.state.finish(&market, Ok(done));
    assert!(modal.shows("abc123"));
    assert!(!modal.shows(tr_remote!(confirm_pull_request)));
    assert!(!modal.shows(tr_remote!(publish_nothing)));
    assert_eq!(modal.frame(vec![escape]).0, Some(PublishAction::Close));
}

#[test]
fn a_preview_in_preparation_can_only_be_cancelled() {
    let mut modal = Modal::new(PublishModalState {
        open: true,
        preparing: true,
        ..Default::default()
    });
    assert!(modal.shows(tr_remote!(publish_preparing)));
    assert!(!modal.shows(tr_remote!(publish_nothing)));
    assert_eq!(modal.click(tr_remote!(cancel)), Some(PublishAction::Close));
}

#[test]
fn every_warning_and_block_names_its_subject() {
    let file = || FileId::new("a.yaml");
    let source_id = SourceId::new("elsewhere");
    let mut shown = preview("library", PublishMode::VaultCommit);
    shown.warnings = vec![
        PublishWarning::MissingRevision { file: file() },
        PublishWarning::StaleCache { source_id },
        PublishWarning::DetachedDraft { file: file() },
        PublishWarning::CheckSkipped,
    ];
    let mut texts = Vec::new();
    for reason in [
        PublishBlockReason::ReadOnlyPath { file: file() },
        PublishBlockReason::InvalidPath { file: file() },
        PublishBlockReason::MissingRevision { file: file() },
        PublishBlockReason::DetachedDraft { file: file() },
        PublishBlockReason::NoChanges,
    ] {
        let text = labels::publish_block(&reason);
        let names_file = !matches!(reason, PublishBlockReason::NoChanges);
        assert_eq!(text.contains("a.yaml"), names_file, "{text}");
        shown.blocked_reason = Some(reason);
        let mut modal = Modal::new(opened(vec![shown.clone()]));
        assert!(modal.shows(&text));
        assert!(modal.shows("elsewhere"));
        assert!(modal.shows(tr_remote!(publish_check_skipped)));
        texts.push(text);
    }
    texts.extend(shown.warnings.iter().map(labels::publish_warning));
    let count = texts.len();
    texts.sort();
    texts.dedup();
    assert_eq!(texts.len(), count);
}

#[test]
fn a_loadout_opens_its_nested_loadouts_and_lists_its_add_ons() {
    let mut snapshot = federated();
    let nested = snapshot.symbols[0].id.clone();
    let base = LoadoutId::canonical(&module(), "Base");
    snapshot.loadouts = vec![Loadout {
        extends: None,
        exclude: Vec::new(),
        inherited: Vec::new(),
        policies: Vec::new(),
        id: base.clone(),
        symbol: "Base".into(),
        module: module(),
        use_principles: Vec::new(),
        use_bundles: Vec::new(),
        skills: Vec::new(),
        nested_loadouts: vec![LoadoutId::canonical(&module(), "Reading")],
        add_ons: vec!["notify".into()],
        span: span(0, 0),
    }];
    let scope = LoadoutScope::Loadout(base);
    let show = |ui: &mut Ui, theme: &Theme| loadout_panel(ui, &snapshot, &scope, None, theme);
    press_all(
        &show,
        &[("Reading", Some(UiEvent::Select(nested))), ("notify", None)],
    );
}

#[test]
fn a_diff_keeps_only_the_lines_near_a_change() {
    let lines = change("a").lines;
    let shown = |lines: &[DiffLine]| {
        let ranges = visible_lines(lines).into_iter();
        ranges
            .map(|range| (range.start, range.end))
            .collect::<Vec<_>>()
    };
    assert_eq!(shown(&lines), [(7, 15)]);
    assert_eq!(shown(&lines[..5]), []);
    assert_eq!(shown(&lines[10..12]), [(0, 2)]);
    let apart = [&lines[..], &lines[..]].concat();
    assert_eq!(shown(&apart), [(7, 15), (29, 37)]);
}

#[test]
fn a_locked_editor_shows_its_state_and_ignores_typing() {
    let mut stage = Stage::new();
    let mut text = String::from("name");
    let options = EditorOptions {
        kind: HighlightKind::Yaml,
        read_only: true,
        focus: true,
        view: 0,
    };
    let mut show = |stage: &mut Stage, events, line| {
        stage.painted(events, |ui, theme| {
            awp_editor_for(ui, "locked", &mut text, &[], line, options, theme)
        })
    };
    show(&mut stage, Vec::new(), Some(1));
    let (_, texts) = show(&mut stage, Vec::new(), None);
    assert!(
        texts
            .iter()
            .any(|(shown, _)| shown == tr_remote!(read_only))
    );
    for event in [
        Event::Text("x".into()),
        Event::Paste("y".into()),
        Event::Cut,
    ] {
        let (output, _) = show(&mut stage, vec![event], None);
        assert!(!output.changed);
        assert!(output.cursor_byte.is_some());
    }
    assert_eq!(text, "name");
}

pub(super) fn federated() -> WorkspaceSnapshot {
    let at = |file: &str| Span {
        file: FileId::new(file),
        ..span(0, 0)
    };
    let document = |file: &str, kind| RuleDocument {
        id: FileId::new(file),
        title: file.into(),
        scope: Scope::Global,
        kind,
        relative_path: file.into(),
        token_count: 1,
    };
    let project = ProjectId::canonical(&module(), "alpha");
    let adviser = AdviserId::canonical(&module(), "planner");
    let loadout = LoadoutId::canonical(&module(), "Reading");
    WorkspaceSnapshot {
        documents: vec![
            document("main.md", DocumentKind::WorkflowDoc),
            document("names/daily.yaml", DocumentKind::WorkflowDoc),
            document("SOUL.md", DocumentKind::Soul),
        ],
        symbols: vec![SymbolInfo {
            display_name: Default::default(),
            id: loadout.clone().into(),
            symbol: "Reading".into(),
            module: module(),
            kind: SymbolKind::Loadout,
            scope: Scope::Global,
            summary: String::new(),
            span: Some(at("list.json")),
        }],
        projects: vec![Project {
            depends_on: Vec::new(),
            related_to: Vec::new(),
            description: Default::default(),
            category: Default::default(),
            status: Default::default(),
            repositories: Default::default(),
            bound_add_ons: Default::default(),
            entity_file: Default::default(),
            overview_file: Default::default(),
            adapter: Default::default(),
            has_decisions: Default::default(),
            has_specs: Default::default(),
            scope: Scope::Project(project.clone()),
            id: project,
            slug: "alpha".into(),
            name: "Alpha".into(),
            dispatcher: Some("route.md".into()),
            bound_profiles: vec!["steady".into()],
            bound_loadouts: vec![loadout.clone(), LoadoutId::canonical(&module(), "lost")],
            workflow_files: vec![FileId::new("main.md")],
            has_tenets: true,
            has_glossary: false,
            has_guards: false,
            has_budgets: true,
            span: at("absent.json"),
        }],
        advisers: vec![Adviser {
            presence: Default::default(),
            council_seat: Default::default(),
            runtime_name: Default::default(),
            bot_id: Default::default(),
            marketplace_only: Default::default(),
            scope: Scope::Adviser(adviser.clone()),
            id: adviser,
            slug: "planner".into(),
            name: "Planner".into(),
            description: String::new(),
            remit: "days".into(),
            soul_file: Some(FileId::new("SOUL.md")),
            loadouts: vec![loadout],
            skills: Vec::new(),
            workflows: vec!["daily".into(), "yearly".into()],
            watches: Vec::new(),
            adapters: vec!["chat".into()],
            span: at("absent.json"),
        }],
        ..Default::default()
    }
}

#[test]
fn cards_link_to_every_known_part_and_name_the_missing_ones() {
    let snapshot = federated();
    let open = |file: &str| Some(UiEvent::OpenDocument(FileId::new(file)));
    let reading = Some(UiEvent::Select(entity(snapshot.symbols[0].id.clone())));
    let lost = format!(tr_remote!(not_found_fmt), name = "lost");
    let project =
        |ui: &mut Ui, theme: &Theme| project_card(ui, &snapshot.projects[0], &snapshot, theme);
    let adviser =
        |ui: &mut Ui, theme: &Theme| adviser_card(ui, &snapshot.advisers[0], &snapshot, theme);
    let chosen = Some(UiEvent::Select(snapshot.projects[0].id.clone().into()));
    press_all(
        &project,
        &[
            ("Alpha", chosen),
            ("Reading", reading.clone()),
            ("main.md", open("main.md")),
            (&lost, None),
        ],
    );
    press_all(
        &adviser,
        &[
            ("SOUL.md", None),
            ("Reading", reading),
            ("names/daily.yaml", open("names/daily.yaml")),
            ("yearly", None),
        ],
    );
}

fn press_all(
    show: &dyn Fn(&mut Ui, &Theme) -> Option<UiEvent>,
    expected: &[(&str, Option<UiEvent>)],
) {
    for (label, event) in expected {
        let mut stage = Stage::new();
        let (_, texts) = stage.painted(Vec::new(), show);
        let found = texts.iter().find(|(shown, _)| shown == label);
        let (_, pos) = found.unwrap_or_else(|| panic!("{label} {texts:?}"));
        assert_eq!(&stage.click(*pos, 1, show), event, "{label}");
    }
}

#[test]
fn document_headers_show_the_project_title_instead_of_the_slug() {
    let mut snapshot = federated();
    let scope = snapshot.projects[0].scope.clone();
    snapshot.documents[0].scope = scope.clone();
    let id = snapshot.documents[0].id.clone();
    let texts = Stage::new().texts(|ui, theme| document_page(ui, &snapshot, &id, theme));
    assert!(texts.contains(&labels::scope(&scope, Some(&snapshot))));
}
