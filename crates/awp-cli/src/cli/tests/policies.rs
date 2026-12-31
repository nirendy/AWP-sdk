use super::*;
use serde_json::Value;

const EXAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/composition");

#[test]
fn the_example_shows_inherited_changed_and_excluded_rules() {
    let (text, result) = call(&["policies", EXAMPLE]);
    result.unwrap();
    for expected in [
        "  Extends  catalog#policy:shared-rules\n",
        "    From  catalog#policy:shared-rules\n",
        "    Changed by  catalog#policy:repository-rules\n",
        "  Excluded  keep-a-changelog  catalog#policy:shared-rules\n",
    ] {
        assert!(text.contains(expected), "{text}");
    }
    let (text, result) = call(&["policies", "run", EXAMPLE]);
    result.unwrap();
    assert!(!text.contains("FAIL"), "{text}");
    assert!(text.contains("PASS     catalog#policy:repository-rules/keep-known-files\n"));
    assert!(text.ends_with("Failures: 0   Not run: 3\n"), "{text}");
    assert!(text.contains("Replaced  catalog#policy:shared-rules by"));
}

#[test]
fn a_selected_base_runs_its_own_rules_and_fails() {
    let args = ["policies", "run", EXAMPLE, "--policy", "shared-rules"];
    let (text, result) = call(&args);
    assert_eq!(result.unwrap_err().to_string(), "1 policy failure");
    assert!(text.contains("No file matches CHANGELOG.md"), "{text}");
    let (text, result) = call(&[&args[..], &["--json"]].concat());
    assert!(result.is_err());
    let report: Value = serde_json::from_str(&text).unwrap();
    let mut rules = report["rules"].as_array().unwrap().iter();
    let rule = rules.find(|rule| rule["state"] == "violation").unwrap();
    assert_eq!(rule["rule_id"], "keep-a-changelog");
    let (_, result) = call(&["policies", "run", EXAMPLE, "--policy", "lost"]);
    assert!(result.is_err());
}

#[test]
fn a_manifest_needs_a_repository_and_shows_exclusions() {
    let manifest = format!("{EXAMPLE}.yaml");
    let (_, result) = call(&["policies", "run", &manifest]);
    assert_eq!(
        result.unwrap_err().to_string(),
        "Give --repo with a manifest"
    );
    let (text, result) = call(&["policies", "run", &manifest, "--repo", EXAMPLE]);
    result.unwrap();
    assert!(!text.contains("FAIL"), "{text}");
    let (text, result) = call(&["delivery", EXAMPLE, "--receiver", "writing#profile:reports"]);
    result.unwrap();
    assert!(
        text.contains("  writing#skill:write-note  by writing#loadout:report-editing\n"),
        "{text}"
    );
}
