use awp_core::*;
use awp_remote::*;
use awp_workspace::{LoadOptions, apply_in_memory_edit, load_federated, load_workspace};
use std::fs;
use tempfile::tempdir;

fn request() -> ExternalSkillRequest {
    ExternalSkillRequest {
        id: "sort".into(),
        name: "Sort \"items\"".into(),
        description: "Sort a list.".into(),
        reason: "Keep lists stable.".into(),
        repo_url: "https://example.org/tools.git".into(),
        revision: "v2.0".into(),
        path: "skills/sort".into(),
        compatibility: vec!["editor".into()],
        target_loadout: None,
        mode: OverlayMode::AsIs,
    }
}

#[test]
fn staged_import_preserves_unknown_json_and_preview_does_not_write() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let folder = root.join("shop/catalog/loadouts/tools/.awp");
    fs::create_dir_all(&folder).unwrap();
    let original = r#"{"schemaVersion":2,"unknown":[1,true],"assets":[]}"#;
    let catalog = root.join("shop/catalog/catalog.json");
    fs::write(&catalog, original).unwrap();
    fs::write(
        folder.join("loadout.json"),
        r#"{"loadout":{"members":[],"extra":"kept"}}"#,
    )
    .unwrap();
    let path = root.join("workspace.yaml");
    fs::write(
        &path,
        r#"version: 1
name: Example
cache_dir: cache
sources:
  - kind: local
    id: shop
    label: Shop
    path: shop
    layout: {marketplace_root: "."}
"#,
    )
    .unwrap();
    let manifest = load_manifest(&path).unwrap();
    let mut snapshot = load_federated(&load_cached_sources(&manifest).unwrap()).unwrap();
    let mut import = request();
    import.target_loadout = Some("tools".into());
    let edits = stage_external_skill(&snapshot, &import).unwrap();
    assert_eq!(edits.len(), 2);
    let mut ids = Vec::new();
    for (file, content) in edits {
        let value: serde_json::Value = serde_json::from_str(&content).unwrap();
        if file.as_str().ends_with("catalog.json") {
            assert_eq!(value["unknown"], serde_json::json!([1, true]));
        } else {
            assert_eq!(value["loadout"]["extra"], "kept");
        }
        snapshot = apply_in_memory_edit(&snapshot, &file, content);
        ids.push(file);
    }
    let asset = snapshot.catalog_add_on("skill:sort").unwrap();
    assert_eq!(asset.name, import.name);
    assert_eq!(asset.loadouts, [snapshot.loadouts[0].id.clone()]);
    assert_eq!(snapshot.stats.error_count, 0);
    assert!(stage_external_skill(&snapshot, &import).is_err());
    let preview = preview_publish(&manifest, &snapshot, &ids).unwrap();
    assert_eq!(preview.len(), 1);
    assert_eq!(fs::read_to_string(catalog).unwrap(), original);
}

#[test]
fn overlay_round_trips_and_unsafe_requests_never_produce_edits() {
    let temp = tempdir().unwrap();
    fs::write(temp.path().join("guide.awp"), "module guide\n").unwrap();
    let snapshot = load_workspace(&LoadOptions {
        root: temp.path().into(),
        vault: None,
    })
    .unwrap();
    let mut import = request();
    import.mode = OverlayMode::TenetOverlay;
    import.path = ".".into();
    let (id, body) = stage_external_skill(&snapshot, &import).unwrap().remove(0);
    let next = apply_in_memory_edit(&snapshot, &id, body);
    assert_eq!(next.stats.error_count, 0, "{:?}", next.diagnostics);
    assert_eq!(next.overlays[0].target, next.skills[0].id);
    assert_eq!(next.overlays[0].path, ".");
    assert_eq!(next.skills[0].title, import.name);
    assert!(stage_external_skill(&next, &import).is_err());
    for path in [
        "/root",
        "../sort",
        "tasks/../sort",
        "tasks/%2e%2e/x",
        "tasks\\sort",
        ".git/config",
    ] {
        assert!(
            stage_external_skill(
                &snapshot,
                &ExternalSkillRequest {
                    path: path.into(),
                    ..request()
                }
            )
            .is_err()
        );
    }
    for url in [
        "file:///tmp/x",
        "https://host/../x",
        "https://token@host/repo",
        "--upload-pack=x",
        "https://host/x\ny",
    ] {
        assert!(
            stage_external_skill(
                &snapshot,
                &ExternalSkillRequest {
                    repo_url: url.into(),
                    ..request()
                }
            )
            .is_err()
        );
    }
    for revision in ["-x", "a..b", "a\nb", "../feature", ""] {
        assert!(
            stage_external_skill(
                &snapshot,
                &ExternalSkillRequest {
                    revision: revision.into(),
                    ..request()
                }
            )
            .is_err()
        );
    }
}
