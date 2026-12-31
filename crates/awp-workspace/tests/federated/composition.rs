use super::*;
use std::path::Path;
use tempfile::TempDir;

fn write(root: &Path, path: &str, content: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn load(files: &[(&str, &str)]) -> WorkspaceSnapshot {
    let root = tempfile::tempdir().unwrap();
    for (path, content) in files {
        write(root.path(), path, content);
    }
    load_workspace(&LoadOptions {
        root: root.path().to_owned(),
        vault: None,
    })
    .unwrap()
}

fn catalog(files: &[(&str, &str)]) -> (TempDir, WorkspaceSnapshot) {
    let layout = SourceLayout {
        marketplace_root: Some(".".into()),
        ..SourceLayout::default()
    };
    let origin = |source_id, relative_path| SourceOrigin::GitRemote {
        source_id,
        repo_url: "https://example.invalid/market.git".into(),
        relative_path,
        branch: "main".into(),
        read_only: false,
    };
    let (root, source) = source("market", RemoteKind::GitRepo, files, layout, origin);
    (root, load_federated(&[source]).unwrap())
}

fn deliver(snapshot: &WorkspaceSnapshot, receiver: &str) -> DeliveryReport {
    let receiver = delivery_receiver(snapshot, receiver).unwrap();
    resolve_delivery(snapshot, &receiver, None).unwrap()
}

fn paths(report: &DeliveryReport, id: &str) -> Vec<String> {
    let item = report.items.iter().find(|item| item.id == id);
    let paths = item.map(|item| item.paths.iter().map(|path| path.join(" > ")));
    paths.into_iter().flatten().collect()
}

fn excluded(report: &DeliveryReport) -> Vec<(&str, &str)> {
    let mut items: Vec<_> = report
        .excluded
        .iter()
        .map(|item| (item.id.as_str(), item.excluded_by.as_str()))
        .collect();
    items.sort_unstable();
    items
}

fn messages(snapshot: &WorkspaceSnapshot) -> Vec<(&str, String)> {
    let diagnostics = snapshot.diagnostics.iter();
    diagnostics
        .map(|item| {
            let text = awp_lang::diagnostic_message(&item.code);
            (item.span.file.as_str(), text)
        })
        .collect()
}

const DESK: &str = r#"module desk
skill A : prompt { trigger "A" body "A" }
skill B : prompt { trigger "B" body "B" }
loadout Base { include A, B }
loadout Child { extends Base exclude B }
profile Day { harness "one" include Base }
profile Night { extends Day exclude B }
"#;

#[test]
fn delivery_paths_show_the_base_and_every_exclusion() {
    let snapshot = load(&[("desk.awp", DESK)]);
    assert_eq!(messages(&snapshot), []);
    let [a, b] = ["desk#skill:a", "desk#skill:b"];
    let [base, child] = ["desk#loadout:base", "desk#loadout:child"];

    let report = deliver(&snapshot, child);
    assert_eq!(paths(&report, a), [format!("{child} > {base} > {a}")]);
    assert_eq!(excluded(&report), [(b, child)]);

    let [day, night] = ["desk#profile:day", "desk#profile:night"];
    let report = deliver(&snapshot, night);
    assert_eq!(
        paths(&report, a)[0],
        format!("{night} > {day} > {base} > {a}")
    );
    assert_eq!(paths(&report, b), [""; 0]);
    assert_eq!(excluded(&report), [(b, night)]);
    assert_eq!(deliver(&snapshot, day).excluded, []);
}

#[test]
fn reloading_keeps_composition_stable() {
    let snapshot = load(&[("desk.awp", DESK)]);
    let again = reanalyze(&snapshot);
    assert_eq!(snapshot.loadouts, again.loadouts);
    assert_eq!(snapshot.profiles, again.profiles);
    let (_root, snapshot) = catalog(&CATALOG);
    let again = reanalyze(&snapshot);
    assert_eq!(snapshot.loadouts, again.loadouts);
    assert_eq!(snapshot.profiles, again.profiles);
    assert_eq!(snapshot.catalog_add_ons, again.catalog_add_ons);
}

const CATALOG: [(&str, &str); 8] = [
    (
        "catalog/catalog.json",
        r#"{"assets": [{"id": "skill:skim", "kind": "skill"}, {"id": "tool:pen", "kind": "mcp"}, {"id": "tool:ink", "kind": "mcp"}]}"#,
    ),
    (
        "catalog/loadouts/reading/.awp/loadout.json",
        r#"{"loadout": {"members": [{"ref": "skill:skim", "kind": "addOn"}, {"ref": "tool:pen", "kind": "addOn"}]}}"#,
    ),
    (
        "catalog/loadouts/reading/skills/skim/SKILL.md",
        "---\nname: skim\ndescription: Skim a page.\n---\nRead the headings.\n",
    ),
    (
        "catalog/loadouts/writing/.awp/loadout.json",
        r#"{"loadout": {"extends": "reading", "exclude": ["skill:skim"], "members": [{"ref": "tool:ink", "kind": "addOn"}]}}"#,
    ),
    (
        "catalog/loadouts/lost/.awp/loadout.json",
        r#"{"loadout": {"extends": "gone", "members": []}}"#,
    ),
    (
        "catalog/policy.json",
        r#"{"profiles": [{"id": "plain", "harnesses": ["one"], "members": [{"ref": "reading", "kind": "loadout"}, {"ref": "tool:pen", "kind": "addOn"}]}, {"id": "slim", "extends": "plain", "exclude": ["tool:pen"], "members": [{"ref": "writing", "kind": "loadout"}]}], "hostGlobalProject": {"profiles": ["slim"], "hosts": {"desk": {"exclude": ["loadout:reading"], "members": []}}}}"#,
    ),
    (
        "catalog/loadouts/outer/.awp/loadout.json",
        r#"{"loadout": {"exclude": ["tool:pen"], "members": [{"ref": "writing", "kind": "loadout"}]}}"#,
    ),
    (
        "catalog/fleet-hosts.json",
        r#"[{"id": "desk", "harnesses": ["one"]}]"#,
    ),
];

#[test]
fn catalog_loadouts_and_profiles_extend_and_exclude() {
    let (_root, snapshot) = catalog(&CATALOG);
    let unresolved: Vec<_> = messages(&snapshot);
    let file = "market/catalog/loadouts/lost/.awp/loadout.json";
    assert_eq!(unresolved, [(file, "No declaration for gone".into())]);

    let writing = LoadoutId::new("market#loadout:writing");
    let loadout = snapshot.loadout(&writing).unwrap();
    assert_eq!(loadout.add_ons, ["tool:pen", "tool:ink"]);
    assert!(loadout.skills.is_empty(), "{:?}", loadout.skills);
    let pen = snapshot.catalog_add_on("tool:pen").unwrap();
    assert!(pen.loadouts.contains(&writing));
    let report = deliver(&snapshot, writing.as_str());
    let reading = "market#loadout:reading";
    assert_eq!(
        paths(&report, "tool:pen"),
        [format!("{writing} > {reading} > tool:pen")]
    );
    assert!(excluded(&report).contains(&("skill:skim", writing.as_str())));

    let outer = "market#loadout:outer";
    let report = deliver(&snapshot, outer);
    assert_eq!(paths(&report, "tool:pen"), [""; 0]);
    assert_eq!(
        paths(&report, "tool:ink"),
        [format!("{outer} > {writing} > tool:ink")]
    );
    assert!(excluded(&report).contains(&("tool:pen", outer)));

    let slim = snapshot.profile(&ProfileId::new("market#profile:slim"));
    let slim = slim.unwrap();
    assert_eq!(slim.harnesses, ["one"]);
    assert_eq!(slim.loadouts.len(), 2);
    let report = deliver(&snapshot, slim.id.as_str());
    assert_eq!(paths(&report, "tool:pen"), [""; 0]);
    assert_eq!(paths(&report, "tool:ink").len(), 1);

    let desk = snapshot.profiles.iter().find(|item| item.symbol == "desk");
    let desk = desk.unwrap();
    assert_eq!(desk.loadouts, [writing]);
    assert!(desk.exclude.contains(&"tool:pen".to_owned()));
}

const BASE: &str = "rules:\n  - {id: one, description: One, status: accepted, tenets: [Check, Lost]}\n  - {id: two, description: Two, status: accepted}\n  - {id: three, description: Three, status: accepted}\n";
const WORDS: &str = "module words\npremise Drift \"Notes go stale.\" { status accepted when_false \"Notes never change.\" }\nprinciple Check from Drift { status accepted rule \"Check the notes.\" }\nloadout Desk { policies: [mine] }\n";

#[test]
fn policies_inherit_change_and_exclude_rules_with_provenance() {
    let folder = ".github/projections";
    let mine = r#"{"extends": "mid", "exclude_rules": ["three"], "override_rules": [{"id": "one", "status": "proposed", "scope_paths": ["notes"], "review_by": "2027-01-01"}]}"#;
    let mid =
        r#"{"extends": ["base"], "override_rules": [{"id": "one", "enforcement": "advisory"}]}"#;
    let snapshot = load(&[
        ("words.awp", WORDS),
        (&format!("{folder}/base/projection.json"), "{}"),
        (&format!("{folder}/base/rules.yaml"), BASE),
        (&format!("{folder}/mid/projection.json"), mid),
        (&format!("{folder}/mid/rules.yaml"), "rules: []\n"),
        (&format!("{folder}/mine/projection.json"), mine),
        (
            &format!("{folder}/mine/rules.yaml"),
            "rules:\n  - {id: four, description: Four, status: accepted}\n",
        ),
    ]);
    let file = format!("{folder}/base/rules.yaml");
    assert_eq!(
        messages(&snapshot),
        [(file.as_str(), "No declaration for Lost".to_owned())]
    );
    let policy = |name: &str| {
        let id = PolicyId::new(format!("catalog#policy:{name}"));
        snapshot.policy(&id).unwrap()
    };
    let [base, mine] = [policy("base"), policy("mine")];
    let rules: Vec<_> = mine.rules.iter().map(|rule| rule.id.as_str()).collect();
    assert_eq!(rules, ["one", "two", "four"]);
    let one = &mine.rules[0];
    assert_eq!(one.origin.as_ref(), Some(&base.id));
    assert_eq!(one.enforcement, PolicyEnforcement::Advisory);
    assert_eq!(one.status, PremiseStatus::Proposed);
    assert_eq!(one.scope_paths, ["notes"]);
    assert_eq!(one.review_by.as_deref(), Some("2027-01-01"));
    let by: Vec<_> = one.overrides.iter().map(|item| item.by.as_str()).collect();
    assert_eq!(by, ["catalog#policy:mid", "catalog#policy:mine"]);
    let before = &one.overrides[1].before;
    assert_eq!(before.status, Some(PremiseStatus::Accepted));
    assert_eq!(
        one.resolved_tenets,
        [AnyEntityId::from(PrincipleId::new("words#principle:check"))]
    );
    assert_eq!(base.rules[0].enforcement, PolicyEnforcement::Required);

    let report = deliver(&snapshot, "words#loadout:desk");
    let [mid, mine] = ["catalog#policy:mid", "catalog#policy:mine"];
    let two = format!("{mine}/two");
    assert_eq!(
        paths(&report, &two),
        [format!(
            "words#loadout:desk > {mine} > {mid} > {} > {two}",
            base.id
        )]
    );
    let two = report.items.iter().find(|item| item.id == two).unwrap();
    assert_eq!(two.span.as_ref().unwrap().file.as_str(), file);
    assert_eq!(
        excluded(&report),
        [(format!("{mine}/three").as_str(), mine)]
    );
    assert_eq!(report.left_out_not_approved[0].id, format!("{mine}/one"));
}

#[test]
fn policy_cycles_and_conflicts_are_reported() {
    let folder = ".github/projections";
    let rules = "rules:\n  - {id: one, description: Other}\n";
    let snapshot = load(&[
        (
            &format!("{folder}/a/projection.json"),
            r#"{"extends": "b"}"#,
        ),
        (&format!("{folder}/a/rules.yaml"), "rules: []\n"),
        (
            &format!("{folder}/b/projection.json"),
            r#"{"extends": "a"}"#,
        ),
        (&format!("{folder}/b/rules.yaml"), "rules: []\n"),
        (&format!("{folder}/base/projection.json"), "{}"),
        (
            &format!("{folder}/base/rules.yaml"),
            "rules:\n  - {id: one, description: One}\n",
        ),
        (
            &format!("{folder}/copy/projection.json"),
            r#"{"extends": "base"}"#,
        ),
        (&format!("{folder}/copy/rules.yaml"), rules),
    ]);
    let found: Vec<_> = messages(&snapshot)
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    assert_eq!(
        found,
        [
            "Dependency cycle through catalog#policy:a → catalog#policy:b → catalog#policy:a",
            "Duplicate declaration of one",
        ]
    );
    let copy = snapshot.policy(&PolicyId::new("catalog#policy:copy"));
    assert_eq!(copy.unwrap().rules[0].description, "One");
}

fn harness(id: &str, extends: Option<&str>) -> HarnessRecord {
    HarnessRecord {
        id: id.into(),
        name: id.into(),
        extends: extends.map(Into::into),
        ..HarnessRecord::default()
    }
}

#[test]
fn harnesses_inherit_missing_settings_and_reject_cycles() {
    let base = HarnessRecord {
        instruction_files: Some(vec!["guide.md".into()]),
        hook_events: Some(vec!["save".into()]),
        supported_kinds: Some(vec!["skill".into()]),
        independent_roles: Some(vec!["editor".into()]),
        file_char_limit: Some(900),
        owned_token_budget: Some(80),
        ..harness("base", None)
    };
    let child = HarnessRecord {
        file_char_limit: Some(100),
        hook_events: Some(vec!["send".into()]),
        ..harness("child", Some("base"))
    };
    let resolved = inherited_harnesses(&[child.clone(), base.clone()]).unwrap();
    let [found, _] = &resolved[..] else { panic!() };
    assert_eq!(found.instruction_files.as_deref().unwrap(), ["guide.md"]);
    assert_eq!(found.independent_roles.as_deref().unwrap(), ["editor"]);
    assert_eq!(found.supported_kinds.as_deref().unwrap(), ["skill"]);
    assert_eq!(found.hook_events.as_deref().unwrap(), ["send"]);
    assert_eq!(
        (found.file_char_limit, found.owned_token_budget),
        (Some(100), Some(80))
    );
    assert_eq!(found.inherited["owned_token_budget"], "base");
    assert!(!found.inherited.contains_key("file_char_limit"));
    assert_eq!(inherited_harnesses(&resolved).unwrap(), resolved);

    let (_root, mut snapshot) = catalog(&CATALOG);
    snapshot.harnesses = resolved;
    let report = deliver(&snapshot, "child");
    assert_eq!(paths(&report, "guide.md"), ["child > base > guide.md"]);

    for (records, expected) in [
        (
            vec![harness("a", Some("b")), harness("b", Some("a"))],
            "cycle through a → b → a",
        ),
        (vec![harness("a", Some("a"))], "cycle through a → a"),
        (vec![harness("a", Some("lost"))], "No declaration for lost"),
    ] {
        let error = inherited_harnesses(&records).unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn a_loadout_cycle_that_only_inheritance_creates_is_reported() {
    let index = ("catalog/catalog.json", r#"{"assets": []}"#);
    let outer = "catalog/loadouts/outer/.awp/loadout.json";
    let inner = "catalog/loadouts/inner/.awp/loadout.json";
    let nested = r#"{"loadout": {"members": [{"ref": "inner", "kind": "loadout"}]}}"#;
    let (_root, snapshot) = catalog(&[
        index,
        (outer, nested),
        (inner, r#"{"loadout": {"extends": "outer", "members": []}}"#),
    ]);
    let file = format!("market/{inner}");
    assert_eq!(
        messages(&snapshot),
        [(
            file.as_str(),
            "Dependency cycle through inner → inner".into()
        )]
    );
    let (_root, snapshot) = catalog(&[
        index,
        (outer, nested),
        (
            inner,
            r#"{"loadout": {"extends": "outer", "exclude": ["inner"], "members": []}}"#,
        ),
    ]);
    assert_eq!(messages(&snapshot), []);
}

#[test]
fn an_explicit_empty_list_replaces_the_inherited_one() {
    let records = r#"[
        {"id": "base", "name": "Base", "instruction_files": ["guide.md"], "hook_events": ["save"]},
        {"id": "child", "name": "Child", "extends": "base", "instruction_files": []},
        {"id": "last", "name": "Last", "extends": "child"}
    ]"#;
    let records: Vec<HarnessRecord> = serde_json::from_str(records).unwrap();
    let resolved = inherited_harnesses(&records).unwrap();
    assert_eq!(inherited_harnesses(&resolved).unwrap(), resolved);
    for record in &resolved[1..] {
        assert_eq!(record.instruction_files.as_deref(), Some(&[][..]));
        assert_eq!(record.hook_events.as_deref().unwrap(), ["save"]);
    }
    assert_eq!(resolved[2].inherited["instruction_files"], "child");
}
