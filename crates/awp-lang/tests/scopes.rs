use awp_core::*;
use awp_lang::{NoAttachments, analyze};

fn source(path: &str, scope: &Scope, content: &str) -> SourceFile {
    let mut file = SourceFile::local(FileId::new(path), path, content, 1);
    file.scope = scope.clone();
    file
}

#[test]
fn only_global_and_workspace_glossaries_warn_outside_their_scope() {
    let scopes = [
        ("universal", Scope::Global),
        ("shared", Scope::Workspace),
        (
            "alpha",
            Scope::Project(ProjectId::new("demo#project:alpha")),
        ),
        ("beta", Scope::Project(ProjectId::new("demo#project:beta"))),
        (
            "editor",
            Scope::Adviser(AdviserId::new("demo#adviser:editor")),
        ),
        ("team", Scope::Loadout(LoadoutId::new("demo#loadout:team"))),
    ];
    let mut seed = WorkspaceSnapshot::default();
    for (name, scope) in &scopes {
        seed.files.push(source(
            &format!("{name}/glossary.awp"),
            scope,
            &format!(r#"module {name} term Preferred {{ definition "Word" avoid "{name}" }}"#),
        ));
        seed.files.push(source(
            &format!("{name}/rules.awp"),
            scope,
            &format!(r#"module {name} skill {name} : rule {{ trigger "universal shared alpha beta editor team" }}"#),
        ));
    }
    let snapshot = analyze(seed, &NoAttachments);
    assert_eq!(snapshot.stats.error_count, 0, "{:?}", snapshot.diagnostics);
    for (name, scope) in scopes {
        let file = FileId::new(format!("{name}/rules.awp"));
        let warnings: Vec<_> = snapshot
            .diagnostics_for_file(&file)
            .map(|d| {
                let DiagnosticCode::GlossaryAvoidTerm { avoided, .. } = &d.code else {
                    panic!("{d:?}");
                };
                avoided.as_str()
            })
            .collect();
        let mut expected = vec!["universal", "shared"];
        if !matches!(scope, Scope::Global | Scope::Workspace) {
            expected.push(name);
        }
        assert_eq!(warnings, expected, "{scope:?}");
        assert_eq!(snapshot.symbols_in_scope(&scope).count(), 2);
    }
}

#[test]
fn missing_workflow_phases_reject_awp_skills_but_not_markdown_imports() {
    let scope = Scope::Adviser(AdviserId::new("demo#adviser:editor"));
    let markdown = source("edit/SKILL.md", &scope, "Edit a draft.");
    let skill = Skill {
        extends: None,
        inherited: Vec::new(),
        id: SkillId::new("catalog#skill:edit"),
        symbol: "Edit".into(),
        module: ModuleId::new("catalog"),
        kind: SkillKind::Workflow,
        title: "Edit".into(),
        trigger: String::new(),
        description: None,
        goal: None,
        use_principles: vec![],
        use_bundles: vec![],
        drop_principles: vec![],
        outcomes: vec![],
        phases: vec![],
        routes: vec![],
        escalations: vec![],
        attachments: vec![],
        notes: vec![],
        body: Some(markdown.content.clone()),
        span: Span {
            file: markdown.id.clone(),
            start_byte: 0,
            end_byte: markdown.content.len(),
            start_line: 1,
            start_col: 1,
            end_line: 1,
            end_col: markdown.content.len() + 1,
        },
    };
    let local = source(
        "check.awp",
        &scope,
        r#"module demo skill Check : workflow { trigger "Check" }"#,
    );
    let snapshot = analyze(
        WorkspaceSnapshot {
            files: vec![markdown, local.clone()],
            skills: vec![skill.clone()],
            ..Default::default()
        },
        &NoAttachments,
    );
    assert_eq!(snapshot.skill(&skill.id), Some(&skill));
    assert_eq!(snapshot.symbol(&skill.id.into()).unwrap().scope, scope);
    assert!(
        matches!(
            snapshot.diagnostics.as_slice(),
            [Diagnostic {
                code: DiagnosticCode::InvalidSkillKindField { field, .. },
                span,
                ..
            }] if span.file == local.id && field == "phase"
        ),
        "{:?}",
        snapshot.diagnostics
    );
}

#[test]
fn identical_glossary_spellings_report_the_term_in_the_matching_project() {
    let mut seed = WorkspaceSnapshot::default();
    for name in ["alpha", "beta"] {
        let scope = Scope::Project(ProjectId::new(format!("demo#project:{name}")));
        seed.files.push(source(
            &format!("{name}.awp"),
            &scope,
            &format!(r#"module {name} term Plain {{ definition "Clear" avoid "simple" }} skill {name} : rule {{ trigger "simple" }}"#),
        ));
    }
    let snapshot = analyze(seed, &NoAttachments);
    assert_eq!(snapshot.diagnostics.len(), 2, "{:?}", snapshot.diagnostics);
    for name in ["alpha", "beta"] {
        let file = FileId::new(format!("{name}.awp"));
        let diagnostic = snapshot.diagnostics_for_file(&file).next().unwrap();
        assert_eq!(
            diagnostic.code,
            DiagnosticCode::GlossaryAvoidTerm {
                term_id: TermId::new(format!("{name}#term:plain")),
                avoided: "simple".into(),
                preferred: "Plain".into(),
            }
        );
    }
}

#[test]
fn inactive_rules_and_defined_labels_do_not_flag_prose() {
    let file = source(
        "terms.awp",
        &Scope::Global,
        r#"module terms
term Draft { definition "Idea" avoid "early" }
term Word { label "Token" definition "Name" }
term Standard { definition "Name" avoid "token" "old" }
"#,
    );
    let mut seed = analyze(
        WorkspaceSnapshot {
            files: vec![file],
            ..Default::default()
        },
        &NoAttachments,
    );
    seed.terms
        .iter_mut()
        .find(|t| t.symbol == "Draft")
        .unwrap()
        .status = Some("Proposed".into());
    seed.files[0].path = "terms.yaml".into();
    seed.files.push(source(
        "use.awp",
        &Scope::Global,
        r#"module sample
premise A "Example" { when_false "Changed" }
principle B from A { rule "early token old" }
skill Read : rule { trigger "early token old" }
workflow Check { goal "early token old" step 1 Go { title "old" manual } }
"#,
    ));
    let snapshot = analyze(seed, &NoAttachments);
    let warnings: Vec<_> = snapshot
        .diagnostics
        .iter()
        .filter_map(|d| match &d.code {
            DiagnosticCode::GlossaryAvoidTerm { avoided, .. } => {
                Some((d.span.start_line, avoided.as_str()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(warnings, [(3, "old"), (4, "old"), (5, "old"), (5, "old")]);
    let mut imported = snapshot;
    imported.diagnostics.clear();
    let file = imported
        .files
        .iter_mut()
        .find(|f| f.id.as_str() == "use.awp")
        .unwrap();
    file.path = "use.yaml".into();
    file.id = FileId::new("use.yaml");
    let flow = &mut imported.workflows[0];
    flow.span.file = file.id.clone();
    flow.steps[0].span.file = file.id.clone();
    imported.skills[0].span.file = file.id.clone();
    imported.principles[0].span.file = file.id.clone();
    let snapshot = analyze(imported, &NoAttachments);
    let warnings: Vec<_> = snapshot
        .diagnostics
        .iter()
        .filter(|d| matches!(d.code, DiagnosticCode::GlossaryAvoidTerm { .. }))
        .map(|d| d.span.start_line)
        .collect();
    assert_eq!(warnings, [3, 4]);
}
