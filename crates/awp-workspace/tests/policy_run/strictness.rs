use super::*;

const STYLE: &str = "{kind: rust_source_style, forbid: [comments]}";

#[cfg(unix)]
#[test]
fn a_tracked_file_behind_a_link_is_never_read() {
    use std::{os::unix::fs::symlink, process::Command};

    let outside = tempfile::tempdir().unwrap();
    write(outside.path(), "lib.rs", "// secret\n");
    write(outside.path(), "Cargo.toml", "secret = [\n");
    let root = repository(&rule(STYLE), &[("src/lib.rs", "pub struct Draft;\n")]);
    let git = |arguments: &[&str]| {
        let mut command = Command::new("git");
        let status = command.arg("-C").arg(root.path()).args(arguments).status();
        assert!(status.unwrap().success());
    };
    git(&["init", "--quiet"]);
    git(&["add", "--all"]);
    assert_eq!(run(&root).failures(), 0);

    fs::remove_dir_all(root.path().join("src")).unwrap();
    symlink(outside.path(), root.path().join("src")).unwrap();
    symlink(outside.path().join("lib.rs"), root.path().join("leaf.rs")).unwrap();
    let refused = "Cannot read the file. The path goes through a symbolic link.";
    let report = run(&root);
    assert_eq!(
        violations(&report),
        [("leaf.rs", None, refused), ("src/lib.rs", None, refused)]
    );

    fs::remove_dir_all(root.path().join(".git")).unwrap();
    symlink(
        outside.path().join("Cargo.toml"),
        root.path().join("Cargo.toml"),
    )
    .unwrap();
    pack(root.path(), "base", "{}", &crates_table("      []\n", ""));
    assert_eq!(violations(&run(&root)), [("Cargo.toml", None, refused)]);
    let required = rule("{kind: allowed_files, required: [leaf.rs]}");
    pack(root.path(), "base", "{}", &required);
    assert_eq!(
        violations(&run(&root)),
        [("", None, "No file matches leaf.rs")]
    );
}

#[test]
fn a_written_check_is_read_strictly_in_every_shape() {
    let legacy = "    only:\n      scope: {from: {kind: crate}}\n      allow:\n        - to: {table: crates, columns: [imports], missing: violation}\n";
    let table = "tables:\n  crates:\n    rows:\n      - {key: model, imports: []}\n";
    let files = [
        ("Cargo.toml", CARGO),
        ("crates/model/Cargo.toml", "[package]\nname = \"model\"\n"),
    ];
    for check in [
        "",
        "text",
        "[]",
        "{knid: allowed_files, required: [words.awp]}",
        "{kind: allowed_files, required: [words.awp], alowed: [\"*\"]}",
    ] {
        let rules = format!("{table}{}{legacy}", rule(check));
        let report = run(&repository(&rules, &files));
        assert_eq!(report.failures(), 1, "{check}: {report:#?}");
        let message = &report.problems[0].message;
        assert!(message.starts_with("Invalid check in only."), "{message}");
    }
    let rules = format!("{table}{}{legacy}", rule("").replace("    check: \n", ""));
    let report = run(&repository(&rules, &files));
    let result = &report.rules[0].result;
    assert_eq!(result, &PolicyRunState::Pass { inspected: 1 });
}

fn cases(check: &str, cases: &str) -> PolicyRunReport {
    let root = repository(&rule(check), &[]);
    let path = ".github/projections/base/rules.test.yaml";
    write(root.path(), path, &format!("cases:\n{cases}"));
    run(&root)
}

#[test]
fn cases_with_one_name_run_their_own_files() {
    let report = cases(
        STYLE,
        "  - {name: same, files: {a.rs: \"\"}, expect: {only: {outcome: pass}}}\n  - {name: same, files: {a.rs: \"// note\"}, expect: {only: {outcome: pass}}}\n",
    );
    let found: Vec<_> = report
        .fixtures
        .iter()
        .map(|item| (item.verified, item.line))
        .collect();
    assert_eq!(found, [(true, Some(2)), (false, Some(3))]);
    assert_eq!(report.failures(), 1);
}

#[test]
fn a_malformed_case_fails_but_an_inapplicable_one_does_not_run() {
    for case in [
        "fiels: {a.rs: \"\"}, expect: {only: {outcome: pass}}",
        "files: {a.rs: \"\"}, extra: 1, expect: {only: {outcome: pass}}",
        "files: {a.rs: 1}, expect: {only: {outcome: pass}}",
        "expect: {only: {outcome: pass}}",
        "extraction: {entities: 1}, expect: {only: {outcome: pass}}",
        "files: {a.md: \"\"}, expect: {only: {outcome: violation, violations: [{lnie: 1}]}}",
        "files: {a.rs: \"\"}, expect: {only: {outcome: pass, violatoins: []}}",
    ] {
        let report = cases(STYLE, &format!("  - {{name: odd, {case}}}\n"));
        assert_eq!(report.failures(), 1, "{case}: {report:#?}");
        let fixture = &report.fixtures[0];
        assert!(fixture.is_failure() && fixture.line == Some(2), "{case}");
    }
    let report = cases(
        STYLE,
        "  - {name: away, files: {a.md: \"\"}, expect: {only: {outcome: pass}}}\n",
    );
    assert_eq!((report.failures(), report.not_run()), (0, 2));
}

fn library(files: &[(&str, &str)]) -> Vec<String> {
    let check = "{kind: glossary_terms, bindings: {Draft: [\"model::Draft\"]}}";
    let mut all = vec![
        ("Cargo.toml", CARGO),
        ("crates/model/Cargo.toml", "[package]\nname = \"model\"\n"),
    ];
    all.extend(files);
    let report = run(&repository(&rule(check), &all));
    let found = violations(&report).into_iter();
    found
        .map(|(file, line, text)| {
            let name = file.rsplit('/').next().unwrap();
            format!("{name}:{} {text}", line.unwrap_or_default())
        })
        .collect()
}

#[test]
fn an_unfinished_declaration_is_reported_instead_of_a_crash() {
    let source = "pub struct Draft;\npub static mut COUNT: u8 = 0;\npub extern \"C\" fn run() {}\npub const unsafe fn go() {}\npub mod r#type { pub struct Page(pub fn(u8)); }\npub struct";
    let found = library(&[("crates/model/src/lib.rs", source)]);
    assert_eq!(found, ["lib.rs:6 A public declaration has no name"]);
    for end in 0..source.len() {
        library(&[("crates/model/src/lib.rs", &source[..end])]);
    }
    let macros = "pub struct Draft;\nmacro_rules! make ( ($n:ident) => ( pub struct $n; ) );\n";
    let found = library(&[("crates/model/src/lib.rs", macros)]);
    assert_eq!(found, [""; 0]);
}

#[test]
fn a_binding_needs_a_file_that_a_module_declaration_compiles() {
    let draft = "pub struct Draft;";
    let loose = library(&[
        ("crates/model/src/lib.rs", "pub mod inner { }"),
        ("crates/model/src/old.rs", draft),
    ]);
    assert_eq!(
        loose,
        [
            "rules.yaml:4 No public declaration of model::Draft. No module declaration compiles crates/model/src/old.rs:1"
        ]
    );
    for (root, file) in [
        ("mod old;", "crates/model/src/old.rs"),
        ("mod old;", "crates/model/src/old/mod.rs"),
        ("mod r#in { mod old; }", "crates/model/src/in/old.rs"),
        (
            "#[path = \"kept/a.rs\"] mod old;",
            "crates/model/src/kept/a.rs",
        ),
    ] {
        let found = library(&[("crates/model/src/lib.rs", root), (file, draft)]);
        assert_eq!(found, [""; 0], "{root} {file}");
    }
}

#[test]
fn a_raw_name_does_not_hide_a_lint_override() {
    let rules = rule("{kind: rust_source_style, forbid: [lint_overrides]}");
    let source = "#[r#allow(dead_code)]\nfn a() {}\n#[r#cfg_attr(test, r#expect(unused))]\nfn b() {}\n#[derive(Debug)]\nstruct C;\n";
    let report = run(&repository(&rules, &[("src/lib.rs", source)]));
    let lines: Vec<_> = violations(&report).iter().map(|item| item.1).collect();
    assert_eq!(lines, [Some(1), Some(3)]);
}
