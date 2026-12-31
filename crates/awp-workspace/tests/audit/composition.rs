use super::*;

const PACKS: &str = r#"module rules
premise Trial "Limited observations." { status accepted confidence 20 }
premise Past "Used once." { status accepted }
principle Weak from Trial { status accepted rule "Guess." }
principle Strong { standalone status accepted rule "Verify." }
loadout First { policies: [base, child] }
"#;

const SHARED: &str = r#"id: base
rules:
  - {id: guess, description: Guess, status: accepted, enforcement: advisory, tenets: [rules.Weak]}
  - {id: verify, description: Verify, status: accepted, tenets: [rules.Strong]}
  - {id: gone, description: Gone, status: deprecated, tenets: [rules.Past]}
test_cases:
  - {name: check, rule_id: verify, expected_outcome: violation}
"#;

#[test]
fn an_inherited_rule_is_audited_where_it_is_declared() {
    let child = "id: child\nextends: base\nrules: []\n";
    let mut s = load(&[
        ("rules.awp", PACKS),
        ("policies/base.yaml", SHARED),
        ("policies/child.yaml", child),
    ]);
    let result = audit(&s);
    assert!(!result.fails(false), "{result:#?}");
    assert!(!has(&result, AuditCategory::Policy, "no test cases"));
    assert!(!has(&result, AuditCategory::Conflict, "definitions"));
    assert!(!has(&result, AuditCategory::Lineage, "weak"));
    assert!(result.findings.iter().any(|f| {
        f.category == AuditCategory::Orphan
            && f.entity_id.as_ref().unwrap().as_str() == "rules#premise:past"
    }));
    let verify = |policy: &&mut PolicyProjection| policy.title == "child";
    let child = s.policies.iter_mut().find(verify).unwrap();
    let rule = child.rules.iter_mut().find(|r| r.id == "verify").unwrap();
    rule.tenets.push("absent".into());
    rule.enforcement = PolicyEnforcement::Advisory;
    let result = audit(&s);
    let found = |text: &str| {
        let mut findings = result.findings.iter();
        findings.find(|f| f.message.contains(text)).unwrap()
    };
    let lost = found("absent");
    assert_eq!(
        lost.entity_id.as_ref().unwrap().as_str(),
        "catalog#policy:child"
    );
    let place = lost.span.as_ref().unwrap();
    assert_eq!(
        (place.file.as_str(), place.start_line),
        ("policies/base.yaml", 4)
    );
    assert_eq!(found("Conflicting").severity, AuditSeverity::Error);
}

#[test]
fn a_policy_pack_that_loses_its_base_does_not_audit_clean() {
    for (extends, expected) in [("lost", "lost"), ("child", "cycle")] {
        let child = format!("id: child\nextends: {extends}\nrules: []\n");
        let s = load(&[("policies/child.yaml", &child)]);
        let result = audit(&s);
        assert!(result.fails(false), "{extends}: {result:#?}");
        assert!(has(&result, AuditCategory::Policy, expected), "{result:#?}");
    }
}

#[test]
fn a_shared_cycle_uses_the_last_declared_branch_and_the_repeated_tenet_span() {
    let snapshot = load(&[(
        "cycle.awp",
        r#"module cycle
premise Fact "Observed." { status accepted }
principle A from any B, C, Fact { status accepted rule "Start." }
principle B from D { status accepted rule "Left." }
principle C from D { status accepted rule "Right." }
principle D from A { status accepted rule "Return." }
"#,
    )]);
    let report = audit(&snapshot);
    let mut lineage = report
        .findings
        .iter()
        .filter(|f| f.category == AuditCategory::Lineage);
    let cycle = lineage.next().unwrap();
    assert!(lineage.next().is_none());
    assert_eq!(cycle.severity, AuditSeverity::Info);
    assert_eq!(cycle.span.as_ref().unwrap().start_line, 3);
    let expected = ["a", "c", "d", "a"]
        .map(|name| AnyEntityId::from(PrincipleId::new(format!("cycle#principle:{name}"))));
    assert_eq!(cycle.lineage.as_ref().unwrap().path, expected);
}
