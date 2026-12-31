use super::*;

const TOUR: [TutorialStep; 2] = [TutorialStep::Tabs, TutorialStep::Search];

fn term(module: &str, label: &str, definition: &str, avoid: &[&str]) -> Term {
    let module = ModuleId::new(module);
    Term {
        related: vec!["Manuscript".into()],
        imports: Vec::new(),
        status: None,
        id: TermId::canonical(&module, label),
        symbol: label.into(),
        module,
        label: label.into(),
        definition: definition.into(),
        avoid: avoid.iter().map(|word| (*word).into()).collect(),
        span: span(0, 1),
    }
}

fn entry(label: &'static str, cap: &str) -> HelpEntry {
    HelpEntry {
        key: label.into(),
        group: tr_tutorial!(commands),
        label,
        caps: vec![cap.into()],
        detail: cap.into(),
        step: Some(TutorialStep::Search),
    }
}

fn help() -> Vec<HelpEntry> {
    vec![
        entry("Save all", "Ctrl+Shift+S"),
        entry("Autosave", "Ctrl+Alt+S"),
        entry("Save", "Ctrl+S"),
        entry("Show uses", "Shift+F12"),
        entry("Open source", "F12"),
    ]
}

struct Guide<'a> {
    terms: &'a [Term],
    tour: &'a [TutorialStep],
    step: TutorialStep,
    lookup: bool,
}

impl Guide<'_> {
    fn show(&self, ui: &mut Ui, theme: &Theme, state: &mut LookupState) -> Option<TutorialAction> {
        let room = ui.ctx().content_rect();
        state.read(ui.ctx());
        let page = TutorialPage {
            step: self.step,
            done: &Default::default(),
            tour: self.tour,
            keys: &[],
            page_keys: [None; 2],
            neighbours: [None; 2],
            workspace: self.terms,
            selected: None,
            lookup: self.lookup,
            help: &help,
            is_scarce: false,
            site: Site {
                screen: room,
                room,
                spots: &[],
                menu: None,
                is_menu_open: false,
                rows: None,
            },
            drawer: None,
        };
        tutorial_view(ui.ctx(), &page, state, theme)
    }
}

fn asking(query: &str) -> LookupState {
    let mut state = LookupState::default();
    state.reset();
    state.query = query.into();
    state
}

#[test]
fn lookup_ranks_exact_matches_supports_multi_word_and_workspace_avoid_terms() {
    let terms = [
        term("first", "draft", "Needs approval.", &["rough copy"]),
        term("second", "draft", "Is a sketch.", &["version"]),
    ];
    let guide = Guide {
        terms: &terms,
        tour: &TOUR,
        step: TutorialStep::Tabs,
        lookup: true,
    };
    let labels: Vec<_> = help().iter().map(|entry| entry.label).collect();
    let mut stage = Stage::new();
    let mut found = |query: &str| {
        let mut state = asking(query);
        let shown = stage.texts(|ui, theme| guide.show(ui, theme, &mut state));
        shown
            .into_iter()
            .filter(|text| labels.contains(&text.as_str()) || text == "draft")
            .collect::<Vec<_>>()
    };
    assert_eq!(found("save"), ["Save", "Save all", "Autosave"]);
    assert_eq!(found("F12"), ["Open source", "Show uses"]);
    assert_eq!(found("source  open"), ["Open source"]);
    assert_eq!(found("uses f12"), ["Show uses"]);
    assert_eq!(found("rough copy"), ["draft"]);
    assert_eq!(found("manuscript"), ["draft", "draft"]);
    assert!(found("rough f12").is_empty());

    let mut state = asking("draft");
    let mut show = |ui: &mut Ui, theme: &Theme| guide.show(ui, theme, &mut state);
    stage.frame(Vec::new(), &mut show);
    let press = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    for key in [egui::Key::ArrowDown, egui::Key::Enter] {
        assert_eq!(stage.frame(vec![press(key)], &mut show), None);
    }
    for _ in 0..10 {
        stage.frame(Vec::new(), &mut show);
    }
    let texts = stage.texts(&mut show);
    assert!(texts.contains(&terms[1].definition), "{texts:?}");
    assert!(!texts.contains(&terms[0].definition), "{texts:?}");
}

#[test]
fn lookup_rows_keep_the_key_of_their_entry_and_link_to_the_lesson() {
    let guide = Guide {
        terms: &[],
        tour: &TOUR,
        step: TutorialStep::Tabs,
        lookup: true,
    };
    let mut stage = Stage::new();
    for (query, label, expected) in [
        ("save", "Save", TutorialAction::ChooseHelp("Save".into())),
        (
            "save",
            "Save all",
            TutorialAction::ChooseHelp("Save all".into()),
        ),
        (
            "zzz",
            tr_tutorial!(open_palette),
            TutorialAction::OpenPalette,
        ),
        ("zzz", tr_tutorial!(back_to_lesson), TutorialAction::Lookup),
    ] {
        let mut state = asking(query);
        let show = |ui: &mut Ui, theme: &Theme| guide.show(ui, theme, &mut state);
        assert_eq!(stage.press((label, 1), show), Some(expected), "{label}");
    }
    let title = TutorialStep::Search.title();
    let link = format!(tr_tutorial!(lesson_link_fmt), title = title);
    let mut state = asking("open source");
    let show = |ui: &mut Ui, theme: &Theme| guide.show(ui, theme, &mut state);
    let expected = TutorialAction::Go(TutorialStep::Search);
    assert_eq!(stage.press((&link, 1), show), Some(expected));
}

#[test]
fn tutorial_page_missing_step_does_not_panic() {
    for tour in [&TOUR[..], &[]] {
        for lookup in [false, true] {
            let guide = Guide {
                terms: &[],
                tour,
                step: TutorialStep::Patches,
                lookup,
            };
            let mut state = asking("");
            let texts = Stage::new().texts(|ui, theme| guide.show(ui, theme, &mut state));
            assert!(!texts.is_empty());
        }
    }
}
