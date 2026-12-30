use super::*;

fn shop(id: &str, files: &[(&str, &str)]) -> (tempfile::TempDir, SyncedSource) {
    let layout = SourceLayout {
        marketplace_root: Some(".".into()),
        ..SourceLayout::default()
    };
    source(
        id,
        RemoteKind::GitRepo,
        files,
        layout,
        |source_id, relative_path| SourceOrigin::GitRemote {
            source_id,
            repo_url: "https://example.invalid/shop.git".into(),
            relative_path,
            branch: "main".into(),
            read_only: false,
        },
    )
}

fn details(snapshot: &WorkspaceSnapshot) -> Vec<(&str, String)> {
    let diagnostics = snapshot.diagnostics.iter();
    diagnostics
        .map(|item| {
            assert_eq!(item.severity, DiagnosticSeverity::Warning);
            let message = awp_lang::diagnostic_message(&item.code);
            (item.span.file.as_str(), message)
        })
        .collect()
}

#[test]
fn a_profile_keeps_direct_add_ons_and_counts_shared_nested_skills_once() {
    let (_root, market) = shop(
        "market",
        &[
            (
                "catalog/policy.json",
                r#"{"profiles":[{"id":"editor","members":[
            {"kind":"addOn","ref":"skill:solo"},
            {"kind":"loadout","ref":"base"},
            {"kind":"addOn","ref":"instruction:format"}]}],
            "hostGlobalProject":{"profiles":["editor"]}}"#,
            ),
            ("catalog/fleet-hosts.json", r#"[{"id":"desk"}]"#),
            (
                "catalog/loadouts/base/.awp/loadout.json",
                r#"{"members":[
            {"kind":"loadout","ref":"reading"},
            {"kind":"loadout","ref":"writing"}]}"#,
            ),
            (
                "catalog/loadouts/writing/.awp/loadout.json",
                r#"{"members":[
            {"kind":"loadout","ref":"reading"}]}"#,
            ),
            (
                "catalog/loadouts/reading/skills/skim/SKILL.md",
                "---\nname: skim\ndescription: Skim.\n---\nRead.\n",
            ),
            (
                "catalog/loadouts/writing/skills/trim/SKILL.md",
                "---\nname: trim\ndescription: Trim.\n---\nCut.\n",
            ),
        ],
    );
    let snapshot = load_federated(&[market]).unwrap();
    let report = measure(&snapshot);
    assert_eq!(report.profiles.len(), 2);
    let total: usize = report.skills.iter().map(|s| s.budget.trigger_tokens).sum();
    assert!(total > 0);
    for profile in report.profiles {
        assert_eq!(profile.add_ons, ["skill:solo", "instruction:format"]);
        assert_eq!(profile.always_on_tokens, total);
    }
}

#[test]
fn a_loadout_manifest_adds_nested_loadouts_and_mounted_skills() {
    let skim = "---\nname: skim\ndescription: Skim.\n---\nRead.\n";
    let trim = "---\nname: trim\ndescription: Trim.\n---\nCut.\n";
    let base = r#"{"schemaVersion": 2, "extra": true, "loadout": {"id": "base", "name": "Base",
        "description": "All.", "docSections": [], "members": [
        {"ref": "reading", "kind": "loadout", "note": 1},
        {"ref": "lost", "kind": "loadout"},
        {"ref": "skill:page-trimmer", "kind": "addOn"},
        {"ref": "skill:skim", "kind": "addOn"},
        {"ref": "skill:elsewhere", "kind": "addOn"},
        {"ref": "hook:notify", "kind": "addOn", "overrides": {"state": "disabled"}},
        {"ref": "hook:notify", "kind": "addOn"}]}}"#;
    let (_root, market) = shop(
        "market",
        &[
            ("catalog/loadouts/base/.awp/loadout.json", base),
            ("catalog/loadouts/reading/skills/skim/SKILL.md", skim),
            ("catalog/loadouts/writing/skills/trim/SKILL.md", trim),
            (
                "catalog/catalog.json",
                r#"{"assets": [
                {"id": "skill:page-trimmer", "kind": "skill", "installName": "trim", "name": "Page trimmer"},
                {"id": "skill:skim", "kind": "skill", "installName": "other", "source": {"type": "local", "path": "catalog/loadouts/reading/skills/skim"}}]}"#,
            ),
        ],
    );
    let snapshot = load_federated(&[market]).unwrap();
    let loadout = &snapshot.loadouts[0];
    assert_eq!(slugs(&loadout.nested_loadouts), ["reading", "lost"]);
    assert_eq!(slugs(&loadout.skills), ["trim", "skim"]);
    assert_eq!(
        loadout.add_ons,
        [
            "skill:page-trimmer",
            "skill:skim",
            "skill:elsewhere",
            "hook:notify"
        ]
    );
    let manifest = "market/catalog/loadouts/base/.awp/loadout.json";
    assert_eq!(loadout.span.file.as_str(), manifest);
    let [(file, message)] = &details(&snapshot)[..] else {
        panic!("{:#?}", snapshot.diagnostics);
    };
    assert!(*file == manifest && message.contains("lost"), "{message}");
    let reading = loadout.nested_loadouts[0].clone().into();
    assert_eq!(find_references(&snapshot, &reading, false).len(), 1);
    let skill = loadout.skills[0].clone().into();
    let cited = &find_references(&snapshot, &skill, false)[0];
    assert_eq!(
        &base[cited.start_byte..cited.end_byte],
        "page-trimmer",
        "{cited:?}"
    );
    assert!(
        snapshot
            .compiled_skill_in_loadout(&loadout.skills[0], &loadout.id)
            .is_some()
    );
    assert_eq!(reanalyze(&snapshot), snapshot);
}

#[test]
fn nested_loadout_cycles_end_with_one_warning_each() {
    let member = |name: &str| {
        format!(r#"{{"loadout": {{"members": [{{"ref": "{name}", "kind": "loadout"}}]}}}}"#)
    };
    let (to_b, to_c, to_a, to_self) = (member("b"), member("c"), member("a"), member("own"));
    let (_root, market) = shop(
        "market",
        &[
            ("catalog/loadouts/a/.awp/loadout.json", &to_b),
            ("catalog/loadouts/b/.awp/loadout.json", &to_c),
            ("catalog/loadouts/c/.awp/loadout.json", &to_a),
            ("catalog/loadouts/own/.awp/loadout.json", &to_self),
            ("catalog/loadouts/start/.awp/loadout.json", &to_a),
        ],
    );
    let snapshot = load_federated(&[market]).unwrap();
    let cycles: Vec<_> = snapshot
        .diagnostics
        .iter()
        .map(|item| match &item.code {
            DiagnosticCode::CycleDetected { symbols } => symbols.join(" "),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(cycles, ["a b c a", "own own"]);
    assert_eq!(snapshot.stats.error_count, 0);
    assert_eq!(slugs(&snapshot.loadouts[2].nested_loadouts), ["a"]);
}

#[test]
fn an_unqualified_name_in_two_sources_is_never_guessed() {
    let skim = "---\nname: skim\ndescription: Skim.\n---\nRead.\n";
    let skill = ("catalog/loadouts/reading/skills/skim/SKILL.md", skim);
    let own = r#"{"loadout": {"members": [{"ref": "reading", "kind": "loadout"}, {"ref": "skill:skim", "kind": "addOn"}]}}"#;
    let seats = r#"{"advisers": [{"id": "planner", "loadouts": ["north#loadout:reading"]}]}"#;
    let (_north_root, north) = shop(
        "north",
        &[skill, ("catalog/loadouts/near/.awp/loadout.json", own)],
    );
    let (_south_root, south) = shop("south", &[skill]);
    let (_seat_root, seat) = shop("seats", &[("catalog/advisers.json", seats)]);
    let project = r#"{"members": [{"ref": "reading", "kind": "loadout"}, {"ref": "south#loadout:reading", "kind": "loadout"}]}"#;
    let team = |id: &str| {
        let files = [
            ("projects/alpha/marketplace.json", project),
            ("advisers/planner/profile.yaml", "name: Planner\n"),
        ];
        source(
            id,
            RemoteKind::Local,
            &files,
            library_layout(),
            |source_id, relative_path| SourceOrigin::LocalManaged {
                source_id,
                relative_path,
                read_only: false,
            },
        )
    };
    let (_east_root, east) = team("east");
    let (_west_root, west) = team("west");
    let snapshot = load_federated(&[north, south, seat, east, west]).unwrap();

    let near = &snapshot.loadouts[0];
    assert_eq!(near.nested_loadouts[0].as_str(), "north#loadout:reading");
    assert_eq!(near.skills[0].as_str(), "north.loadouts.reading#skill:skim");
    for project in &snapshot.projects {
        let bound: Vec<_> = project
            .bound_loadouts
            .iter()
            .map(|id| id.as_str())
            .collect();
        assert_eq!(bound, ["south#loadout:reading"]);
    }
    assert_eq!(snapshot.advisers.len(), 2);
    assert!(
        snapshot
            .advisers
            .iter()
            .all(|item| item.loadouts.is_empty())
    );
    let details = details(&snapshot);
    let files: Vec<_> = details.iter().map(|(file, _)| *file).collect();
    assert_eq!(
        files,
        [
            "east/projects/alpha/marketplace.json",
            "seats/catalog/advisers.json",
            "west/projects/alpha/marketplace.json",
        ]
    );
    assert!(
        details[0]
            .1
            .contains("north#loadout:reading, south#loadout:reading")
    );
    assert!(
        details[1]
            .1
            .contains("east#adviser:planner, west#adviser:planner")
    );
}
