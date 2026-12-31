use awp_core::*;
use awp_workspace::*;
use std::{fs, path::Path};
use tempfile::TempDir;

#[path = "policy_run/composition.rs"]
mod composition;
#[path = "policy_run/strictness.rs"]
mod strictness;

const TERMS: &str =
    "module words\nterm Draft { label \"draft\" definition \"A text that needs approval.\" }\n";

fn write(root: &Path, path: &str, content: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn repository(rules: &str, files: &[(&str, &str)]) -> TempDir {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "words.awp", TERMS);
    pack(root.path(), "base", "{}", rules);
    for (path, content) in files {
        write(root.path(), path, content);
    }
    root
}

fn pack(root: &Path, name: &str, header: &str, rules: &str) {
    let folder = format!(".github/projections/{name}");
    write(root, &format!("{folder}/projection.json"), header);
    write(root, &format!("{folder}/rules.yaml"), rules);
}

fn run(root: &TempDir) -> PolicyRunReport {
    let root = root.path();
    let snapshot = load_workspace(&LoadOptions {
        root: root.to_owned(),
        vault: None,
    })
    .unwrap();
    run_policies(&snapshot, root).unwrap()
}

fn violations(report: &PolicyRunReport) -> Vec<(&str, Option<usize>, &str)> {
    let states = report.rules.iter().map(|rule| &rule.result);
    let violations = states.filter_map(|state| match state {
        PolicyRunState::Violation { violations } => Some(violations),
        _ => None,
    });
    violations
        .flatten()
        .map(|item| {
            let file = item.file.as_deref().unwrap_or_default();
            (file, item.line, item.message.as_str())
        })
        .collect()
}

fn rule(check: &str) -> String {
    format!("rules:\n  - id: only\n    description: Example\n    check: {check}\n")
}

#[test]
fn allowed_files_reports_missing_and_unexpected_files() {
    let rules =
        rule("{kind: allowed_files, required: [README.md], allowed: [\"*.awp\", \".github/**\"]}");
    let root = repository(&rules, &[("extra/tool.sh", "echo")]);
    let report = run(&root);
    assert_eq!(
        violations(&report),
        [
            ("", None, "No file matches README.md"),
            (
                "extra/tool.sh",
                None,
                "No allowed pattern matches this file"
            ),
        ]
    );
    assert_eq!(report.failures(), 1);
    fs::remove_dir_all(root.path().join("extra")).unwrap();
    write(root.path(), "README.md", "Read this.");
    let report = run(&root);
    assert!(matches!(
        report.rules[0].result,
        PolicyRunState::Pass { .. }
    ));
    assert_eq!(report.failures(), 0);
}

const CARGO: &str = "[workspace]\nmembers = [\"crates/*\"]\n[workspace.dependencies]\nmodel = { path = \"crates/model\" }\nserde = \"1\"\n";

fn crates_table(rows: &str, options: &str) -> String {
    format!(
        "tables:\n  crates:\n    key: data.name\n    rows:\n{rows}{}",
        rule(&format!("{{kind: crate_dependencies{options}}}"))
    )
}

#[test]
fn crate_dependencies_follow_the_table_with_manifest_lines() {
    let rows = "      - {key: model, imports: []}\n      - {key: view, imports: [model]}\n";
    let options = ", complete_table: true, workspace_dependencies: true, workspace_lints: true";
    let lints = "[lints]\nworkspace = true\n";
    let model = format!(
        "[package]\nname = \"model\"\n{lints}[target.'cfg(unix)'.dev-dependencies]\nwindow = {{ package = \"view\", path = \"../view\" }}\n"
    );
    let view = format!(
        "[package]\nname = \"view\"\n{lints}[dependencies]\nmodel.workspace = true\nserde.workspace = true\n"
    );
    let root = repository(
        &crates_table(rows, options),
        &[
            ("Cargo.toml", CARGO),
            ("crates/model/Cargo.toml", &model),
            ("crates/view/Cargo.toml", &view),
        ],
    );
    let report = run(&root);
    assert_eq!(
        violations(&report),
        [
            (
                "crates/model/Cargo.toml",
                Some(6),
                "Declare view in the workspace"
            ),
            (
                "crates/model/Cargo.toml",
                Some(6),
                "model must not depend on view"
            ),
        ]
    );
    write(
        root.path(),
        "crates/model/Cargo.toml",
        &format!("[package]\nname = \"model\"\n{lints}"),
    );
    assert_eq!(run(&root).failures(), 0);
    write(
        root.path(),
        "crates/tool/Cargo.toml",
        "[package]\nname = \"tool\"\n",
    );
    assert_eq!(
        violations(&run(&root)),
        [
            (
                "crates/tool/Cargo.toml",
                None,
                "tool has no row in the table"
            ),
            (
                "crates/tool/Cargo.toml",
                None,
                "tool does not use the workspace lints"
            ),
        ]
    );
    write(root.path(), "crates/tool/Cargo.toml", "[package\n");
    let broken = run(&root);
    assert_eq!(violations(&broken)[0].0, "crates/tool/Cargo.toml");
    assert_eq!(broken.failures(), 1);
}

#[test]
fn a_missing_table_fails_instead_of_passing() {
    let root = repository(
        &rule("{kind: crate_dependencies}"),
        &[("Cargo.toml", CARGO)],
    );
    let report = run(&root);
    assert_eq!(report.failures(), 1);
    assert!(violations(&report)[0].2.starts_with("No table"));
}

#[test]
fn glossary_terms_need_one_public_declaration() {
    let bindings = "{kind: glossary_terms, bindings: {Draft: [\"model::Draft\"], Lost: [\"model::text::Page\"]}}";
    let manifest = "[package]\nname = \"model\"\n";
    let library =
        "mod text;\n/* pub struct Draft; */\npub struct Draft;\npub(crate) struct Page;\n";
    let page = "pub mod inner { pub struct Draft; }\nfn hide() { pub struct Page; }\npub const unsafe fn run() {}\n";
    let root = repository(
        &rule(bindings),
        &[
            ("Cargo.toml", CARGO),
            ("crates/model/Cargo.toml", manifest),
            ("crates/model/src/lib.rs", library),
            ("crates/model/src/text.rs", page),
        ],
    );
    let pack = ".github/projections/base/rules.yaml";
    let report = run(&root);
    let messages: Vec<_> = violations(&report);
    assert!(
        messages
            .iter()
            .all(|(file, line, _)| *file == pack && *line == Some(4))
    );
    let messages: Vec<_> = messages.into_iter().map(|(.., text)| text).collect();
    assert_eq!(
        messages,
        [
            "The glossary does not define Lost",
            "model::Draft is ambiguous. Found crates/model/src/lib.rs:3, crates/model/src/text.rs:1",
            "No public declaration of model::text::Page",
        ]
    );
}

#[test]
fn rust_style_sees_code_and_not_text() {
    let clean = "pub const A: &str = \"// no\";\nconst B: &str = r#\"/* \" no */\"#;\nconst C: char = '\"';\nconst D: u8 = b'\\'';\nfn e<'a>(value: &'a str) -> &'a str { value }\n#[derive(Debug)]\nstruct Allow { r#mod: u8 }\nfn expect(allow: u8) -> [u8; 1] { [allow] }\n";
    let bad = "//! Title\nfn a() {} // tail\n/* one /* two */ still */\n#[allow(dead_code)]\nfn b() {}\n#[cfg_attr(test, expect(unused))]\nfn c() {}\n#[rustfmt::skip]\nfn d() {}\n";
    let rules = rule("{kind: rust_source_style, forbid: [comments, lint_overrides]}");
    let root = repository(&rules, &[("src/clean.rs", clean)]);
    assert_eq!(violations(&run(&root)), []);
    write(root.path(), "src/bad.rs", bad);
    let report = run(&root);
    let lines: Vec<_> = violations(&report)
        .iter()
        .map(|(file, line, _)| (*file, line.unwrap()))
        .collect();
    assert_eq!(lines, [1, 2, 3, 4, 6, 8].map(|line| ("src/bad.rs", line)));
}

#[test]
fn enforcement_status_and_empty_scope_decide_what_blocks() {
    let check = "{kind: rust_source_style, forbid: [comments]}";
    let rules = format!(
        "rules:\n  - {{id: advice, description: A, enforcement: advisory, check: {check}}}\n  - {{id: draft, description: B, status: proposed, check: {check}}}\n  - {{id: old, description: C, status: deprecated, check: {check}}}\n  - {{id: away, description: D, scope_paths: [lost], check: {check}}}\n  - {{id: other, description: E}}\n"
    );
    let root = repository(&rules, &[("src/lib.rs", "// note\n")]);
    let report = run(&root);
    let states: Vec<_> = report
        .rules
        .iter()
        .map(|rule| match &rule.result {
            PolicyRunState::Pass { .. } => "pass",
            PolicyRunState::Violation { .. } => "violation",
            PolicyRunState::NotRun { .. } => "not run",
        })
        .collect();
    assert_eq!(
        states,
        ["violation", "violation", "not run", "not run", "not run"]
    );
    assert_eq!(report.failures(), 0);
}

#[test]
fn a_child_pack_replaces_its_base_and_keeps_provenance() {
    let check = "{kind: rust_source_style, forbid: [comments]}";
    let base = format!(
        "rules:\n  - {{id: plain, description: A, check: {check}}}\n  - {{id: read-me, description: B, check: {{kind: allowed_files, required: [README.md]}}}}\n"
    );
    let root = repository(&base, &[("src/lib.rs", "// note\n")]);
    assert_eq!(run(&root).failures(), 2);
    pack(
        root.path(),
        "child",
        r#"{"extends": "base", "exclude_rules": ["read-me"], "override_rules": [{"id": "plain", "enforcement": "advisory"}]}"#,
        "rules: []\n",
    );
    let report = run(&root);
    assert_eq!(report.failures(), 0, "{report:#?}");
    let [rule] = &report.rules[..] else {
        panic!("{:#?}", report.rules);
    };
    assert_eq!(
        rule.origin.as_ref().unwrap().as_str(),
        "catalog#policy:base"
    );
    assert!(!rule.blocking && matches!(rule.result, PolicyRunState::Violation { .. }));
    let replaced: Vec<_> = report.replaced.keys().map(PolicyId::as_str).collect();
    assert_eq!(replaced, ["catalog#policy:base"]);
}

#[test]
fn a_misspelled_base_rule_or_check_fails_the_run() {
    let check = rule("{kind: allowed_files, required: [words.awp]}");
    for (header, rules) in [
        (r#"{"extends": "bsae"}"#, "rules: []\n".to_owned()),
        (
            r#"{"extends": "base", "exclude_rules": ["onyl"]}"#,
            "rules: []\n".into(),
        ),
        ("{}", rule("{kind: allowed_flies}")),
        ("{", "rules: []\n".into()),
    ] {
        let root = repository(&check, &[]);
        assert_eq!(run(&root).failures(), 0);
        pack(root.path(), "child", header, &rules);
        let report = run(&root);
        assert_eq!(report.failures(), 1, "{header}: {report:#?}");
        assert_eq!(report.problems.len(), 1);
    }
}

#[test]
fn fixtures_must_match_the_outcome_and_the_listed_violations() {
    let rules = rule("{kind: rust_source_style, forbid: [comments]}");
    let root = repository(&rules, &[]);
    let case = |name: &str, given: &str, expected: &str| {
        format!("  - name: {name}\n    {given}\n    expect: {{only: {expected}}}\n")
    };
    let note = "files: {a.rs: \"\\n// note\"}";
    let cases = [
        case(
            "right",
            note,
            "{outcome: violation, violations: [{file: a.rs, line: 2}]}",
        ),
        case(
            "wrong line",
            note,
            "{outcome: violation, violations: [{file: a.rs, line: 1}]}",
        ),
        case("wrong count", note, "{outcome: violation, violations: []}"),
        case("wrong outcome", note, "{outcome: pass}"),
        case("no input", "about: nothing", "{outcome: pass}"),
        case(
            "odd key",
            note,
            "{outcome: violation, violations: [{place: a.rs}]}",
        ),
    ];
    let path = ".github/projections/base/rules.test.yaml";
    write(root.path(), path, &format!("cases:\n{}", cases.concat()));
    let report = run(&root);
    let states: Vec<_> = report
        .fixtures
        .iter()
        .map(|item| (item.verified, item.is_failure()))
        .collect();
    let (right, wrong) = ((true, false), (false, true));
    assert_eq!(states, [right, wrong, wrong, wrong, wrong, wrong]);
    assert_eq!(report.failures(), 5);
    assert_eq!(report.fixtures[1].line, Some(5));
}

#[test]
fn this_repository_follows_its_own_packs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let snapshot = load_workspace(&LoadOptions {
        root: root.clone(),
        vault: None,
    })
    .unwrap();
    let report = run_policies(&snapshot, &root).unwrap();
    assert_eq!(report.failures(), 0, "{report:#?}");
    let boundary = PolicyId::new("catalog#policy:awp-boundaries");
    let mut rules = report
        .rules
        .iter()
        .filter(|rule| rule.policy_id == boundary);
    assert!(rules.all(|rule| matches!(rule.result, PolicyRunState::Pass { .. })));
    let mut fixtures = report.fixtures.iter();
    assert!(fixtures.any(|item| item.policy_id == boundary && item.verified));
}
