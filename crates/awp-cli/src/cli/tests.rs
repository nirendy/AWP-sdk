mod manifest;
mod policies;
mod scopes;

use super::*;
use std::fs;

const RULES: &str = "module rules\npremise Drift \"Notes go stale.\" { status accepted when_false \"Notes never change.\" }\npremise Speed \"Readers hurry.\" { status accepted when_false \"Readers wait.\" }\nprinciple Check from Drift { status accepted rule \"Check the notes.\" }\nprinciple Trim from any Drift, Speed { status accepted rule \"Trim the notes.\" }\n";
const GUIDE: &str = "module guide\nskill Check : prompt { trigger \"Check\" body \"Check it.\" }\nskill Review : rule { trigger \"Review\" use rules.Check }\n";

fn call(args: &[&str]) -> (String, Result<()>) {
    let args: Vec<_> = ["awp"]
        .iter()
        .chain(args)
        .map(|arg| (*arg).to_owned())
        .collect();
    let mut out = Vec::new();
    let result = run(&args, &mut out);
    (String::from_utf8(out).unwrap(), result)
}

fn workspace() -> (tempfile::TempDir, String) {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("rules.awp"), RULES).unwrap();
    fs::write(root.path().join("guide.awp"), GUIDE).unwrap();
    let path = root.path().to_str().unwrap().to_owned();
    (root, path)
}

#[test]
fn only_known_commands_replace_the_window() {
    let dispatched = |args: &[&str]| {
        let args: Vec<_> = args.iter().map(|arg| (*arg).to_owned()).collect();
        try_run_cli_from_args(&args).is_some()
    };
    assert!(!dispatched(&["awp"]));
    assert!(!dispatched(&["awp", "some/folder"]));
    assert!(!dispatched(&["awp", "some/sources.yaml"]));
    assert!(!dispatched(&["awp", "sources.yml"]));
    assert!(!dispatched(&["awp", "--unknown"]));
    assert!(dispatched(&["awp", "sync"]));
    assert!(dispatched(&["awp", "--version"]));
    assert!(dispatched(&["awp", "what-if"]));
}

#[test]
fn check_fails_on_errors_and_keeps_json_readable() {
    let (root, path) = workspace();
    let (text, result) = call(&["check", &path]);
    assert!(result.is_ok());
    assert_eq!(text, "2 files, 0 errors, 0 warnings\n");
    fs::write(root.path().join("bad.awp"), "module bad\nskill").unwrap();
    let (text, result) = call(&["check", &path]);
    assert!(result.is_err());
    assert!(text.starts_with("bad.awp:2:6 error: "), "{text}");
    let (text, result) = call(&["check", &path, "--json"]);
    assert!(result.is_err());
    let report: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(report["stats"]["error_count"], 1);
    assert_eq!(report["diagnostics"][0]["span"]["start_line"], 2);
}

#[test]
fn check_warns_when_approval_removes_a_skills_only_rule() {
    let (root, path) = workspace();
    fs::write(
        root.path().join("rules.awp"),
        r#"module rules
principle Check { standalone status experimental rule "Check the notes." }
"#,
    )
    .unwrap();
    let (text, result) = call(&["check", &path]);
    result.unwrap();
    assert!(text.contains("rules#principle:check"), "{text}");
    let (json, result) = call(&["check", &path, "--json"]);
    result.unwrap();
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(report["stats"]["warning_count"], 1);
    assert_eq!(
        report["diagnostics"][0]["code"]["no_approved_rules"]["symbol"],
        "Review"
    );
}

#[test]
fn what_if_separates_what_falls_from_what_weakens() {
    let (_root, path) = workspace();
    let (text, result) = call(&["what-if", &path, "Drift"]);
    result.unwrap();
    let (falls, weakened) = text.split_once("Weakened (1)").unwrap();
    assert!(falls.contains("guide#skill:review"));
    assert!(!falls.contains("rules#principle:trim"));
    assert!(weakened.contains("rules#principle:trim"));
    assert!(call(&["what-if", &path, "rules.Check"]).1.is_err());
}

#[test]
fn a_drift_check_never_writes() {
    let (_root, path) = workspace();
    let out = tempfile::tempdir().unwrap();
    let out = out.path().join("skills");
    let directory = out.to_str().unwrap();
    let checked = ["compile", &path, "--out", directory, "--check-drift"];
    let (text, result) = call(&checked);
    assert!(result.is_err());
    assert!(text.contains("missing review/SKILL.md"), "{text}");
    assert!(!out.exists());
    call(&["compile", &path, "--out", directory]).1.unwrap();
    call(&checked).1.unwrap();
    let printed = call(&["graph", &path]).0;
    assert_eq!(printed, fs::read_to_string(out.join("graph.json")).unwrap());
}

#[test]
fn rename_needs_one_symbol_and_writes_only_with_apply() {
    let (root, path) = workspace();
    let (_, ambiguous) = call(&["refs", &path, "Check"]);
    let ambiguous = ambiguous.unwrap_err().to_string();
    assert!(ambiguous.contains("guide#skill:check"), "{ambiguous}");
    assert!(ambiguous.contains("rules#principle:check"), "{ambiguous}");
    let (text, result) = call(&["refs", &path, "rules.Check"]);
    result.unwrap();
    assert_eq!(
        text,
        "rules.awp:4:11 declaration rules#principle:check\nguide.awp:3:50 reference\n"
    );
    let guide = root.path().join("guide.awp");
    call(&["rename", &path, "rules.Check", "Verify"]).1.unwrap();
    assert_eq!(fs::read_to_string(&guide).unwrap(), GUIDE);
    call(&["rename", &path, "rules.Check", "Verify", "--apply"])
        .1
        .unwrap();
    assert_eq!(
        fs::read_to_string(&guide).unwrap(),
        GUIDE.replace("rules.Check", "rules.Verify")
    );
    assert!(call(&["check", &path]).1.is_ok());
}
