#[path = "audit/composition.rs"]
mod composition;

use awp_core::*;
use awp_workspace::{LoadOptions, audit_workspace, load_workspace};
use std::fs;

fn load(files: &[(&str, &str)]) -> WorkspaceSnapshot {
    let root = tempfile::tempdir().unwrap();
    for (name, content) in files {
        let file = root.path().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }
    load_workspace(&LoadOptions {
        root: root.path().to_owned(),
        vault: None,
    })
    .unwrap()
}

fn audit(s: &WorkspaceSnapshot) -> AuditReport {
    audit_workspace(s, "2028-03-01")
}

fn has(report: &AuditReport, category: AuditCategory, message: &str) -> bool {
    report
        .findings
        .iter()
        .any(|f| f.category == category && f.message.contains(message))
}

const SUPPORT: &str = r#"module rules
premise Trial "Limited observations." { status accepted confidence 20 when_false "New data." }
premise Stable "Reproduced." { status accepted confidence 50 when_false "Disproved." }
vision Target { statement "Consistency." status accepted from Trial }
principle Base from Target { status accepted rule "Repeat." }
principle Test from Base { status accepted priority 4 rule "Verify." }
principle Fallback from any Test, Stable { status accepted priority 5 rule "Check." }
decision Publish { title "Publish" status accepted priority 5 serves Test tensions Stable }
guard Gate { prevents "Regression" mode block runs_at "before_save" status accepted priority 4 serves Test }
"#;

const POLICY: &str = r#"id: release
rules:
  - id: publish
    status: accepted
    description: Check before publication.
    tenets: ["rules#principle:test"]
test_cases:
  - {name: check, rule_id: publish, expected_outcome: violation}
"#;

#[test]
fn weak_support_traces_every_hop_and_respects_independent_alternatives() {
    let mut s = load(&[("rules.awp", SUPPORT), ("policies/release.yaml", POLICY)]);
    assert_eq!(s.stats.error_count, 0, "{:?}", s.diagnostics);
    let result = audit(&s);
    let paths: Vec<_> = result
        .findings
        .iter()
        .filter(|f| f.category == AuditCategory::Lineage)
        .map(|f| {
            f.lineage
                .as_ref()
                .unwrap()
                .path
                .iter()
                .map(AnyEntityId::as_str)
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(paths.len(), 4, "{result:#?}");
    for root in [
        "rules#principle:test",
        "rules#decision:publish",
        "rules#guard:gate",
        "catalog#policy:release",
    ] {
        let path = paths.iter().find(|path| path[0] == root).unwrap();
        assert!(path.ends_with(&[
            "rules#principle:test",
            "rules#principle:base",
            "rules#vision:target",
            "rules#premise:trial"
        ]));
    }
    assert!(has(&result, AuditCategory::Conflict, "stable"));
    assert!(has(&result, AuditCategory::Policy, "no check"));
    let trial = s.premises.iter_mut().find(|p| p.symbol == "Trial").unwrap();
    trial.confidence = Some(49);
    assert!(has(&audit(&s), AuditCategory::Lineage, "weak"));
    s.premises
        .iter_mut()
        .find(|p| p.symbol == "Trial")
        .unwrap()
        .confidence = Some(50);
    assert!(!has(&audit(&s), AuditCategory::Lineage, "weak"));
    s.premises
        .iter_mut()
        .find(|p| p.symbol == "Trial")
        .unwrap()
        .status = PremiseStatus::Experimental;
    let result = audit(&s);
    assert!(has(&result, AuditCategory::Lineage, "weak"));
    for category in [AuditCategory::Policy, AuditCategory::Lineage] {
        assert!(result.findings.iter().any(|f| f.category == category
            && f.message.contains("unapproved")
            && f.lineage.as_ref().unwrap().path.last().unwrap().as_str() == "rules#premise:trial"));
    }
}

#[test]
fn unapproved_citations_and_ambiguous_policy_names_cannot_pass_as_approved() {
    let mut s = load(&[
        (
            "a.awp",
            "module a\npremise Fact \"Claim.\" { status accepted }\ndecision Act { title \"Act\" serves Fact status accepted }",
        ),
        (
            "b.awp",
            "module b\npremise Fact \"Other.\" { status accepted }",
        ),
        (
            "policies/release.yaml",
            &POLICY.replace("rules#principle:test", "a.Fact"),
        ),
    ]);
    assert!(!audit(&s).fails(false));
    for status in [
        PremiseStatus::Falsified,
        PremiseStatus::Deprecated,
        PremiseStatus::Superseded,
        PremiseStatus::Proposed,
        PremiseStatus::Experimental,
        PremiseStatus::Unspecified,
    ] {
        s.premises[0].status = status;
        let result = audit(&s);
        for category in [AuditCategory::Lineage, AuditCategory::Policy] {
            assert!(has(&result, category, "unapproved"), "{status:?}");
        }
    }
    s.policies[0].rules[0].tenets = vec!["Fact".into(), "unknown".into(), "b#premise:fact".into()];
    s.policies[0].test_cases[0].rule_id = "another".into();
    let result = audit(&s);
    assert_eq!(
        result
            .findings
            .iter()
            .filter(|f| f.message.contains("cannot resolve"))
            .count(),
        2
    );
    assert!(has(&result, AuditCategory::Policy, "no test cases"));
    assert!(!has(&result, AuditCategory::Policy, "unapproved"));
}

#[test]
fn circular_derivations_report_a_closed_path_even_for_self_links() {
    let s = load(&[(
        "loop.awp",
        r#"module loops
principle A from B { status accepted rule "First." priority 4 }
principle B from A { status accepted rule "Second." }
principle C from C { status accepted rule "Third." }
"#,
    )]);
    let result = audit(&s);
    let cycles: Vec<_> = result
        .findings
        .iter()
        .filter(|f| f.category == AuditCategory::Lineage)
        .collect();
    assert_eq!(cycles.len(), 2);
    for f in cycles {
        let path = &f.lineage.as_ref().unwrap().path;
        assert_eq!(path.first(), path.last());
        assert_eq!(f.severity, AuditSeverity::Error);
    }
}

#[test]
fn rules_shared_by_multiple_paths_only_conflict_with_distinct_definitions() {
    let mut s = load(&[
        (
            "rules.awp",
            r#"module rules
principle Test { standalone status accepted rule "Verify." }
loadout First { policies: [release] }
loadout Second { policies: [release] }
profile Both { harness "editor" include First, Second }
"#,
        ),
        ("policies/release.yaml", POLICY),
        (
            "policies/other.yaml",
            &POLICY.replace("id: release", "id: other"),
        ),
    ]);
    assert!(audit(&s).findings.is_empty(), "{:#?}", audit(&s));
    let other = s
        .policies
        .iter()
        .find(|p| p.title == "other")
        .unwrap()
        .id
        .clone();
    s.loadouts[1].policies = vec![other];
    assert!(has(&audit(&s), AuditCategory::Conflict, "Duplicate"));
    s.policies[0].rules[0].description = "Opposite rule.".into();
    assert!(has(&audit(&s), AuditCategory::Conflict, "Conflicting"));
    s.profiles.clear();
    assert!(!has(&audit(&s), AuditCategory::Conflict, "Conflicting"));
    let nested = s.loadouts[1].id.clone();
    s.loadouts[0].nested_loadouts.push(nested);
    assert!(has(&audit(&s), AuditCategory::Conflict, "Conflicting"));
}

#[test]
fn dropped_records_still_surface_in_the_audit() {
    let s = load(&[
        (
            "bad.awp",
            r#"module bad
overlay Source { upstream "external" path "skill" pin "1" mode as_is compiles_to Missing }
decision Rely { title "Use old data" status accepted serves Withdrawn }
guard Gate { prevents "Loss" mode warn runs_at "save" status accepted }
guard Gate { prevents "Loss" mode block runs_at "save" status accepted }
"#,
        ),
        (
            "policies/duplicate.yaml",
            "rules:\n  - {id: check, description: First}\n  - {id: check, description: Second}\n",
        ),
    ]);
    let result = audit(&s);
    assert!(has(&result, AuditCategory::Orphan, "Overlay"), "{result:?}");
    assert!(has(&result, AuditCategory::Lineage, "Withdrawn"));
    assert!(has(&result, AuditCategory::Conflict, "Duplicate guard"));
    assert!(has(&result, AuditCategory::Conflict, "duplicate policy"));
}

#[test]
fn usage_and_review_findings_change_when_records_are_linked_or_retired() {
    let mut s = load(&[(
        "records.awp",
        r#"module records
premise Bug "Broken." { status accepted review_by "2028-02-29" }
principle Rule { status accepted standalone rule "Run." }
term Unused { definition "A definition." }
skill Report : rule { trigger "Report." }
overlay External { upstream "external" path "skill" pin "1" mode as_is compiles_to Report }
skill Read : rule { trigger "Read." }
loadout Desk { include Read }
decision Draft { title "Draft" status proposed review_trigger "Next version" }
vision Pending { statement "Review." status experimental }
software_patch Fix { target_software "Editor" why "Data loss" status accepted review_by "2028-03-01" }
"#,
    )]);
    let result = audit(&s);
    assert_eq!(
        result
            .findings
            .iter()
            .filter(|f| f.category == AuditCategory::Orphan)
            .count(),
        4,
        "{result:#?}"
    );
    assert_eq!(
        result
            .findings
            .iter()
            .filter(|f| f.category == AuditCategory::Staleness)
            .count(),
        2
    );
    s.software_patches[0].bug_premise = Some(s.premises[0].id.clone());
    let target = s.overlays[0].target.clone();
    s.loadouts[0].skills.push(target.clone());
    let skill = s
        .skills
        .iter_mut()
        .find(|skill| skill.id == target)
        .unwrap();
    skill.use_principles.push(s.principles[0].id.clone());
    let result = audit(&s);
    assert_eq!(
        result
            .findings
            .iter()
            .filter(|f| f.category == AuditCategory::Orphan)
            .count(),
        1
    );
    for status in [
        PremiseStatus::Falsified,
        PremiseStatus::Deprecated,
        PremiseStatus::Superseded,
    ] {
        s.premises[0].status = status;
        let result = audit(&s);
        assert!(has(&result, AuditCategory::Staleness, "retirement"));
        assert!(!has(&result, AuditCategory::Staleness, "due"));
    }
    s.software_patches[0].status = PremiseStatus::Deprecated;
    assert!(!has(&audit(&s), AuditCategory::Staleness, "retirement"));
}

#[test]
fn delivery_compares_actual_receivers_and_reports_capabilities_sizes_and_receipts() {
    let mut s = load(&[
        (
            "desk.awp",
            r#"module desk
skill Write : prompt { trigger "Write." body "Write the draft." }
guard Gate { status accepted mode block prevents "Loss" runs_at "before_save" check "Verify." }
loadout Desk { include Write }
profile Editor { harness "a", "b" include Desk }
"#,
        ),
        (
            "other.awp",
            r#"module other
guard Gate { status accepted mode warn prevents "Loss" runs_at "before_save" check "Verify." }
"#,
        ),
    ]);
    let a = HarnessRecord {
        id: "a".into(),
        hook_events: Some(vec!["before_save".into()]),
        supported_kinds: Some(vec!["skill".into(), "hook".into()]),
        ..Default::default()
    };
    let mut b = a.clone();
    b.id = "b".into();
    s.harnesses = vec![a, b];
    assert!(!has(&audit(&s), AuditCategory::Harness, ""));
    s.harnesses[1].hook_events = None;
    s.harnesses[1].supported_kinds = Some(vec!["hook".into()]);
    s.harnesses[1].file_char_limit = Some(1);
    s.harnesses[1].owned_token_budget = Some(0);
    s.delivery_observations.push(DeliveryObservation {
        receiver: Some("desk#profile:editor".into()),
        harness: Some("b".into()),
        items: [(
            "desk#skill:write".into(),
            DeliveryEvidence {
                missing: true,
                ..Default::default()
            },
        )]
        .into(),
        ..Default::default()
    });
    let result = audit(&s);
    for text in [
        "hook event",
        "skill support",
        "file limit",
        "token budget",
        "missing",
    ] {
        assert!(
            has(&result, AuditCategory::Harness, text),
            "{text}: {result:#?}"
        );
    }
    assert!(has(&result, AuditCategory::Conflict, "Conflicting"));
}

#[test]
fn falsified_evidence_breaks_only_the_first_link_and_spares_independent_support() {
    let s = load(&[(
        "base.awp",
        r#"module base
premise Old "Disproved." { status falsified }
premise New "Verified." { status accepted }
vision Goal { statement "Aim." status accepted from Old }
principle Child from Goal { status accepted rule "Child." }
principle Direct from Old { status accepted rule "Direct." }
principle Backup from any Old, New { status accepted rule "Backup." }
guard Gate { status accepted serves Old prevents "Loss" mode block runs_at "save" check "Check." }
guard Later { status accepted serves Child prevents "Loss" mode block runs_at "save" check "Check." }
decision Use { title "Use" status accepted serves Child }
"#,
    )]);
    assert_eq!(s.stats.error_count, 0, "{:?}", s.diagnostics);
    let result = audit(&s);
    let mut roots = Vec::new();
    for f in result
        .findings
        .iter()
        .filter(|f| f.severity == AuditSeverity::Error)
    {
        let path = &f.lineage.as_ref().unwrap().path;
        assert_eq!(path.len(), 2);
        assert_eq!(path[1].as_str(), "base#premise:old");
        roots.push(path[0].as_str());
    }
    roots.sort();
    assert_eq!(
        roots,
        [
            "base#guard:gate",
            "base#principle:direct",
            "base#vision:goal"
        ]
    );
}

#[test]
fn a_declared_tension_is_neither_support_nor_an_error() {
    let s = load(&[(
        "items.awp",
        r#"module items
premise Old "Withdrawn." { status falsified }
premise Live "Current." { status accepted }
decision Choose { title "Choose" status accepted tensions Old, Live }
"#,
    )]);
    let report = audit(&s);
    assert!(!report.fails(false), "{report:?}");
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.category == AuditCategory::Conflict && f.severity == AuditSeverity::Info)
    );
    assert!(has(&report, AuditCategory::Orphan, "premise"));
}

#[test]
fn only_live_consumers_count_including_policy_workflow_guard_loadout_and_derivation() {
    let s = load(&[
        (
            "rules.awp",
            r#"module rules
premise Input "Input." { status accepted }
premise Checked "Checked." { status accepted }
premise Source "Source." { status accepted }
premise Past "Past." { status accepted }
workflow Run { from Input step 1 Start { title "Start" manual } }
guard Gate { status accepted serves Checked prevents "Loss" mode block runs_at "save" check "Check." }
principle Parent { standalone status accepted rule "Base." }
principle Child from Parent { status accepted rule "Child." }
loadout Tools { use Child policies: [release] }
decision Retired { title "Old" status deprecated serves Past }
"#,
        ),
        (
            "policies/release.yaml",
            &POLICY.replace("rules#principle:test", "Source"),
        ),
    ]);
    assert_eq!(s.stats.error_count, 0, "{:?}", s.diagnostics);
    let report = audit(&s);
    let orphans: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.category == AuditCategory::Orphan)
        .map(|f| f.entity_id.as_ref().unwrap().as_str())
        .collect();
    assert_eq!(orphans, ["rules#premise:past"]);
}

#[test]
fn vision_cycles_distinguish_independent_grounding_and_retirement() {
    let s = load(&[(
        "cycles.awp",
        r#"module cycles
premise Fact "Verified." { status accepted }
vision Goal { status accepted statement "Goal." from Alone }
principle Alone from Goal { status accepted rule "Cycle." }
vision Safe { status accepted statement "Safe." from Backup }
principle Backup from any Safe, Fact { status accepted rule "Fallback." }
vision Old { status deprecated statement "Old." from Gone }
principle Gone from Old { status deprecated rule "Gone." }
"#,
    )]);
    let result = audit(&s);
    let cycles: Vec<_> = result
        .findings
        .iter()
        .filter(|f| f.message.contains("Circular"))
        .collect();
    assert_eq!(cycles.len(), 2, "{result:?}");
    for f in cycles {
        let path = &f.lineage.as_ref().unwrap().path;
        assert_eq!(path.len(), 3);
        assert_eq!(path.first(), path.last());
        assert_eq!(
            f.severity,
            if path.iter().any(|id| id.as_str().ends_with(":safe")) {
                AuditSeverity::Info
            } else {
                AuditSeverity::Error
            }
        );
    }
}

#[test]
fn invalid_policy_date_and_pass_only_tests_point_to_the_rule_id() {
    let policy = "id: publish\n# publish\nrules:\n  - description: publish\n    id: 'publish'\n    status: accepted\n    review_by: 2027-02-29\ntest_cases:\n  - {name: check, rule_id: publish, expected_outcome: pass}\n";
    let report = audit(&load(&[("policies/check.yaml", policy)]));
    assert!(has(&report, AuditCategory::Staleness, "2027-02-29"));
    assert!(has(&report, AuditCategory::Policy, "violation"));
    for f in report.findings {
        assert_eq!(f.span.unwrap().start_line, 5);
    }
}

#[test]
fn harness_local_files_roles_and_unknown_capabilities_do_not_create_gaps() {
    let mut s = load(&[(
        "items.awp",
        "module items\nskill One : rule { trigger \"One.\" }\nskill Two : rule { trigger \"Two.\" }\nloadout Desk { include One, Two }",
    )]);
    s.harnesses = vec![
        HarnessRecord {
            id: "a".into(),
            instruction_files: Some(vec!["first.md".into()]),
            supported_kinds: Some(vec!["skill".into()]),
            ..Default::default()
        },
        HarnessRecord {
            id: "b".into(),
            independent_roles: Some(vec!["editor".into()]),
            ..Default::default()
        },
    ];
    assert!(!has(&audit(&s), AuditCategory::Harness, ""));
    s.harnesses[1].supported_kinds = Some(vec!["hook".into()]);
    let report = audit(&s);
    let gaps: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.category == AuditCategory::Harness)
        .collect();
    assert_eq!(gaps.len(), 1);
    assert!(gaps[0].message.contains("skill support"));
}

#[test]
fn one_harness_reports_receipt_failures_for_each_receiver() {
    let mut s = load(&[(
        "items.awp",
        "module items\nskill One : rule { trigger \"One.\" }\nloadout First { include One }\nloadout Second { include One }",
    )]);
    s.harnesses.push(HarnessRecord {
        id: "a".into(),
        ..Default::default()
    });
    for (evidence, message) in [
        (
            DeliveryEvidence {
                missing: true,
                ..Default::default()
            },
            "missing",
        ),
        (
            DeliveryEvidence {
                loaded_state: LoadedState::NotLoaded,
                ..Default::default()
            },
            "not loaded",
        ),
        (
            DeliveryEvidence {
                installed_rev: Some("old".into()),
                ..Default::default()
            },
            "drifted",
        ),
    ] {
        s.delivery_observations = vec![DeliveryObservation {
            items: [("items#skill:one".into(), evidence)].into(),
            ..Default::default()
        }];
        let report = audit(&s);
        let receipts: Vec<_> = report
            .findings
            .iter()
            .filter(|f| f.message.contains(message) && f.harness.as_deref() == Some("a"))
            .map(|f| f.receiver.as_deref().unwrap())
            .collect();
        assert_eq!(receipts, ["items#loadout:first", "items#loadout:second"]);
    }
}
