use super::*;
use serde_json::{Value, json};
use std::path::Path;

const PRESS: &str =
    "---\nnode_id: press\narea: tools\ntenets: {serves: [principle:keep]}\n---\n# Use a press\n";

fn write(root: &Path, path: &str, content: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn shop() -> (tempfile::TempDir, String) {
    let root = tempfile::tempdir().unwrap();
    for (project, rule) in [("bakery", "Bake"), ("bindery", "Sew"), ("forge", "Heat")] {
        let tenets = json!({"tenets": {
            "vision:goal": {"text": rule},
            "principle:keep": {"text": rule, "from": ["vision:goal"]},
        }});
        let path = format!("shop/projects/{project}/tenets.yaml");
        write(root.path(), &path, &tenets.to_string());
    }
    let decision = "shop/projects/bindery/decisions/press.md";
    write(root.path(), decision, PRESS);
    let catalog = json!({"assets": []}).to_string();
    write(root.path(), "shop/catalog/catalog.json", &catalog);
    let loadout = json!({"loadout": {"name": "Tools", "members": []}}).to_string();
    let path = "shop/catalog/loadouts/tools/.awp/loadout.json";
    write(root.path(), path, &loadout);
    let manifest = json!({"version": 1, "name": "Shop", "cache_dir": "cache", "sources": [{
        "kind": "local", "id": "shop", "label": "Shop", "path": "shop",
        "layout": {"projects_dir": "projects", "marketplace_root": "."},
    }]});
    write(root.path(), "sources.yaml", &manifest.to_string());
    let path = root.path().join("sources.yaml");
    (root, path.to_str().unwrap().to_owned())
}

fn parsed(args: &[&str]) -> Value {
    let (text, result) = call(args);
    result.unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn repeated_scopes_add_up_and_all_wins() {
    let (_root, path) = shop();
    let counts = |scopes: &[&str]| {
        let mut args = vec!["check", &path, "--json"];
        args.extend(scopes.iter().flat_map(|scope| ["--scope", *scope]));
        parsed(&args)["counts"].clone()
    };
    let expected = |visions, decisions| json!({"visions": visions, "decisions": decisions, "external_skills": 0});
    assert_eq!(counts(&["project:bakery"]), expected(1, 0));
    assert_eq!(
        counts(&["project:bakery", "project:bindery"]),
        expected(2, 1)
    );
    assert_eq!(counts(&["project:bakery", "all"]), expected(3, 1));
    assert_eq!(counts(&[]), expected(3, 1));
    let (text, _) = call(&["check", &path, "--scope", "project:bindery"]);
    assert!(text.ends_with("decisions: 1, visions: 1\n"), "{text}");
    let missing = ["--scope", "project:bakery", "--scope", "project:none"];
    let missing = call(&[&["check", &path], &missing[..]].concat()).1;
    assert!(missing.is_err());
}

#[test]
fn a_scoped_graph_never_leaves_an_edge_without_its_nodes() {
    let (_root, path) = shop();
    let graph = |scopes: &[&str]| parsed(&[&["graph", &path], scopes].concat());
    let whole = graph(&[]);
    let one = graph(&["--scope", "project:bindery"]);
    let ids = |graph: &Value| -> Vec<String> {
        let nodes = graph["nodes"].as_array().unwrap().iter();
        nodes
            .map(|node| node["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let kept = ids(&one);
    assert!(kept.len() < ids(&whole).len());
    assert!(kept.iter().any(|id| id.contains("decision:press")));
    assert!(!kept.iter().any(|id| id.contains("bakery")), "{kept:?}");
    let edges = one["edges"].as_array().unwrap();
    assert!(edges.iter().any(|edge| edge["kind"] == "decision_serves"));
    for edge in edges {
        for end in ["from", "to"] {
            assert!(kept.iter().any(|id| edge[end] == id.as_str()), "{edge}");
        }
    }
}

#[test]
fn an_import_shows_its_diff_and_writes_only_with_apply_and_a_message() {
    let (root, path) = shop();
    let catalog = root.path().join("shop/catalog/catalog.json");
    let loadout = root
        .path()
        .join("shop/catalog/loadouts/tools/.awp/loadout.json");
    let read = || [&catalog, &loadout].map(|file| fs::read_to_string(file).unwrap());
    let before = read();
    let mut args = vec![
        "import-external",
        &path,
        "--name",
        "Fold Paper",
        "--url",
        "https://example.org/skills",
        "--pin",
        "v3",
        "--path",
        "skills/fold",
        "--description",
        "Fold a sheet.",
        "--reason",
        "The bindery folds sheets.",
        "--loadout",
        "tools",
    ];
    let (text, result) = call(&args);
    result.unwrap();
    assert!(text.contains("skill:fold-paper"), "{text}");
    assert!(text.contains("catalog/loadouts/tools/.awp/loadout.json +"));
    assert!(text.ends_with("Add --apply to write the changes.\n"));
    assert_eq!(read(), before);

    args.push("--apply");
    let error = call(&args).1.unwrap_err().to_string();
    assert!(error.contains("--message"), "{error}");
    assert_eq!(read(), before);
    args.extend(["--message", "Add the folding skill"]);
    call(&args).1.unwrap();
    assert!(read().iter().all(|text| text.contains("skill:fold-paper")));
    let twice = call(&args).1.unwrap_err().to_string();
    assert!(twice.contains("already exists"), "{twice}");
}

#[test]
fn an_import_into_a_plain_workspace_adds_an_overlay_that_still_checks() {
    let (root, path) = workspace();
    let args = [
        "import-external",
        &path,
        "--name",
        "Fold Paper",
        "--url",
        "https://example.org/skills",
        "--pin",
        "v3",
        "--path",
        "skills/fold",
        "--description",
        "Fold a sheet.",
        "--reason",
        "The bindery folds sheets.",
        "--mode",
        "tenet-overlay",
        "--apply",
    ];
    let (text, result) = call(&args);
    result.unwrap();
    assert!(text.ends_with("Files changed: 1\n"), "{text}");
    let files = ["rules.awp", "guide.awp"];
    let files = files.map(|file| fs::read_to_string(root.path().join(file)).unwrap());
    assert!(files.concat().contains("overlay fold-paper-source"));
    let (text, result) = call(&["check", &path]);
    result.unwrap();
    assert!(text.contains("external skills: 1"), "{text}");
}
