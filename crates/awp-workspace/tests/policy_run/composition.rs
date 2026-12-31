use super::*;

fn messages(report: &PolicyRunReport) -> Vec<&str> {
    let problems = report.problems.iter();
    problems.map(|item| item.message.as_str()).collect()
}

fn load(root: &TempDir) -> WorkspaceSnapshot {
    load_workspace(&LoadOptions {
        root: root.path().to_owned(),
        vault: None,
    })
    .unwrap()
}

fn child_of(rules: &str, header: &str, own: &str) -> PolicyRunReport {
    let root = repository(rules, &[]);
    pack(root.path(), "child", header, own);
    run(&root)
}

const MODEL: &str = "[package]\nname = \"model\"\n";
const VIEW: &str = "[package]\nname = \"view\"\n[dependencies]\nmodel.workspace = true\n";

fn crates(id: &str, view: &str) -> String {
    let rows =
        format!("      - {{key: model, imports: []}}\n      - {{key: view, imports: {view}}}\n");
    crates_table(&rows, "").replace("id: only", &format!("id: {id}"))
}

fn failed(report: &PolicyRunReport) -> Vec<&str> {
    let rules = report.rules.iter().filter(|rule| rule.is_failure());
    rules.map(|rule| rule.rule_id.as_str()).collect()
}

#[test]
fn an_inherited_rule_reads_the_table_of_its_own_pack_in_any_base_order() {
    let files = [
        ("Cargo.toml", CARGO),
        ("crates/model/Cargo.toml", MODEL),
        ("crates/view/Cargo.toml", VIEW),
    ];
    let root = repository(&crates("open", "[model]"), &files);
    pack(root.path(), "strict", "{}", &crates("closed", "[]"));
    for bases in [r#"["base", "strict"]"#, r#"["strict", "base"]"#] {
        let header = format!(r#"{{"extends": {bases}}}"#);
        pack(root.path(), "child", &header, "rules: []\n");
        assert_eq!(failed(&run(&root)), ["closed"], "{bases}");
    }
    pack(
        root.path(),
        "child",
        r#"{"extends": ["base", "strict"]}"#,
        &crates("own", "[]"),
    );
    assert_eq!(failed(&run(&root)), ["closed", "own"]);
}

#[test]
fn a_child_table_applies_only_through_an_explicit_override() {
    let files = [
        ("Cargo.toml", CARGO),
        ("crates/model/Cargo.toml", MODEL),
        ("crates/view/Cargo.toml", VIEW),
    ];
    let root = repository(&crates("edges", "[]"), &files);
    let table = crates("own", "[model]").replace(
        &rule("{kind: crate_dependencies}").replace("id: only", "id: own"),
        "rules: []\n",
    );
    pack(root.path(), "child", r#"{"extends": "base"}"#, &table);
    let report = run(&root);
    assert_eq!(failed(&report), ["edges"]);
    assert_eq!(
        messages(&report),
        [
            "Table crates does not change the inherited rule edges. Set table: crates in override_rules."
        ]
    );
    let header = r#"{"extends": "base", "override_rules": [{"id": "edges", "table": "crates"}]}"#;
    pack(root.path(), "child", header, &table);
    pack(
        root.path(),
        "last",
        r#"{"extends": "child"}"#,
        "rules: []\n",
    );
    let report = run(&root);
    assert_eq!(report.failures(), 0, "{report:#?}");
    let snapshot = load(&root);
    let last = snapshot.policy(&PolicyId::new("catalog#policy:last"));
    let change = &last.unwrap().rules[0].overrides[0];
    assert_eq!(change.by.as_str(), "catalog#policy:child");
    assert_eq!(change.before.table.as_deref(), Some("crates"));
}

fn sources(policy: &PolicyProjection) -> Vec<(&str, &str, bool)> {
    let known = policy.inherited.iter();
    known
        .map(|item| {
            let (_, from) = item.from.as_str().rsplit_once(':').unwrap();
            (item.item.as_str(), from, item.excluded)
        })
        .collect()
}

#[test]
fn a_diamond_keeps_what_each_base_gave() {
    let rules = "rules:\n  - {id: one, description: One, status: accepted}\n";
    let root = repository(rules, &[]);
    write(
        root.path(),
        "desk.awp",
        "module desk\nloadout Desk { policies: [child] }\n",
    );
    let extends = |bases: &str| format!(r#"{{"extends": {bases}}}"#);
    pack(root.path(), "full", &extends(r#""base""#), "rules: []\n");
    pack(root.path(), "more", &extends(r#""base""#), "rules: []\n");
    pack(
        root.path(),
        "lean",
        r#"{"extends": "base", "exclude_rules": ["one"]}"#,
        "rules: []\n",
    );
    let desk = DeliveryReceiver::Loadout(LoadoutId::new("desk#loadout:desk"));
    let id = PolicyId::new("catalog#policy:child");
    for (bases, expected, trails) in [
        (
            r#"["lean", "full"]"#,
            vec![("one", "lean", true), ("one", "full", false)],
            vec!["child > full > base"],
        ),
        (
            r#"["full", "more"]"#,
            vec![("one", "full", false), ("one", "more", false)],
            vec!["child > full > base", "child > more > base"],
        ),
    ] {
        pack(root.path(), "child", &extends(bases), "rules: []\n");
        let snapshot = load(&root);
        let child = snapshot.policy(&id).unwrap();
        assert_eq!(child.rules.len(), 1);
        assert_eq!(sources(child), expected);
        assert!(child.excluded_rules().is_empty());
        let report = resolve_delivery(&snapshot, &desk, None).unwrap();
        let item = report.items.iter().find(|item| item.id.ends_with("/one"));
        let found: Vec<_> = item
            .unwrap()
            .paths
            .iter()
            .map(|path| {
                let names = path[1..path.len() - 1].iter();
                let names = names.map(|id| id.rsplit(':').next().unwrap());
                names.collect::<Vec<_>>().join(" > ")
            })
            .collect();
        assert_eq!(found, trails);
        assert_eq!(report.excluded, []);
    }
}

const TWO: &str = "rules:\n  - {id: one, description: One}\n  - {id: two, description: Two}\n";

#[test]
fn an_override_that_cannot_apply_fails_the_run() {
    let refused =
        |id: &str, reason: &str| format!("Cannot change the inherited rule {id}. {reason}");
    for (header, own, expected) in [
        (
            r#"{"extends": "base", "exclude_rules": ["one"], "override_rules": [{"id": "one", "enforcement": "advisory"}]}"#,
            "rules: []\n",
            refused("one", "It is excluded."),
        ),
        (
            r#"{"extends": "base", "override_rules": [{"id": "one"}]}"#,
            "rules: []\n",
            refused("one", "Name at least one setting to change."),
        ),
        (
            r#"{"extends": "base", "override_rules": [{"id": "one", "table": "crates"}]}"#,
            "rules: []\n",
            refused("one", "Its check does not use a table."),
        ),
        (
            r#"{"extends": "base", "override_rules": [{"id": "own", "enforcement": "advisory"}]}"#,
            "rules:\n  - {id: own, description: Own}\n",
            "No declaration for own".into(),
        ),
    ] {
        let report = child_of(TWO, header, own);
        assert_eq!(messages(&report), [expected], "{header}");
    }
}

#[test]
fn a_rule_that_a_child_restores_is_no_longer_excluded() {
    let root = repository(TWO, &[]);
    pack(
        root.path(),
        "lean",
        r#"{"extends": "base", "exclude_rules": ["one", "two"]}"#,
        "rules: []\n",
    );
    pack(
        root.path(),
        "child",
        r#"{"extends": "lean"}"#,
        "rules:\n  - {id: one, description: Again}\n",
    );
    let snapshot = load(&root);
    let child = snapshot.policy(&PolicyId::new("catalog#policy:child"));
    let child = child.unwrap();
    assert_eq!(child.rules[0].description, "Again");
    assert_eq!(sources(child), [("two", "lean", true)]);
    assert_eq!(run(&root).problems, []);
}
