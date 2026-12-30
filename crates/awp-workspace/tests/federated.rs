mod support;

use awp_core::*;
use awp_workspace::*;
use std::{collections::BTreeMap, fs};
use support::*;

fn slugs<T: ToString>(ids: &[T]) -> Vec<String> {
    let slug = |id: String| id.rsplit(':').next().unwrap().to_owned();
    ids.iter().map(|id| slug(id.to_string())).collect()
}

fn avoided<'a>(snapshot: &'a WorkspaceSnapshot, file: &str) -> Vec<&'a str> {
    snapshot
        .diagnostics_for_file(&FileId::new(file))
        .filter_map(|item| match &item.code {
            DiagnosticCode::GlossaryAvoidTerm { avoided, .. } => Some(avoided.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn every_entity_links_across_sources() {
    let (_roots, snapshot) = federation();
    assert_eq!(snapshot.stats.error_count, 0, "{:#?}", snapshot.diagnostics);
    assert_eq!(snapshot.premises.len(), 2);
    assert_eq!(snapshot.principles.len(), 3);
    assert_eq!((snapshot.terms.len(), snapshot.guards.len()), (3, 1));
    assert_eq!(snapshot.guards[0].serves.len(), 1);
    assert_eq!(
        snapshot
            .principles
            .iter()
            .filter(|p| p.from.len() == 1)
            .count(),
        3
    );

    let [alpha, beta, empty] = snapshot.projects.as_slice() else {
        panic!("{:#?}", snapshot.projects);
    };
    assert_eq!(
        (alpha.name.as_str(), beta.name.as_str()),
        ("Alpha Garden", "Beta Mill")
    );
    assert_eq!(
        alpha.dispatcher.as_deref(),
        Some("projects/alpha/workflows/main.md")
    );
    assert_eq!(alpha.bound_profiles, ["steady"]);
    assert_eq!(slugs(&alpha.bound_loadouts), ["reading", "lost"]);
    assert!(snapshot.loadout(&alpha.bound_loadouts[0]).is_some());
    assert!(snapshot.loadout(&beta.bound_loadouts[0]).is_some());
    assert_eq!(alpha.workflow_files.len(), 1);
    assert!(alpha.has_tenets && alpha.has_glossary && alpha.has_guards && alpha.has_budgets);
    assert!(beta.has_tenets && !beta.has_guards);
    assert!(!empty.has_tenets && empty.workflow_files.is_empty());
    let unresolved: Vec<_> = snapshot
        .diagnostics
        .iter()
        .filter(|item| matches!(item.code, DiagnosticCode::UnresolvedSymbol { .. }))
        .map(|item| (item.severity, item.span.file.as_str()))
        .collect();
    let manifest = "library/projects/alpha/marketplace.json";
    assert_eq!(unresolved, [(DiagnosticSeverity::Warning, manifest)]);

    let [checker, planner, scout] = snapshot.advisers.as_slice() else {
        panic!("{:#?}", snapshot.advisers);
    };
    assert_eq!(
        (checker.slug.as_str(), checker.name.as_str()),
        ("checker", "Checker")
    );
    assert_eq!(
        (planner.name.as_str(), planner.remit.as_str()),
        ("Day Planner", "Own the day.")
    );
    assert_eq!(planner.adapters, ["chat"]);
    assert_eq!(planner.watches, ["standing"]);
    assert_eq!(planner.workflows, ["daily-plan", "review"]);
    assert!(
        snapshot
            .document(planner.soul_file.as_ref().unwrap())
            .is_some()
    );
    assert_eq!(slugs(&planner.loadouts), ["reading", "writing"]);
    assert!(checker.loadouts.is_empty());
    assert_eq!(scout.id.as_str(), "market#adviser:scout");
    assert_eq!(slugs(&scout.loadouts), ["reading"]);
    assert_ne!(planner.skills, checker.skills);
    let plan = snapshot.skill(&planner.skills[0]).unwrap();
    assert_eq!(
        (plan.trigger.as_str(), plan.title.as_str()),
        ("Plan a day.", "Plan")
    );

    let skills: Vec<_> = snapshot.loadouts.iter().map(|l| slugs(&l.skills)).collect();
    assert_eq!(skills, [vec!["skim"], vec!["draft", "trim"]]);
    assert_eq!(snapshot.skills.len(), 5);
    let profiles: Vec<_> = snapshot
        .profiles
        .iter()
        .map(|p| {
            (
                p.symbol.as_str(),
                p.harnesses.len(),
                slugs(&p.loadouts).join(" "),
            )
        })
        .collect();
    assert_eq!(
        profiles,
        [
            ("steady", 0, "writing".to_owned()),
            ("desk", 2, "writing reading".to_owned()),
            ("shelf", 0, "writing".to_owned()),
        ]
    );
}

#[test]
fn documents_and_symbols_keep_their_scope_and_origin() {
    let (_roots, snapshot) = federation();
    let mut kinds = BTreeMap::new();
    for document in &snapshot.documents {
        assert!(document.token_count > 0);
        let file = snapshot.file(&document.id).unwrap();
        assert_eq!(file.scope, document.scope);
        *kinds.entry(format!("{:?}", document.kind)).or_insert(0) += 1;
    }
    let expected = [
        ("Budget", 2),
        ("CatalogManifest", 4),
        ("PatchSeries", 1),
        ("Rubric", 1),
        ("SkillMarkdown", 5),
        ("Soul", 2),
        ("StandingRule", 1),
        ("WorkflowDoc", 4),
    ];
    assert_eq!(
        kinds,
        expected
            .map(|(kind, count)| (kind.to_owned(), count))
            .into()
    );
    let title = |id: &str| snapshot.document(&FileId::new(id)).unwrap().title.as_str();
    assert_eq!(
        title("market/catalog/loadouts/reading/patches/index.json"),
        "reader (2 patches)"
    );
    assert_eq!(title("library/standing/tone.md"), "Tone");
    assert_eq!(title("library/shared/rubric.yaml"), "Clarity");

    let file = snapshot
        .file(&FileId::new("library/projects/alpha/glossary.yaml"))
        .unwrap();
    assert_eq!(
        file.scope,
        Scope::Project(ProjectId::new("library#project:alpha"))
    );
    let SourceOrigin::SilverBullet {
        space, revision, ..
    } = &file.origin
    else {
        panic!("{:?}", file.origin);
    };
    assert_eq!(space, "Shared");
    assert_eq!(
        revision.as_deref(),
        Some("rev projects/alpha/glossary.yaml")
    );
    assert_eq!(snapshot.remote_sources.len(), 2);
    assert_eq!(snapshot.root_path, None);
    let scout = AdviserId::new("market#adviser:scout");
    let scope = &snapshot.symbol(&scout.clone().into()).unwrap().scope;
    assert_eq!(scope, &Scope::Adviser(scout));

    let reading = snapshot.loadouts[0].id.clone().into();
    let cited = find_references(&snapshot, &reading, false);
    let text = |span: &Span| {
        let file = snapshot.file(&span.file).unwrap();
        file.content[span.start_byte..span.end_byte].to_owned()
    };
    assert_eq!(cited.len(), 4);
    assert!(cited.iter().all(|span| text(span) == "reading"));
    let first = &cited[0];
    let hovered = hover(&snapshot, &first.file, first.start_line, first.start_col).unwrap();
    assert_eq!(hovered.id, reading);
}

#[test]
fn a_project_glossary_warns_only_in_its_project() {
    let (_roots, snapshot) = federation();
    let alpha = avoided(&snapshot, "library/projects/alpha/tenets.yaml");
    let beta = avoided(&snapshot, "library/projects/beta/tenets.yaml");
    assert_eq!(alpha, ["planter", "memo"]);
    assert_eq!(beta, ["hopper", "memo"]);
    assert_eq!(
        avoided(&snapshot, "library/shared/tenets/core.yaml"),
        ["memo"]
    );
}

#[test]
fn remote_edits_update_the_analysis_and_are_never_saved_here() {
    let (roots, snapshot) = federation();
    assert_eq!(reanalyze(&snapshot), snapshot);
    let glossary = FileId::new("library/projects/alpha/glossary.yaml");
    let text = &snapshot.file(&glossary).unwrap().content;
    let edited = apply_in_memory_edit(&snapshot, &glossary, text.replace("planter", "hopper"));
    let tenets = "library/projects/alpha/tenets.yaml";
    assert_eq!(avoided(&edited, tenets), ["hopper", "memo"]);
    let before = snapshot.file(&glossary).unwrap();
    let after = edited.file(&glossary).unwrap();
    assert_eq!(
        (&after.origin, &after.scope),
        (&before.origin, &before.scope)
    );
    assert_eq!(
        (&after.path, after.version),
        (&before.path, before.version + 1)
    );
    assert_eq!(edited.remote_sources, snapshot.remote_sources);
    assert_eq!(edited.projects.len(), 3);

    let skill = FileId::new("market/catalog/loadouts/reading/skills/skim/SKILL.md");
    let longer = "---\nname: skim\ndescription: Skim a memo.\n---\nRead every heading and each first line.\n";
    let edited = apply_in_memory_edit(&edited, &skill, longer.into());
    let id = &edited.loadouts[0].skills[0];
    let budget = |snapshot: &WorkspaceSnapshot| snapshot.compiled_skill(id).unwrap().budget;
    assert!(budget(&edited).body_tokens > budget(&snapshot).body_tokens);
    assert_eq!(avoided(&edited, skill.as_str()), ["memo"]);
    let tokens = |snapshot: &WorkspaceSnapshot| snapshot.document(&skill).unwrap().token_count;
    assert!(tokens(&edited) > tokens(&snapshot));

    let warning = edited
        .diagnostics_for_file(&skill)
        .find(|item| item.quick_fix.is_some())
        .unwrap();
    let fixed = apply_quick_fix(&edited, warning).unwrap();
    assert!(avoided(&fixed, skill.as_str()).is_empty());

    let tone = FileId::new("library/standing/tone.md");
    let refused = apply_in_memory_edit(&snapshot, &tone, "Shout.".into());
    assert_eq!(refused, snapshot);
    let [library, market] = roots;
    for (id, mirror) in [(&glossary, &library), (&skill, &market)] {
        let mut nested = edited.clone();
        let root = fs::canonicalize(mirror.path()).unwrap();
        nested.root_path = Some(root.to_str().unwrap().to_owned());
        assert!(save_files(&edited, std::slice::from_ref(id)).is_err());
        assert!(save_files(&nested, std::slice::from_ref(id)).is_err());
    }
    let disk = library.path().join("projects/alpha/glossary.yaml");
    assert_eq!(fs::read_to_string(disk).unwrap(), before.content);
}

#[test]
fn a_local_workspace_compiles_beside_remote_sources() {
    let (_library_root, library) = library();
    let (_market_root, market) = market();
    let layout = SourceLayout {
        awp_roots: vec![".".into()],
        ..SourceLayout::default()
    };
    let rules = "module local\nskill Plan : reference { trigger \"Plan.\" body \"Do it.\" attach \"data/table.md\" }\n";
    let files = [("rules.awp", rules), ("data/table.md", "abc")];
    let (local_root, local) = source("desk", RemoteKind::Local, &files, layout, |_, _| {
        SourceOrigin::Local
    });
    let snapshot = load_federated(&[library, local, market]).unwrap();
    assert_eq!(snapshot.stats.error_count, 0, "{:#?}", snapshot.diagnostics);
    let out = tempfile::tempdir().unwrap();
    let report = compile_to_dir(&snapshot, out.path()).unwrap();
    assert_eq!(report.written.len(), 3);
    assert!(out.path().join("plan/SKILL.md").is_file());
    assert!(check_drift(&snapshot, out.path()).unwrap().is_clean());

    let fresh = FileId::new("desk/more/new.awp");
    let added = apply_in_memory_edit(&snapshot, &fresh, "module more\n".into());
    save_files(&added, std::slice::from_ref(&fresh)).unwrap();
    assert!(local_root.path().join("more/new.awp").is_file());
    let stray = FileId::new("library/new.awp");
    assert_eq!(
        apply_in_memory_edit(&snapshot, &stray, "module x\n".into()),
        snapshot
    );
}

#[test]
fn one_local_source_keeps_plain_paths_and_unusual_folders_stay_distinct() {
    let files = [
        ("projects/a-b/tenets.yaml", "tenets: {}\n"),
        ("projects/a_b/tenets.yaml", "tenets: {}\n"),
        ("projects/a_b/marketplace.json", "{\"project\": "),
        ("projects/a_b/specs/tenets.yaml", "tenets: [unclosed"),
    ];
    let (root, local) = source(
        "desk",
        RemoteKind::Local,
        &files,
        library_layout(),
        |_, _| SourceOrigin::Local,
    );
    let mut missing = local.clone();
    missing.root = root.path().join("absent");
    assert!(load_federated(std::slice::from_ref(&missing)).is_err());
    assert!(load_federated(&[local.clone(), local.clone()]).is_err());
    let snapshot = load_federated(&[local]).unwrap();
    let ids: Vec<_> = snapshot.files.iter().map(|file| file.id.as_str()).collect();
    assert_eq!(ids, [files[0].0, files[2].0, files[1].0]);
    let projects: Vec<_> = snapshot.projects.iter().map(|p| p.slug.as_str()).collect();
    assert_eq!(projects, ["a-b", "a_b"]);
    assert_ne!(snapshot.projects[0].id, snapshot.projects[1].id);
    assert_eq!(snapshot.stats.error_count, 1);
    assert_eq!(snapshot.diagnostics[0].span.file.as_str(), files[2].0);

    missing.id = SourceId::new("away");
    missing.kind = RemoteKind::SilverBullet;
    missing.status.state = SyncState::Offline {
        detail: "No network".into(),
    };
    let offline = load_federated(&[missing]).unwrap();
    assert!(offline.files.is_empty());
    assert_eq!(offline.remote_sources.len(), 1);
}

fn desk(files: &[(&str, &str)]) -> (tempfile::TempDir, SyncedSource) {
    let layout = SourceLayout {
        awp_roots: vec![".".into()],
        ..SourceLayout::default()
    };
    source(
        "desk",
        RemoteKind::Local,
        files,
        layout,
        |source_id, relative_path| SourceOrigin::LocalManaged {
            source_id,
            read_only: relative_path.starts_with("locked/"),
            relative_path,
        },
    )
}

#[test]
fn a_locked_local_file_refuses_every_write() {
    let base = "module base\npremise Drift \"Notes go stale.\" { when_false \"Never.\" }\n";
    let uses = "module uses\nprinciple Check from base.Drift { rule \"Check.\" }\n";
    let files = [("open/base.awp", base), ("locked/uses.awp", uses)];
    let (root, local) = desk(&files);
    let snapshot = load_federated(std::slice::from_ref(&local)).unwrap();
    assert_eq!(snapshot.stats.error_count, 0, "{:#?}", snapshot.diagnostics);
    let locked = FileId::new("locked/uses.awp");
    let origin = &snapshot.file(&locked).unwrap().origin;
    assert_eq!(origin, &local.file_origins["locked/uses.awp"]);

    let same = apply_in_memory_edit(&snapshot, &locked, "module x\n".into());
    assert_eq!(same, snapshot);
    assert!(save_files(&snapshot, std::slice::from_ref(&locked)).is_err());
    let id = PremiseId::new("base#premise:drift").into();
    let error = plan_rename(&snapshot, &id, "Fade").unwrap_err().to_string();
    assert!(error.contains("locked/uses.awp"), "{error}");
    for path in ["locked/new.awp", "locked/deep/new.awp"] {
        let same = apply_in_memory_edit(&snapshot, &FileId::new(path), "module x\n".into());
        assert_eq!(same, snapshot, "{path}");
    }

    fs::write(root.path().join("open/unread.awp"), "module unread\n").unwrap();
    let unread = FileId::new("open/unread.awp");
    let same = apply_in_memory_edit(&snapshot, &unread, "module x\n".into());
    assert_eq!(same, snapshot);

    let fresh = FileId::new("open/new.awp");
    let added = apply_in_memory_edit(&snapshot, &fresh, "module fresh\n".into());
    save_files(&added, std::slice::from_ref(&fresh)).unwrap();
    assert!(root.path().join("open/new.awp").is_file());
    let disk = fs::read_to_string(root.path().join("locked/uses.awp"));
    assert_eq!(disk.unwrap(), uses);
}

#[test]
fn a_file_saves_into_its_own_local_source() {
    let (first_root, first) = desk(&[("open/a.awp", "module a\n")]);
    let (second_root, mut second) = desk(&[("open/b.awp", "module b\n")]);
    second.id = SourceId::new("shelf");
    second.status.id = second.id.clone();
    second.file_origins = [(
        "open/b.awp".to_owned(),
        SourceOrigin::LocalManaged {
            source_id: second.id.clone(),
            relative_path: "open/b.awp".into(),
            read_only: false,
        },
    )]
    .into();
    let snapshot = load_federated(&[first, second]).unwrap();
    let file = FileId::new("shelf/open/b.awp");
    let mut edited = apply_in_memory_edit(&snapshot, &file, "module b2\n".into());
    save_files(&edited, std::slice::from_ref(&file)).unwrap();
    let saved = fs::read_to_string(second_root.path().join("open/b.awp"));
    assert_eq!(saved.unwrap(), "module b2\n");
    assert!(!first_root.path().join("open/b.awp").exists());

    let source = edited.files.iter_mut().find(|source| source.id == file);
    source.unwrap().path = first_root
        .path()
        .join("open/a.awp")
        .to_str()
        .unwrap()
        .into();
    assert!(save_files(&edited, &[file]).is_err());
}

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
