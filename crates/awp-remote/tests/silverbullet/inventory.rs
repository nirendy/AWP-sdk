use super::*;

#[test]
fn inventory_checks_the_root_and_patterns_before_reading_any_listed_path() {
    let (tmp, mut manifest, tools) = setup();
    let state = tmp.path().join("state");
    fs::write(
        &state,
        r#"{
        "work/my-file.md":["allowed",1,"a"],
        "work/alpha/.awp/loadout.json":["{}",1,"b"],
        "work/tenets.yml":["tenets",1,"c"],
        "work/alpha/profile.yml":["profile",1,"d"],
        "work/site/mirror/piece/tenets.yaml":["skip",1,"f"],
        "work/site/sessions/guards.yaml":["skip",1,"g"],
        "work/site/journal/tenets.yml":["skip",1,"h"],
        "work/site/node_modules/piece/tenets.yml":["skip",1,"i"],
        "work/secret.txt":["never read",1,"e"]
    }"#,
    )
    .unwrap();
    let source = sync_manifest_with_tools(&manifest, &tools)
        .unwrap()
        .remove(0);
    let calls = log(&tmp);
    assert_eq!(source.file_origins.len(), 4, "{calls}");
    assert!(!calls.contains("secret.txt"));
    assert!(source.file_origins.contains_key("work/my-file.md"));
    for invalid in ["work/-rf", "work/-flag/tenets.yml", "work2/tenets.yml"] {
        fs::write(
            &state,
            serde_json::json!({(invalid):["bad",2,"r2"]}).to_string(),
        )
        .unwrap();
        let offline = sync_manifest_with_tools(&manifest, &tools)
            .unwrap()
            .remove(0);
        assert!(
            matches!(offline.status.state, SyncState::Offline { .. }),
            "{invalid}"
        );
        assert!(!log(&tmp).contains("\"read\""));
    }
    if let RemoteSourceSpec::SilverBullet { layout, .. } = &mut manifest.sources[0] {
        *layout = awp_core::SourceLayout::default();
    }
    assert!(sync_manifest_with_tools(&manifest, &tools).is_err());
    assert!(log(&tmp).is_empty());
}

#[test]
fn a_failure_while_staging_a_generation_does_not_change_any_cached_file_or_revision() {
    let (tmp, manifest, tools) = setup();
    let source = sync_manifest_with_tools(&manifest, &tools)
        .unwrap()
        .remove(0);
    fs::write(
        tmp.path().join("state"),
        r#"{
        "work/a.md":["new",3,"changed"],
        "work/z.md":["first",4,"file"],
        "work/z.md/inside.md":["second",5,"conflict"]
    }"#,
    )
    .unwrap();
    let offline = sync_manifest_with_tools(&manifest, &tools)
        .unwrap()
        .remove(0);
    assert!(matches!(offline.status.state, SyncState::Offline { .. }));
    let cached = load_cached_sources(&manifest).unwrap().remove(0);
    assert_eq!(cached, source);
    assert_eq!(
        fs::read_to_string(cached.root.join("work/a.md")).unwrap(),
        "old"
    );
    assert!(!cached.root.join("work/z.md").exists());
}

#[test]
fn exclusions_start_below_the_configured_root_and_project_name() {
    for (dir, project) in [("sessions/work", "plot"), ("work", "journal")] {
        let (tmp, mut manifest, tools) = setup();
        let RemoteSourceSpec::SilverBullet { layout, .. } = &mut manifest.sources[0] else {
            unreachable!()
        };
        layout.projects_dir = Some(dir.into());
        layout.standing_dirs = vec![dir.into()];
        let keep = format!("{dir}/{project}/overview.md");
        let skip = format!("{dir}/{project}/sessions/private.md");
        fs::write(
            tmp.path().join("state"),
            serde_json::json!({
                (&keep): ["allowed",1,"a"], (skip): ["skip",1,"b"]
            })
            .to_string(),
        )
        .unwrap();
        let source = sync_manifest_with_tools(&manifest, &tools)
            .unwrap()
            .remove(0);
        assert_eq!(source.file_origins.len(), 1, "{dir} {project}");
        assert!(source.file_origins.contains_key(&keep));
        assert!(!log(&tmp).contains("private.md"));
    }
}
