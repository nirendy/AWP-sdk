#![cfg(unix)]

use super::*;
use serde_json::{Value, json};
use std::{os::unix::fs::PermissionsExt, path::Path};
use tempfile::{TempDir, tempdir};

const FAKE_SPACE: &str = r#"#!/usr/bin/env python3
import json, pathlib, sys
here = pathlib.Path(sys.argv[0]).parent
action, path = sys.argv[4:6]
with (here/'calls').open('a') as calls:
    calls.write(action + '\n')
if (here/'offline').exists():
    sys.exit('no route')
space = here/'space'
if action == 'ls':
    found = [p for p in (space/path).rglob('*') if p.is_file()]
    print(json.dumps({'truncated': False, 'entries': [
        {'path': str(p.relative_to(space)), 'type': 'file', 'size': p.stat().st_size, 'lastModified': 1}
        for p in found]}))
elif action == 'read':
    print(json.dumps({'content': (space/path).read_text(), 'revision': 'r1'}))
else:
    raise AssertionError(sys.argv)
"#;

const SPACE: [(&str, &str); 9] = [
    (
        "shared/tenets.yaml",
        "tenets:\n  premise:notes-fade:\n    status: accepted\n    text: Notes fade.\n    review_when: Notes last.\n",
    ),
    ("standing/tone.md", "# Tone\n\nBe plain.\n"),
    ("projects/alpha/workflows/main.md", "# Alpha route\n"),
    (
        "projects/alpha/tenets.yaml",
        "tenets:\n  principle:sow:\n    status: proposed\n    text: Sow early.\n",
    ),
    ("projects/beta/marketplace.json", "{\"project\": "),
    ("advisers/planner/profile.yaml", "name: Planner\n"),
    ("advisers/planner/SOUL.md", "# Calm\n"),
    (
        "advisers/planner/skills/plan/SKILL.md",
        "---\nname: plan\ndescription: Plan a day.\n---\nList the hours.\n",
    ),
    ("advisers/planner/workflows.yaml", "- daily\n"),
];

const SKIM: &str = "---\nname: skim\ndescription: Skim a page.\n---\nRead the headings.\n";

fn write(root: &Path, path: &str, content: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn setup() -> (TempDir, String) {
    let root = tempdir().unwrap();
    for (path, content) in SPACE {
        write(&root.path().join("space"), path, content);
    }
    write(
        root.path(),
        "market/catalog/loadouts/reading/skills/skim/SKILL.md",
        SKIM,
    );
    write(root.path(), "market/own/rules.awp", RULES);
    let program = root.path().join("sb");
    fs::write(&program, FAKE_SPACE).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    let manifest = json!({
        "version": 1,
        "name": "Test",
        "cache_dir": "cache",
        "sources": [
            {
                "kind": "silverbullet",
                "id": "library",
                "label": "Library",
                "space": "Docs",
                "layout": {
                    "global_tenets_dirs": ["shared"],
                    "standing_dirs": ["standing"],
                    "projects_dir": "projects",
                    "advisers_dir": "advisers",
                },
            },
            {
                "kind": "local",
                "id": "market",
                "label": "Market",
                "path": "market",
                "layout": {"marketplace_root": ".", "awp_roots": ["own"]},
            },
        ],
    });
    let path = root.path().join("sources.yaml");
    fs::write(&path, manifest.to_string()).unwrap();
    let path = path.to_str().unwrap().to_owned();
    (root, path)
}

fn calls(root: &TempDir) -> usize {
    let path = root.path().join("calls");
    let count = fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .count();
    let _ = fs::remove_file(path);
    count
}

fn printed(args: &[&str]) -> (Value, Result<()>) {
    let (text, result) = call(args);
    (serde_json::from_str(&text).unwrap(), result)
}

#[test]
fn sync_counts_every_source_and_reports_an_offline_one() {
    let (root, path) = setup();
    let (report, result) = printed(&["sync", &path, "--json"]);
    result.unwrap();
    assert_eq!(
        report["counts"],
        json!({"global_items": 2, "projects": 2, "advisers": 1, "loadouts": 1, "skills": 2, "documents": 5, "diagnostics": 2})
    );
    assert_eq!(report["sources"][0]["state"], "connected");
    assert_eq!(report["sources"][0]["file_count"], SPACE.len());
    assert_eq!(report["sources"][1]["kind"], "local");

    fs::write(root.path().join("offline"), "").unwrap();
    let (text, result) = call(&["sync", &path]);
    assert_eq!(result.unwrap_err().to_string(), "Offline sources: library");
    assert!(text.contains("offline    library"), "{text}");
    assert!(text.contains("no route"), "{text}");
    assert!(text.contains("projects: 2"), "{text}");
}

#[test]
fn commands_read_a_filled_cache_and_fetch_only_when_needed() {
    let (root, path) = setup();
    call(&["graph", &path]).1.unwrap();
    assert!(calls(&root) > 0);
    let (text, _) = call(&["refs", &path, "notes-fade"]);
    assert!(text.contains("library/shared/tenets.yaml"), "{text}");
    assert_eq!(calls(&root), 0);
    call(&["measure", &path, "--sync"]).1.unwrap();
    assert!(calls(&root) > 0);
    assert!(call(&["check", "market", "--sync"]).1.is_err());
    assert!(call(&["check", &path, "--vault", "."]).1.is_err());

    let renamed = call(&["rename", &path, "rules.Check", "Verify", "--apply"]);
    renamed.1.unwrap();
    let rules = fs::read_to_string(root.path().join("market/own/rules.awp")).unwrap();
    assert!(rules.contains("principle Verify"));
}

#[test]
fn a_scope_limits_the_diagnostics_the_exit_code_and_the_measures() {
    let (_root, path) = setup();
    let stats = |scope: &str| {
        let (report, result) = printed(&["check", &path, "--json", "--scope", scope]);
        let stats = &report["stats"];
        let count = |name: &str| stats[name].as_u64().unwrap();
        assert_eq!(result.is_err(), count("error_count") > 0, "{scope}");
        assert_eq!(
            report["diagnostics"].as_array().unwrap().len() as u64,
            count("error_count") + count("warning_count")
        );
        (
            count("file_count"),
            count("error_count"),
            count("warning_count"),
        )
    };
    assert_eq!(stats("all"), (11, 1, 1));
    assert_eq!(stats("global"), (2, 0, 0));
    assert_eq!(stats("project:alpha"), (2, 0, 1));
    assert_eq!(stats("project:Beta"), (1, 1, 0));
    assert_eq!(stats("adviser:planner"), (4, 0, 0));
    assert_eq!(stats("loadout:reading"), (1, 0, 0));

    let skills = |scope: &str| {
        let (report, result) = printed(&["measure", &path, "--json", "--scope", scope]);
        result.unwrap();
        let skills = report["skills"].as_array().unwrap().iter();
        skills
            .map(|skill| skill["skill_id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(skills("all").len(), 2);
    assert!(skills("global").is_empty());
    assert_eq!(
        skills("adviser:planner"),
        ["library.advisers.planner#skill:plan"]
    );
    assert_eq!(
        skills("loadout:reading"),
        ["market.loadouts.reading#skill:skim"]
    );

    let missing = call(&["check", &path, "--scope", "project:gamma"]).1;
    assert!(missing.unwrap_err().to_string().contains("alpha, beta"));
    for scope in ["project:", "team:alpha", "globals"] {
        assert!(call(&["check", &path, "--scope", scope]).1.is_err());
    }
}

#[test]
fn an_offline_source_without_a_cache_fails_and_a_stale_cache_does_not() {
    let (root, path) = setup();
    let offline = root.path().join("offline");
    fs::write(&offline, "").unwrap();
    let out = root.path().join("out");
    let out = out.to_str().unwrap();
    let commands: [&[&str]; 4] = [
        &["check", &path],
        &["compile", &path, "--out", out],
        &["measure", &path],
        &["what-if", &path, "Drift"],
    ];
    for args in commands {
        let error = call(args).1.unwrap_err().to_string();
        assert!(error.contains("no usable cache"), "{error}");
        assert!(error.contains("library") && !error.contains("market"));
    }
    assert!(!Path::new(out).exists());

    fs::remove_file(&offline).unwrap();
    call(&["sync", &path]).1.unwrap();
    fs::write(&offline, "").unwrap();
    call(&["what-if", &path, "Drift", "--sync"]).1.unwrap();
}

#[test]
fn a_locked_file_stops_a_rename_before_any_write() {
    let (root, path) = setup();
    let manifest = fs::read_to_string(&path).unwrap();
    let mut manifest: Value = serde_json::from_str(&manifest).unwrap();
    manifest["sources"][1]["read_only"] = json!(["own/kept.awp"]);
    fs::write(&path, manifest.to_string()).unwrap();
    let kept = "module kept\nbundle Habits { use rules.Check }\n";
    write(root.path(), "market/own/kept.awp", kept);
    let error = call(&["rename", &path, "rules.Check", "Verify", "--apply"]).1;
    let error = error.unwrap_err().to_string();
    assert!(error.contains("kept.awp is read-only"), "{error}");
    let read = |file: &str| fs::read_to_string(root.path().join(file)).unwrap();
    assert_eq!(read("market/own/rules.awp"), RULES);
    assert_eq!(read("market/own/kept.awp"), kept);
}

#[test]
fn a_shared_scope_name_needs_its_source() {
    let (root, path) = setup();
    write(
        root.path(),
        "second/projects/alpha/workflows/main.md",
        "# Other\n",
    );
    write(
        root.path(),
        "second/catalog/loadouts/reading/skills/skim/SKILL.md",
        SKIM,
    );
    write(
        root.path(),
        "second/advisers/planner/profile.yaml",
        "name: Other\n",
    );
    let manifest = fs::read_to_string(&path).unwrap();
    let mut manifest: Value = serde_json::from_str(&manifest).unwrap();
    manifest["sources"].as_array_mut().unwrap().push(json!({
        "kind": "local",
        "id": "second",
        "label": "Second",
        "path": "second",
        "layout": {
            "marketplace_root": ".",
            "projects_dir": "projects",
            "advisers_dir": "advisers",
        },
    }));
    fs::write(&path, manifest.to_string()).unwrap();
    for (scope, first) in [
        ("project:alpha", "library#project:alpha"),
        ("adviser:planner", "library#adviser:planner"),
        ("loadout:reading", "market#loadout:reading"),
    ] {
        let error = call(&["check", &path, "--scope", scope]).1.unwrap_err();
        let error = error.to_string();
        assert!(
            error.contains("ambiguous") && error.contains(first),
            "{error}"
        );
        let (kind, slug) = scope.split_once(':').unwrap();
        let second = format!("second#{kind}:{slug}");
        assert!(error.contains(&second), "{error}");
        for exact in [second.clone(), format!("{kind}:{second}")] {
            let (report, result) = printed(&["check", &path, "--json", "--scope", &exact]);
            result.unwrap();
            assert_eq!(report["stats"]["file_count"], 1, "{exact}");
        }
    }
    for scope in ["second#skill:skim", "second#project:lost"] {
        assert!(call(&["check", &path, "--scope", scope]).1.is_err());
    }
}
