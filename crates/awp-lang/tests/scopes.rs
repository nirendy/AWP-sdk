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
