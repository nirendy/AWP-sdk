use awp_core::*;
use awp_workspace::*;
use std::{fs, path::Path};
use tempfile::TempDir;

const RECORDS: [(&str, &str); 6] = [
    (
        "global/tenets/core.yaml",
        r#"imports: { facts: facts.yaml }
reexports: [facts]
tenets:
  # Keep this note.
  vision:calm-work:
    role: vision
    status: accepted
    review_when: After the next survey.
    priority: 5
    derives_from: [facts#premise:people-tire]
    text: |
      People finish work without strain.
  principle:short-steps:
    status: accepted
    derives_from:
      [vision:calm-work, facts#premise:steps-hide]
    priority: 4
    confidence: 2
    review_when: After trial.
    text: Keep each step short.
    unknown_key: { nested: [1, 2] }
  principle:stands-alone:
    standalone: true
    text: Name the owner.
  principle:old-rule:
    status: dismissed
    text: Do it twice.
"#,
    ),
    (
        "global/tenets/facts.yaml",
        r#"tenets:
  premise:people-tire:
    text: People tire during long work.
    when_false: Nobody tires during long work.
    review_when: End of trial.
  premise:steps-hide:
    status: proposed
    text: Long steps hide mistakes.
"#,
    ),
    (
        "projects/garden/tenets.yaml",
        "imports:\n  base: ../../global/tenets/core.yaml\ntenets: {}\n",
    ),
    (
        "projects/garden/guards.yaml",
        r#"guards:
  - id: step-length
    type: size
    prevents: A step that nobody can finish.
    mode: ratchet
    status: proposed
    baseline: limits.yaml
    review_when: After trial.
    confidence: 2
    runs_at: [edit, commit]
    check: Count the lines.
    tenets:
      serves: [base#principle:short-steps, base#premise:people-tire]
      tensions: [base#principle:old-rule]
"#,
    ),
    (
        "projects/garden/glossary.yaml",
        "title: Garden\nterms:\n- term: Raised Bed\n  definition: A planting box.\n  avoid: [planter]\n- term: Nameless\n",
    ),
    ("projects/broken/tenets.yaml", "tenets:\n  - [unclosed\n"),
];

const LOCAL: &str = r#"module local
principle Pace from facts.steps-hide { rule "Set the pace." }
skill Plant : rule { trigger "Fill a planter" use core.short-steps, Pace }
"#;

fn write(root: &Path, path: &str, content: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn workspace() -> (TempDir, TempDir, WorkspaceSnapshot) {
    let root = tempfile::tempdir().unwrap();
    let vault = tempfile::tempdir().unwrap();
    write(root.path(), "local.awp", LOCAL);
    for (path, content) in RECORDS {
        write(vault.path(), path, content);
    }
    write(vault.path(), "notes/other.yaml", "tenets: [ignored");
    let snapshot = load_workspace(&LoadOptions {
        root: root.path().into(),
        vault: Some(vault.path().into()),
    })
    .unwrap();
    (root, vault, snapshot)
}

fn text<'a>(snapshot: &'a WorkspaceSnapshot, span: &Span) -> &'a str {
    &snapshot.file(&span.file).unwrap().content[span.start_byte..span.end_byte]
}

#[test]
fn an_imported_vision_keeps_its_review_trigger_and_warns_about_unapproved_support() {
    let (_root, _vault, snapshot) = workspace();
    let vision = snapshot
        .vision(&VisionId::new("core#vision:calm-work"))
        .unwrap();
    assert_eq!(
        vision.review_when.as_deref(),
        Some("After the next survey.")
    );
    assert!(snapshot.diagnostics.iter().any(|d| {
        d.span == vision.span
            && d.severity == DiagnosticSeverity::Warning
            && matches!(&d.code, DiagnosticCode::UnapprovedGrounding { parents, .. }
            if parents == &["facts#premise:people-tire"])
    }));
}

#[test]
fn records_join_the_lineage_through_aliases_reexports_and_visions() {
    let (_root, _vault, snapshot) = workspace();
    let premise = snapshot
        .premise(&PremiseId::new("facts#premise:people-tire"))
        .unwrap();
    assert_eq!(premise.status, PremiseStatus::Unspecified);
    assert_eq!(premise.review_when.as_deref(), Some("End of trial."));
    assert_eq!(
        premise.when_false.as_deref(),
        Some("Nobody tires during long work.")
    );
    let rule = snapshot
        .principle(&PrincipleId::new("core#principle:short-steps"))
        .unwrap();
    assert_eq!(
        (rule.priority, rule.confidence, rule.review_when.as_deref()),
        (Some(4), Some(2), Some("After trial."))
    );
    let skill = &snapshot.compiled_skills[0];
    assert!(skill.omitted_not_approved.contains(&rule.id));
    assert!(!skill.markdown.contains(&rule.rule));
    assert_eq!(
        rule.from,
        [
            PremiseId::new("facts#premise:people-tire"),
            PremiseId::new("facts#premise:steps-hide")
        ]
    );
    assert!(text(&snapshot, &rule.span).starts_with("principle:short-steps:"));
    assert!(text(&snapshot, &rule.span).ends_with("nested: [1, 2] }"));
    assert!(
        snapshot
            .principles
            .iter()
            .all(|item| item.symbol != "old-rule")
    );
    let guard = &snapshot.guards[0];
    assert_eq!(guard.status, PremiseStatus::Proposed);
    assert_eq!(guard.baseline.as_deref(), Some("limits.yaml"));
    assert_eq!(guard.review_when.as_deref(), Some("After trial."));
    assert_eq!(guard.confidence, Some(2));
    assert_eq!(guard.id.as_str(), "garden#guard:step-length");
    assert_eq!(
        (&guard.mode, guard.runs_at.as_str()),
        (&GuardMode::Ratchet, "edit, commit")
    );
    assert_eq!(
        guard.serves,
        [PrincipleId::new("core#principle:short-steps")]
    );
    let report = snapshot.falsification_for(&premise.id).unwrap();
    let falls: Vec<_> = report.items.iter().map(|item| item.id.as_str()).collect();
    assert!(falls.contains(&"garden#guard:step-length"));
    assert!(falls.contains(&"local#skill:plant"));
    let cited = find_references(&snapshot, &rule.id.clone().into(), false);
    assert_eq!(cited.len(), 2);
    assert!(
        cited
            .iter()
            .all(|span| text(&snapshot, span) == "short-steps")
    );
}

#[test]
fn record_gaps_are_warnings_and_only_unreadable_yaml_is_an_error() {
    let (_root, _vault, snapshot) = workspace();
    let errors: Vec<_> = snapshot
        .diagnostics
        .iter()
        .filter(|item| item.severity == DiagnosticSeverity::Error)
        .collect();
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert_eq!(
        errors[0].span.file.as_str(),
        "vault/projects/broken/tenets.yaml"
    );
    assert_eq!(snapshot.stats.error_count, 1);
    let warned = |matches: fn(&DiagnosticCode) -> bool| {
        snapshot
            .diagnostics
            .iter()
            .filter(|item| item.severity == DiagnosticSeverity::Warning && matches(&item.code))
            .count()
    };
    assert_eq!(
        warned(
            |code| matches!(code, DiagnosticCode::UngroundedPrinciple { symbol } if symbol == "stands-alone")
        ),
        0
    );
    assert_eq!(
        warned(
            |code| matches!(code, DiagnosticCode::UnresolvedSymbol { symbol } if symbol == "base#principle:old-rule")
        ),
        1
    );
    assert_eq!(
        warned(
            |code| matches!(code, DiagnosticCode::WrongSymbolKind { symbol, .. } if symbol == "base#premise:people-tire")
        ),
        0
    );
    assert_eq!(
        warned(
            |code| matches!(code, DiagnosticCode::SyntaxError { detail } if detail.contains("Nameless"))
        ),
        1
    );
}

#[test]
fn local_edits_keep_the_records_and_never_write_them() {
    let (_root, vault, snapshot) = workspace();
    assert_eq!(reanalyze(&snapshot), snapshot);
    let avoided = snapshot
        .diagnostics
        .iter()
        .find(|item| matches!(item.code, DiagnosticCode::GlossaryAvoidTerm { .. }))
        .unwrap();
    let fixed = apply_quick_fix(&snapshot, avoided).unwrap();
    assert_eq!(fixed.premises, snapshot.premises);
    assert_eq!(fixed.stats.error_count, snapshot.stats.error_count);
    assert_eq!(fixed.stats.warning_count + 1, snapshot.stats.warning_count);

    let record = FileId::new("vault/global/tenets/facts.yaml");
    let edited = apply_in_memory_edit(&snapshot, &record, "tenets: {}".into());
    assert_eq!(edited, snapshot);
    let id = PremiseId::new("facts#premise:people-tire").into();
    assert!(plan_rename(&snapshot, &id, "Tired").is_err());
    let local = FileId::new("local.awp");
    assert!(save_files(&fixed, &[local.clone(), record]).is_err());
    assert_eq!(
        fs::read_to_string(snapshot.file_path(&local).unwrap()).unwrap(),
        LOCAL
    );
    for (path, content) in RECORDS {
        assert_eq!(
            fs::read_to_string(vault.path().join(path)).unwrap(),
            content
        );
    }
}

#[test]
fn records_with_the_same_folder_name_get_distinct_modules() {
    let root = tempfile::tempdir().unwrap();
    let list = "- term: Seed\n  definition: A start.\n";
    write(root.path(), "a/garden/glossary.yaml", list);
    write(root.path(), "b/garden/glossary.yaml", list);
    write(root.path(), "b/garden/glossary/tools.yaml", list);
    let snapshot = load_workspace(&LoadOptions {
        root: root.path().into(),
        vault: Some(root.path().into()),
    })
    .unwrap();
    let ids: Vec<_> = snapshot.terms.iter().map(|term| term.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "a.garden#term:seed",
            "b.garden#term:seed",
            "tools#term:seed"
        ]
    );
    assert_eq!(snapshot.stats.error_count, 0);
}

#[test]
fn standalone_principle_does_not_warn_as_ungrounded() {
    let root = tempfile::tempdir().unwrap();
    let tenets = "\
tenets:
  principle:deliberate-standalone:
    role: principle
    standalone: true
    text: Keep one clear owner.
  principle:missing-ground:
    role: principle
    text: Follow the hidden rule.
";
    write(root.path(), "projects/demo/tenets.yaml", tenets);
    let snapshot = load_workspace(&LoadOptions {
        root: root.path().into(),
        vault: Some(root.path().into()),
    })
    .unwrap();
    let ungrounded: Vec<_> = snapshot
        .diagnostics
        .iter()
        .filter_map(|item| match &item.code {
            DiagnosticCode::UngroundedPrinciple { symbol } => Some(symbol.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(ungrounded, ["missing-ground"]);
    let standalone = snapshot
        .principles
        .iter()
        .find(|p| p.symbol == "deliberate-standalone")
        .unwrap();
    assert!(standalone.standalone);
}
