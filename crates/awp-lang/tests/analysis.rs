use awp_core::*;
use awp_lang::*;

fn source(path: &str, content: &str) -> SourceFile {
    SourceFile::local(FileId::new(path), path, content, 1)
}

fn run(text: &str) -> WorkspaceSnapshot {
    analyze(
        WorkspaceSnapshot {
            files: vec![source("edit.awp", text)],
            ..Default::default()
        },
        &NoAttachments,
    )
}

fn slice<'a>(snapshot: &'a WorkspaceSnapshot, span: &Span) -> &'a str {
    &snapshot.file(&span.file).unwrap().content[span.start_byte..span.end_byte]
}

#[test]
fn losing_one_premise_weakens_alternatives_and_propagates_the_strongest_path_after_drops() {
    let snapshot = run(r#"
module demo
premise A "A" { when_false "No A" }
premise B "B" { when_false "No B" }
principle Both from all A B { rule "Together." }
principle Either from any A, B { rule "Either." }
principle Single from any A { rule "Single." }
bundle Inner { use Both Either }
bundle Outer { use Inner }
skill Review : rule { trigger "Edit" use Outer drop Both }
skill Detached : rule { trigger "Other" use Inner drop Either, Both }
workflow Run { step 1 Go { title "Start" skill Review } }
guard Check { prevents "An error" mode block runs_at "start" serves Either, Both }
loadout Team { include Review }
"#);
    assert_eq!(snapshot.stats.error_count, 0, "{:?}", snapshot.diagnostics);
    let premise = PremiseId::new("demo#premise:a");
    let report = what_if_false(&snapshot, &premise);
    assert_eq!(snapshot.falsification_for(&premise), Some(&report));
    let item = |symbol| report.items.iter().find(|i| i.label == symbol).unwrap();
    assert_eq!(item("Single").severity, ImpactSeverity::Falls);
    assert_eq!(item("Both").severity, ImpactSeverity::Falls);
    assert_eq!(item("Check").severity, ImpactSeverity::Falls);
    assert_eq!(item("Either").severity, ImpactSeverity::Weakened);
    assert_eq!(item("Review").severity, ImpactSeverity::Weakened);
    assert_eq!(item("Team").severity, ImpactSeverity::Weakened);
    assert_eq!(
        item("Run")
            .path
            .iter()
            .map(AnyEntityId::as_str)
            .collect::<Vec<_>>(),
        [
            "demo#premise:a",
            "demo#principle:either",
            "demo#bundle:inner",
            "demo#bundle:outer",
            "demo#skill:review",
            "demo#workflow:run"
        ]
    );
    assert!(!report.items.iter().any(|item| item.label == "Detached"));
    assert_eq!((report.falls_count, report.weakened_count), (5, 4));
}

#[test]
fn rename_replaces_only_the_name_after_a_unicode_module_and_preserves_source_offsets() {
    let owner = source(
        "z.awp",
        "module tést\npremise Résumé \"Old\" { when_false \"Expired\" }",
    );
    let consumer = source(
        "a.awp",
        "module ideas\nprinciple Édit from tést.Résumé { rule \"Edit\" }",
    );
    let snapshot = analyze(
        WorkspaceSnapshot {
            files: vec![owner, consumer],
            ..Default::default()
        },
        &NoAttachments,
    );
    let id = AnyEntityId::from(PremiseId::new("tést#premise:résumé"));
    let declaration = &snapshot.symbol(&id).unwrap().span;
    let reference = &snapshot.references_for(&id).next().unwrap().span;
    assert_eq!(slice(&snapshot, declaration.as_ref().unwrap()), "Résumé");
    assert_eq!(slice(&snapshot, reference), "Résumé");
    assert_eq!(
        (reference.start_line, reference.start_col, reference.end_col),
        (2, 26, 32)
    );
    assert_eq!(
        reference.start_byte,
        "module ideas\nprinciple Édit from tést.".len()
    );
    let mut changed = snapshot.file(&reference.file).unwrap().content.clone();
    changed.replace_range(reference.start_byte..reference.end_byte, "Draft");
    assert!(changed.contains("from tést.Draft {"));
    assert_eq!(
        slice(&snapshot, &snapshot.premises[0].span),
        "premise Résumé \"Old\" { when_false \"Expired\" }"
    );
}

#[test]
fn imported_entities_bind_before_awp_declarations_and_keep_yaml_available_for_navigation() {
    let yaml = source("base.yaml", "key: Existing\nvalue: External");
    let premise = Premise {
        priority: Default::default(),
        confidence: Default::default(),
        review_by: None,
        review_when: None,
        id: PremiseId::new("base#premise:existing"),
        module: ModuleId::new("base"),
        symbol: "Existing".into(),
        statement: "External".into(),
        when_false: Some("Obsolete".into()),
        status: PremiseStatus::Accepted,
        owner: None,
        span: Span {
            file: yaml.id.clone(),
            start_byte: 0,
            end_byte: yaml.content.len(),
            start_line: 1,
            start_col: 1,
            end_line: 2,
            end_col: 16,
        },
    };
    let local = source(
        "guide.awp",
        "module guide\nprinciple Keep from base.Existing { status accepted rule \"Keep it.\" }",
    );
    let duplicate = source("dup.awp", "module base premise Existing \"Shadow\" {}");
    let seed = WorkspaceSnapshot {
        root_path: Some("project".into()),
        files: vec![yaml.clone(), local, duplicate],
        premises: vec![premise.clone()],
        ..Default::default()
    };
    let snapshot = analyze(seed, &NoAttachments);
    assert_eq!(snapshot.root_path.as_deref(), Some("project"));
    assert_eq!(snapshot.file(&yaml.id), Some(&yaml));
    assert_eq!(snapshot.premises, std::slice::from_ref(&premise));
    assert_eq!(
        snapshot.principles[0].from,
        std::slice::from_ref(&premise.id)
    );
    assert_eq!(
        slice(
            &snapshot,
            snapshot
                .symbol(&premise.id.into())
                .unwrap()
                .span
                .as_ref()
                .unwrap()
        ),
        "Existing"
    );
    assert!(matches!(
        snapshot.diagnostics.as_slice(),
        [Diagnostic {
            code: DiagnosticCode::DuplicateSymbol { .. },
            ..
        }]
    ));
}

#[test]
fn avoid_fixes_apply_to_prose_only_with_exact_byte_ranges_after_escapes_and_indentation() {
    let snapshot = run(r#"
module demo
term Sample { label "Example" definition "old" avoid "old" "bad label" }
premise A "old" { status accepted when_false "old" }
principle B from A { status accepted rule "old" }
skill Review : workflow {
  trigger "hold oldish old_tag, Éé\nOLD"
  goal "old"
  phase 1 Write { "old" exit "old" }
  note "Title" { "OLD" "Bad Label" }
  escalate "old"
  body """
    Édit
      OLD!
    """
}
workflow Check { goal "old" step 1 Go { title "old" manual } }
"#);
    assert_eq!(snapshot.stats.error_count, 0, "{:?}", snapshot.diagnostics);
    let mut rewritten = snapshot.files[0].content.clone();
    let mut matches = Vec::new();
    for d in snapshot.diagnostics.iter().rev() {
        let fix = d.quick_fix.as_ref().unwrap();
        assert_eq!(fix.span, d.span);
        assert_eq!(
            fix.kind,
            QuickFixKind::ReplaceAvoidTerm {
                preferred: "Example".into()
            }
        );
        assert!(matches!(d.code, DiagnosticCode::GlossaryAvoidTerm { .. }));
        let matched = slice(&snapshot, &fix.span);
        matches.push(matched);
        if rewritten[fix.span.end_byte..].starts_with('!') {
            assert_eq!(fix.span.start_line, 14);
            assert_eq!((fix.span.start_col, fix.span.end_col), (7, 10));
        }
        rewritten.replace_range(fix.span.start_byte..fix.span.end_byte, &fix.replacement);
    }
    assert_eq!(matches.len(), 11);
    assert!(matches.contains(&"Bad Label"));
    assert!(rewritten.contains("hold oldish old_tag, Éé\\nExample"));
    assert!(rewritten.contains("      Example!"));
    assert!(run(&rewritten).diagnostics.is_empty());
}

#[test]
fn cycles_terminate_and_report_closed_paths_for_bundles_and_workflow_transitions() {
    let snapshot = run(r#"
module demo
bundle First { use Second }
bundle Second { use First }
skill Test : rule { trigger "Test" use First }
workflow Loop {
  step 1 Start { title "Start" next End }
  step 2 End { title "End" next Start Unknown }
}
"#);
    let cycles: Vec<_> = snapshot
        .diagnostics
        .iter()
        .filter_map(|diagnostic| match &diagnostic.code {
            DiagnosticCode::CycleDetected { symbols } => Some(symbols),
            _ => None,
        })
        .collect();
    assert_eq!(cycles.len(), 2);
    assert!(
        cycles
            .iter()
            .all(|path| path.len() == 3 && path.first() == path.last())
    );
    assert!(snapshot.diagnostics.iter().any(
        |d| matches!(&d.code, DiagnosticCode::UnresolvedSymbol {symbol} if symbol == "Unknown")
    ));
}

#[test]
fn canonical_collisions_and_kind_errors_do_not_create_phantom_references() {
    let snapshot = run(r#"
module demo
premise ShortRun "A" {}
premise short-run "B" {}
outcome Test { check "Verify" evidence verdict }
principle Bad from Test Unnamed { rule "No support." }
skill Tiny : prompt { trigger "Run" phase 1 Execute { "Run" } body "Run." }
"#);
    let found = |predicate: fn(&DiagnosticCode) -> bool| {
        snapshot.diagnostics.iter().any(|d| predicate(&d.code))
    };
    assert!(found(
        |c| matches!(c, DiagnosticCode::DuplicateSymbol { symbol } if symbol == "short-run")
    ));
    assert!(found(|c| matches!(
        c,
        DiagnosticCode::WrongSymbolKind {
            actual: SymbolKind::Outcome,
            expected: SymbolKind::Premise,
            ..
        }
    )));
    assert!(found(
        |c| matches!(c, DiagnosticCode::UnresolvedSymbol { symbol } if symbol == "Unnamed")
    ));
    assert!(found(|c| matches!(
        c,
        DiagnosticCode::UngroundedPrinciple { .. }
    )));
    assert!(found(
        |c| matches!(c, DiagnosticCode::InvalidSkillKindField { kind: SkillKind::Prompt, field } if field == "phase")
    ));
    assert!(snapshot.references.is_empty());
    assert!(
        snapshot
            .diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Warning
                && matches!(d.code, DiagnosticCode::MissingFalsifier { .. }))
    );
}

#[test]
fn profile_counts_each_trigger_once_and_missing_companions_never_become_links() {
    let snapshot = run(r#"
module demo
skill Spec : reference { trigger "Résumé" body "A long body to consult on demand." attach "absent.md" }
loadout A { include Spec }
loadout B { include Spec }
profile Exact { harness "local" include A B always_on_budget 2 }
profile Tight { harness "local" include A B always_on_budget 1 }
"#);
    let compiled = snapshot.compiled_skill(&snapshot.skills[0].id).unwrap();
    assert!(!compiled.markdown.contains("absent.md"));
    assert!(!snapshot.skills[0].attachments[0].exists);
    assert!(compiled.attachments.is_empty());
    assert_eq!(snapshot.stats.total_trigger_tokens, 2);
    assert_eq!(
        snapshot.stats.total_body_tokens,
        compiled.budget.body_tokens
    );
    assert!(
        snapshot
            .diagnostics
            .iter()
            .any(|d| matches!(d.code, DiagnosticCode::MissingAttachment { .. }))
    );
    assert!(snapshot.diagnostics.iter().any(
        |d| matches!(&d.code, DiagnosticCode::BudgetExceeded {
        profile_id, actual_tokens: 2, limit_tokens: 1
    } if profile_id.as_str() == "demo#profile:tight")
    ));
    assert_eq!(snapshot.diagnostics.len(), 2);
}

#[test]
fn malformed_strings_and_missing_fields_do_not_hide_the_next_declaration() {
    let bad = "module demo\nskill Bad : prompt { trigger \"missing\n}\noutcome Test { check \"Result\" }\nterm Good { definition \"OK\" }";
    let parsed = parse(&source("demo.awp", bad));
    assert_eq!(parsed.module, Some(ModuleId::new("demo")));
    assert!(parsed.diagnostics.iter().any(|d| matches!(d.code, DiagnosticCode::SyntaxError { .. }) && d.span.start_line == 2));
    assert!(parsed.diagnostics.iter().any(|d| matches!(d.code, DiagnosticCode::SyntaxError { .. }) && d.span.start_line == 4));
    assert_eq!(run(bad).terms[0].symbol, "Good");
    assert!(
        parse(&source("no-header.awp", "term Unexpected {}"))
            .module
            .is_none()
    );
}

#[test]
fn a_missing_route_target_does_not_hide_a_misplaced_route() {
    let snapshot = run(r#"
module demo
skill Bad : rule { trigger "Pick" route "Choose" -> invoke Absent }
"#);
    assert!(snapshot.diagnostics.iter().any(
        |d| matches!(&d.code, DiagnosticCode::InvalidSkillKindField {
        kind: SkillKind::Rule, field
    } if field == "route")
    ));
    assert!(snapshot.diagnostics.iter().any(
        |d| matches!(&d.code, DiagnosticCode::UnresolvedSymbol {
        symbol
    } if symbol == "Absent")
    ));
}

#[test]
fn imported_links_can_target_local_declarations_but_dangling_imports_are_reported() {
    let imported = source("checks.yaml", "guard: Check");
    let guard = Guard {
        priority: None,
        status: PremiseStatus::Unspecified,
        confidence: None,
        review_by: None,
        review_when: None,
        baseline: None,
        serves_tenets: Default::default(),
        tensions_tenets: Default::default(),
        id: GuardId::new("base#guard:check"),
        symbol: "Check".into(),
        module: ModuleId::new("base"),
        prevents: "Bad changes".into(),
        mode: GuardMode::Audit,
        runs_at: "review".into(),
        check: None,
        serves: vec![PrincipleId::new("demo#principle:local")],
        tensions: vec![PrincipleId::new("demo#principle:missing")],
        span: Span {
            file: imported.id.clone(),
            start_byte: 0,
            end_byte: imported.content.len(),
            start_line: 1,
            start_col: 1,
            end_line: 1,
            end_col: 13,
        },
    };
    let local = source(
        "local.awp",
        r#"module demo
premise Check "Run a check" { status accepted when_false "No check" }
principle Local from Check { status accepted rule "Read the results." }"#,
    );
    let snapshot = analyze(
        WorkspaceSnapshot {
            files: vec![local, imported],
            guards: vec![guard],
            ..Default::default()
        },
        &NoAttachments,
    );
    assert!(
        matches!(snapshot.diagnostics.as_slice(), [Diagnostic {code: DiagnosticCode::UnresolvedSymbol { symbol }, ..}] if symbol == "demo#principle:missing")
    );
}

#[test]
fn exporting_local_work_excludes_unrelated_imports_and_retains_transitive_dependencies() {
    let mut vault = run(r#"
module base
premise Fact "Fact" { status accepted when_false "False" }
principle Keep from Fact { status accepted rule "Keep." }
principle Unused from Fact { status accepted rule "Unrelated." }
guard Private { prevents "A mistake" mode warn runs_at "start" serves Keep }
"#);
    let yaml = source("base.yaml", &vault.files[0].content);
    vault.premises[0].span.file = yaml.id.clone();
    for principle in &mut vault.principles {
        principle.span.file = yaml.id.clone();
    }
    vault.guards[0].span.file = yaml.id.clone();
    let mut seed = WorkspaceSnapshot {
        files: vec![yaml],
        premises: vault.premises,
        principles: vault.principles,
        guards: vault.guards,
        ..Default::default()
    };
    let all = compile_graph_json(&seed);
    assert_eq!(all["nodes"].as_array().unwrap().len(), 4);
    seed.files.push(source(
        "local.awp",
        r#"
module local
skill Check : rule { trigger "Check" use base.Keep }
term Local { definition "Local." }
"#,
    ));
    let snapshot = analyze(seed, &NoAttachments);
    assert!(
        snapshot.diagnostics.is_empty(),
        "{:?}",
        snapshot.diagnostics
    );
    let graph = compile_graph_json(&snapshot);
    let ids: Vec<_> = graph["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| node["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "base#premise:fact",
            "base#principle:keep",
            "local#term:local",
            "local#skill:check"
        ]
    );
    assert_eq!(graph["edges"].as_array().unwrap().len(), 2);
    assert!(!graph.to_string().contains("private"));
    assert!(!graph.to_string().contains("unused"));
}
