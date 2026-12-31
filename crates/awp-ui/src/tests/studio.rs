use super::*;
use crate::cursor::NavKey;

fn found() -> Found {
    Found {
        files: vec![FoundFile {
            file: FileId::new("a.awp"),
            source: String::new(),
            lines: vec![FoundLine {
                span: span(0, 3),
                text: "old-match".into(),
                mark: 0..3,
            }],
        }],
        total: 1,
        is_truncated: false,
    }
}

#[test]
fn enter_opens_a_current_result_and_never_a_stale_one() {
    let found = found();
    let mut state = SearchState {
        query: "old".into(),
        ..SearchState::default()
    };
    for is_pending in [true, false] {
        let page = SearchPage {
            found: Some(&found),
            is_pending,
            sources: &[],
            is_focused: true,
        };
        let mut stage = Stage::new();
        let mut show =
            |ui: &mut Ui, theme: &Theme| search_view(ui, &page, &[NavKey::Open], &mut state, theme);
        assert_eq!(
            stage.frame(Vec::new(), &mut show).event.is_none(),
            is_pending
        );
        let texts = stage.texts(&mut show);
        let has = |wanted: &str| texts.iter().any(|text| text == wanted);
        assert_eq!(has(tr_studio!(search_wait)), is_pending);
        let counts = format!(tr_studio!(search_counts_fmt), hits = 1, files = 1);
        assert_eq!(has(&counts), !is_pending);
        let place = stage.place("old-match", &mut show);
        let clicked = stage.click(place, 1, |ui, theme| {
            search_view(
                ui,
                &page,
                &[],
                &mut SearchState {
                    query: "old".into(),
                    ..SearchState::default()
                },
                theme,
            )
            .event
        });
        assert_eq!(clicked.is_none(), is_pending);
    }
}

#[test]
fn a_policy_case_reads_as_an_expectation_and_never_as_a_result() {
    let id = PolicyId::canonical(&module(), "review");
    let case = |name: &str, expected_outcome| PolicyTestCase {
        name: name.into(),
        rule_id: "cite".into(),
        expected_outcome,
        case: None,
    };
    let snapshot = WorkspaceSnapshot {
        policies: vec![PolicyProjection {
            extends: Vec::new(),
            exclude_rules: Vec::new(),
            override_rules: Vec::new(),
            inherited: Vec::new(),
            id: id.clone(),
            title: "Review".into(),
            scope: Scope::Global,
            file: FileId::new("projection.json"),
            rules_file: FileId::new("rules.yaml"),
            tests_file: None,
            native_checker: "checker".into(),
            shared_in_loadouts: Vec::new(),
            rules: Vec::new(),
            test_cases: vec![
                case("cited", PolicyOutcome::Pass),
                case("uncited", PolicyOutcome::Violation),
            ],
        }],
        ..Default::default()
    };
    let texts = Stage::new().texts(|ui, theme| policy_card(ui, (&snapshot, ""), &id, theme));
    let has = |wanted: &str| texts.iter().any(|text| text.eq_ignore_ascii_case(wanted));
    for wanted in [
        tr_studio!(policy_cases),
        tr_studio!(outcome_pass),
        tr_studio!(outcome_violation),
    ] {
        assert!(wanted.starts_with("Expect") && has(wanted), "{texts:?}");
    }
    assert!(has(tr_studio!(policy_cases_note)), "{texts:?}");
    assert!(!has("pass") && !has("violation"), "{texts:?}");
}
