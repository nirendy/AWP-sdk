use awp_core::*;
use awp_lang::*;

const RULES: &str = r#"module rules
premise Drift "Notes go stale." { status accepted when_false "Notes never change." }
principle Check from Drift { status accepted rule "Check the notes." }
principle Trim from Drift { status accepted rule "Trim the notes." }
principle Date from Drift { status accepted rule "Date the notes." }
"#;

fn workspace(files: &[(&str, &str)]) -> WorkspaceSnapshot {
    let files = files.iter().map(|(path, content)| {
        SourceFile::local(FileId::new(*path), *path, (*content).to_owned(), 1)
    });
    analyze(
        WorkspaceSnapshot {
            files: files.collect(),
            ..WorkspaceSnapshot::default()
        },
        &NoAttachments,
    )
}

fn composed(content: &str) -> WorkspaceSnapshot {
    workspace(&[("rules.awp", RULES), ("guide.awp", content)])
}

fn problems(snapshot: &WorkspaceSnapshot) -> Vec<String> {
    let errors = snapshot.diagnostics.iter();
    let errors = errors.filter(|item| item.severity == DiagnosticSeverity::Error);
    errors.map(|item| diagnostic_message(&item.code)).collect()
}

fn names<T: ToString>(ids: &[T]) -> Vec<String> {
    let name = |id: String| id.rsplit(':').next().unwrap().to_owned();
    ids.iter().map(|id| name(id.to_string())).collect()
}

fn sources(items: &[InheritedItem]) -> Vec<(&str, &str, bool)> {
    items
        .iter()
        .map(|item| (item.item.as_str(), item.from.as_str(), item.excluded))
        .collect()
}

#[test]
fn a_skill_inherits_adds_drops_and_overrides() {
    let snapshot = composed(
        r#"module guide
skill Base : workflow {
  title "Review notes" trigger "Review a note." goal "A clear note."
  use rules.Check, rules.Trim
  phase 1 Read { "Read the note." exit "Read." }
  phase 2 Send { "Send the note." exit "Sent." }
  escalate "Ask the editor."
  note "Timing" { "Use local dates." }
}
skill Child : workflow {
  extends Base
  trigger "Review a long note."
  drop rules.Trim
  use rules.Date
  phase 2 Send { "Send a summary." exit "Sent." }
  phase 3 Store { "Store the note." exit "Stored." }
}
skill Last : workflow { extends Child goal "A dated note." }
"#,
    );
    assert_eq!(problems(&snapshot), [""; 0]);
    let child = snapshot.skill(&SkillId::new("guide#skill:child")).unwrap();
    assert_eq!(child.title, "Review notes");
    assert_eq!(child.trigger, "Review a long note.");
    assert_eq!(child.goal.as_deref(), Some("A clear note."));
    assert_eq!(names(&child.use_principles), ["check", "date"]);
    assert_eq!(child.escalations, ["Ask the editor."]);
    let phases: Vec<_> = child.phases.iter().map(|p| p.symbol.as_str()).collect();
    assert_eq!(phases, ["Read", "Send", "Store"]);
    let base = "guide#skill:base";
    let known = sources(&child.inherited);
    assert!(
        known.contains(&("rules#principle:trim", base, true)),
        "{known:?}"
    );
    assert!(known.contains(&("rules#principle:check", base, false)));
    assert!(!known.iter().any(|(item, ..)| *item == "trigger"));

    let last = snapshot.skill(&SkillId::new("guide#skill:last")).unwrap();
    assert_eq!(names(&last.use_principles), ["check", "date"]);
    assert_eq!(last.goal.as_deref(), Some("A dated note."));
    let text = &snapshot.compiled_skill(&last.id).unwrap().markdown;
    assert!(text.contains("Send a summary.") && text.contains("Date the notes."));
    assert!(!text.contains("Send the note.") && !text.contains("Trim the notes."));
}

#[test]
fn a_child_skill_must_still_be_complete() {
    let snapshot = composed(
        "module guide\nskill Base : rule { trigger \"Review.\" use rules.Check }\nskill Child : workflow { extends Base goal \"Done.\" }\n",
    );
    let found = problems(&snapshot);
    assert!(
        found.iter().any(|text| text.contains("at least one phase")),
        "{found:?}"
    );
}

#[test]
fn loadouts_and_profiles_inherit_and_exclude() {
    let snapshot = composed(
        r#"module guide
skill A : prompt { trigger "A" body "A" }
skill B : prompt { trigger "B" body "B" }
skill C : prompt { trigger "C" body "C" }
loadout Base { include A, B }
loadout Child { extends Base exclude A include C }
loadout Again { extends Child include A }
profile Desk { harness "one" always_on_budget 900 include Base }
profile Road { extends Desk exclude Base include Child }
"#,
    );
    assert_eq!(problems(&snapshot), [""; 0]);
    let loadout = |name: &str| {
        let id = LoadoutId::new(format!("guide#loadout:{name}"));
        snapshot.loadout(&id).unwrap()
    };
    assert_eq!(names(&loadout("child").skills), ["b", "c"]);
    assert_eq!(names(&loadout("again").skills), ["b", "c", "a"]);
    assert!(loadout("again").exclude.is_empty());
    let known = sources(&loadout("child").inherited);
    let base = "guide#loadout:base";
    assert!(known.contains(&("guide#skill:a", base, true)), "{known:?}");
    assert!(known.contains(&("guide#skill:b", base, false)));

    let road = snapshot.profile(&ProfileId::new("guide#profile:road"));
    let road = road.unwrap();
    assert_eq!(names(&road.loadouts), ["child"]);
    assert_eq!(road.harnesses, ["one"]);
    assert_eq!(road.always_on_budget, Some(900));
}

#[test]
fn cycles_stop_inheritance_and_are_reported_once() {
    for (kind, style, body) in [
        ("skill", " : prompt", "trigger \"T\" body \"B\""),
        ("loadout", "", ""),
        ("profile", "", "harness \"one\""),
    ] {
        let content = format!(
            "module guide\n{kind} One{style} {{ extends Two {body} }}\n{kind} Two{style} {{ extends One {body} }}\n{kind} Self{style} {{ extends Self {body} }}\n"
        );
        let found = problems(&composed(&content));
        let cycles: Vec<_> = found
            .iter()
            .filter(|text| text.starts_with("Dependency cycle"))
            .map(String::as_str)
            .collect();
        assert_eq!(cycles.len(), 2, "{kind}: {found:?}");
        assert!(cycles.contains(&"Dependency cycle through Self → Self"));
    }
}

#[test]
fn unknown_bases_and_exclusions_are_errors() {
    let snapshot = composed(
        "module guide\nskill A : prompt { trigger \"A\" body \"A\" }\nloadout One { extends Lost include A }\nloadout Two { exclude Gone, \"skill:gone\" include A }\n",
    );
    let found = problems(&snapshot);
    for name in ["Lost", "Gone", "skill:gone"] {
        let expected = format!("No declaration for {name}");
        assert!(found.contains(&expected), "{found:?}");
    }
}

#[test]
fn a_false_premise_does_not_reach_a_skill_that_dropped_the_rule() {
    let snapshot = workspace(&[
        ("rules.awp", RULES),
        (
            "guide.awp",
            "module guide\npremise Rush \"Readers hurry.\" { status accepted when_false \"Readers wait.\" }\nprinciple Short from Rush { status accepted rule \"Be short.\" }\nskill Base : rule { trigger \"T\" use Short, rules.Check }\nskill Child : rule { extends Base drop Short }\nskill Heir : rule { extends Base }\n",
        ),
    ]);
    assert_eq!(problems(&snapshot), [""; 0]);
    let report = what_if_false(&snapshot, &PremiseId::new("guide#premise:rush"));
    let text = serde_json::to_string(&report).unwrap();
    assert!(text.contains("guide#skill:heir"), "{text}");
    assert!(!text.contains("guide#skill:child"), "{text}");
}

#[test]
fn a_false_premise_reaches_a_loadout_only_through_bundles_that_it_keeps() {
    let snapshot = composed(
        r#"module guide
premise Rush "Readers hurry." { status accepted when_false "Readers wait." }
principle Short from Rush { status accepted rule "Be short." }
bundle First { use Short }
bundle Second { use Short }
bundle Both { use First, Second }
skill Edit : rule { trigger "Edit" use Short }
skill Plain : prompt { trigger "Plain" body "Plain" }
loadout Base { use Both include Plain }
loadout NoRule { use Both exclude Short include Plain }
loadout NoBundle { use Both exclude First, Second include Plain }
loadout OneLeft { use Both exclude First include Plain }
loadout Heir { extends NoRule include Plain }
loadout BySkill { use Both exclude Short include Edit }
"#,
    );
    assert_eq!(problems(&snapshot), [""; 0]);
    let report = what_if_false(&snapshot, &PremiseId::new("guide#premise:rush"));
    let loadouts = report
        .items
        .iter()
        .filter(|item| item.kind == SymbolKind::Loadout);
    let found: Vec<_> = loadouts
        .map(|item| names(&item.path[1..]).join(" > "))
        .collect();
    assert_eq!(
        found,
        [
            "short > first > both > base",
            "short > edit > by-skill",
            "short > second > both > one-left",
        ]
    );
}

fn tenet_texts(rules: &str) -> Vec<(usize, String)> {
    let id = PolicyId::new("rules#policy:base");
    let mut rule: PolicyRule =
        serde_json::from_str(r#"{"id": "one", "description": "", "review_by": null}"#).unwrap();
    rule.tenets = vec!["Check".into(), "principle:Trim".into()];
    let file = FileId::new("rules.yaml");
    let snapshot = analyze(
        WorkspaceSnapshot {
            files: vec![
                SourceFile::local(FileId::new("rules.awp"), "rules.awp", RULES, 1),
                SourceFile::local(file.clone(), "rules.yaml", rules, 1),
            ],
            policies: vec![PolicyProjection {
                id,
                title: "Base".into(),
                scope: Scope::Workspace,
                file: file.clone(),
                rules_file: file.clone(),
                tests_file: None,
                native_checker: "awp".into(),
                shared_in_loadouts: Vec::new(),
                rules: vec![rule],
                test_cases: Vec::new(),
                extends: Vec::new(),
                exclude_rules: Vec::new(),
                override_rules: Vec::new(),
                inherited: Vec::new(),
            }],
            ..WorkspaceSnapshot::default()
        },
        &NoAttachments,
    );
    let references = snapshot.references.iter();
    references
        .filter(|item| item.span.file == file)
        .map(|item| {
            let text = &rules[item.span.start_byte..item.span.end_byte];
            (item.span.start_byte, text.to_owned())
        })
        .collect()
}

#[test]
fn a_tenet_reference_points_into_the_tenets_list() {
    let names = "Check, 'principle:Trim'";
    for rules in [
        format!(
            "rules:\n  - id: one\n    description: \"Check it, tenets: [Check, principle:Trim]\"\n    # tenets: [Check]\n    tenets: [{names}]\n"
        ),
        format!("rules:\n  - {{id: one, description: Check principle:Trim, tenets: [{names}]}}\n"),
        format!(
            "rules:\n  - tenets: [{names}]\n    description: Check principle:Trim\n    id: one\n"
        ),
        format!(
            "{{\"rules\": [{{\"id\": \"one\", \"description\": \"Check principle:Trim\", \"tenets\": [{names}]}}]}}"
        ),
        format!(
            "rules:\n  - id: other\n    tenets: [CheckAll]\n  - id: one\n    description: |\n      tenets: [Check, principle:Trim]\n    tenets: [CheckAll, x.Check, {names}]\n"
        ),
    ] {
        let start = rules.rfind(names).unwrap();
        let expected = [
            (start, "Check".to_owned()),
            (start + "Check, 'principle:".len(), "Trim".to_owned()),
        ];
        assert_eq!(tenet_texts(&rules), expected, "{rules}");
        for end in 0..rules.len() {
            tenet_texts(&rules[..end]);
        }
    }
    let block = "rules:\n  - id: one\n    description: Check principle:Trim\n    tenets:\n    - Check\n    - principle:Trim\n  - id: two\n    tenets: [Check]\n";
    let start = block.find("- Check").unwrap() + 2;
    let trim = block.rfind("Trim").unwrap();
    assert_eq!(
        tenet_texts(block),
        [(start, "Check".into()), (trim, "Trim".into())]
    );
}
