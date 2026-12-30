use awp_core::*;
use awp_lang::*;

fn workspace(sources: &[&str], resolver: &dyn AttachmentResolver) -> WorkspaceSnapshot {
    let files = sources
        .iter()
        .enumerate()
        .map(|(index, text)| {
            let path = format!("{index}.awp");
            SourceFile::local(FileId::new(&path), path, *text, 1)
        })
        .collect();
    analyze(
        WorkspaceSnapshot {
            files,
            ..Default::default()
        },
        resolver,
    )
}

#[test]
fn only_approved_rules_and_their_companions_reach_a_skill() {
    for status in [
        "status proposed",
        "status experimental",
        "",
        "status deprecated",
    ] {
        let source = format!(
            r#"module base
premise Trial "Trial" {{ {status} priority 5 confidence 4 review_when "Next release" when_false "Never" }}
premise Known "Fact" {{ status accepted when_false "False" }}
principle Both from all Trial Known {{ status accepted rule "Blocked support" }}
principle Choice from any Trial Known {{ status accepted rule "Allowed choice" }}
principle Only from any Trial {{ status accepted rule "Blocked choice" }}
principle Draft from Known {{ {status} priority 5 confidence 5 review_when "After launch" rule "Blocked draft" ref "draft.md" }}
principle Free {{ standalone status accepted rule "Allowed standalone" }}
skill Check : rule {{ trigger "Check" use Both Choice Only Draft Free }}
"#
        );
        let snapshot = workspace(&[&source], &Files);
        assert_eq!(snapshot.stats.error_count, 0, "{:?}", snapshot.diagnostics);
        let skill = &snapshot.compiled_skills[0];
        assert!(!skill.markdown.contains("Blocked"));
        assert!(
            skill.markdown.contains("Allowed choice")
                && skill.markdown.contains("Allowed standalone")
        );
        assert!(skill.attachments.is_empty());
        let omitted: Vec<_> = skill
            .omitted_not_approved
            .iter()
            .map(|id| snapshot.principle(id).unwrap().symbol.as_str())
            .collect();
        assert_eq!(omitted, ["Both", "Draft", "Only"]);
        assert_eq!(
            compile_skill(&snapshot, &skill.skill_id, None).as_ref(),
            Some(skill)
        );
        assert!(snapshot.diagnostics.iter().any(|d| matches!(&d.code, DiagnosticCode::UnapprovedGrounding {symbol, ..} if symbol == "Both")));
        assert_eq!(
            snapshot
                .diagnostics
                .iter()
                .any(|d| matches!(d.code, DiagnosticCode::UnspecifiedStatus { .. })),
            status.is_empty()
        );
        let draft = snapshot.principle(&skill.omitted_not_approved[1]).unwrap();
        assert_eq!(
            (
                draft.priority,
                draft.confidence,
                draft.review_when.as_deref()
            ),
            (Some(5), Some(5), Some("After launch"))
        );
    }
}

struct Files;

impl AttachmentResolver for Files {
    fn resolve(&self, _: &SourceFile, path: &str) -> Option<String> {
        (path == "draft.md").then(|| "a".repeat(64))
    }
}

#[test]
fn a_missing_reference_points_to_the_principle_and_never_becomes_a_link() {
    let snapshot = workspace(
        &[r#"
module base
premise Fact "Fact" { status accepted when_false "False" }
principle Verify from Fact { status accepted rule "Verify." ref "absent.md" }
skill Check : rule { trigger "Check" use Verify }
"#],
        &NoAttachments,
    );
    assert_eq!(snapshot.stats.error_count, 1);
    let diagnostic = &snapshot.diagnostics[0];
    assert_eq!(diagnostic.span, snapshot.principles[0].span);
    assert_eq!(
        diagnostic.code,
        DiagnosticCode::MissingAttachment {
            path: "absent.md".into()
        }
    );
    let compiled = &snapshot.compiled_skills[0];
    assert!(compiled.attachments.is_empty());
    assert!(!compiled.markdown.contains("absent.md"));
}

struct NoReads;

impl AttachmentResolver for NoReads {
    fn resolve(&self, _: &SourceFile, path: &str) -> Option<String> {
        panic!("Unsafe path reached the resolver: {path}");
    }
}

#[test]
fn both_companion_fields_reject_unsafe_destinations_before_reading() {
    for path in [
        "",
        "../secret.md",
        "docs/../secret.md",
        "/secret.md",
        "C:/secret.md",
        r"..\secret.md",
        "SKILL.md",
        "graph.json",
        ".awp-manifest.json",
    ] {
        let text = format!(
            r#"
module base
premise Fact "Fact" {{ status accepted when_false "False" }}
principle Verify from Fact {{ status accepted rule "Verify." ref {path:?} }}
skill Check : rule {{ trigger "Check" use Verify attach {path:?} }}
"#
        );
        let snapshot = workspace(&[&text], &NoReads);
        assert_eq!(snapshot.diagnostics.len(), 2, "{path}");
        for diagnostic in snapshot.diagnostics {
            assert_eq!(
                diagnostic.code,
                DiagnosticCode::MissingAttachment { path: path.into() }
            );
        }
    }
}

#[test]
fn a_bundle_and_principle_cannot_share_a_use_name_even_when_qualified() {
    let snapshot = workspace(
        &[
            r#"
module base
premise Fact "Fact" { status accepted when_false "False" }
principle ReviewDraft from Fact { status accepted rule "Review." }
bundle review-draft {}
skill Local : rule { trigger "Check" use ReviewDraft }
"#,
            r#"module guide loadout Team { use base.ReviewDraft include base.Local }"#,
        ],
        &NoAttachments,
    );
    let duplicates: Vec<_> = snapshot
        .diagnostics
        .iter()
        .filter_map(|d| match &d.code {
            DiagnosticCode::DuplicateSymbol { symbol } => Some(symbol.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        duplicates,
        ["review-draft", "ReviewDraft", "base.ReviewDraft"]
    );
    assert!(snapshot.skills[0].use_principles.is_empty());
    assert!(snapshot.skills[0].use_bundles.is_empty());
    assert!(snapshot.loadouts[0].use_principles.is_empty());
    assert!(snapshot.loadouts[0].use_bundles.is_empty());
}

#[test]
fn output_collisions_point_to_the_skill_for_both_standalone_and_loadout_paths() {
    let snapshot = workspace(
        &[
            r#"module a skill ReviewDraft : rule { trigger "Check" }"#,
            r#"module b skill review-draft : rule { trigger "Proof" }
        loadout Team { include a.ReviewDraft, review-draft }"#,
        ],
        &NoAttachments,
    );
    let mut collisions = Vec::new();
    for diagnostic in &snapshot.diagnostics {
        assert_eq!(diagnostic.span, snapshot.skills[1].span);
        if let DiagnosticCode::DuplicateSymbol { symbol } = &diagnostic.code {
            collisions.push(symbol.as_str());
        }
    }
    assert_eq!(
        collisions,
        ["review-draft/SKILL.md", "team/review-draft/SKILL.md"]
    );
}

#[test]
fn incomplete_skills_report_the_required_field_before_compilation() {
    for (kind, input, field) in [
        ("rule", "", "trigger"),
        ("rule", r#"trigger "  ""#, "trigger"),
        ("prompt", r#"trigger "Ask""#, "body"),
        ("reference", r#"trigger "Read" body " ""#, "body"),
        ("template", r#"trigger "Fill""#, "body"),
        ("workflow", r#"trigger "Run""#, "phase"),
        ("router", r#"trigger "Choose""#, "route"),
    ] {
        let text = format!("module demo skill Incomplete : {kind} {{ {input} }}");
        let snapshot = workspace(&[&text], &NoAttachments);
        assert!(
            matches!(&snapshot.diagnostics[..], [Diagnostic {
            code: DiagnosticCode::InvalidSkillKindField { field: name, .. },
            severity: DiagnosticSeverity::Error, ..
        }] if name == field),
            "{text}: {:?}",
            snapshot.diagnostics
        );
        assert!(snapshot.compiled_skills.is_empty());
    }
}

#[test]
fn a_prompt_cannot_silently_discard_fields_even_when_a_reference_is_unresolved() {
    let snapshot = workspace(
        &[r#"
module demo
skill Ask : prompt {
  trigger "Ask" body "Ask."
  goal "A goal" use Missing drop Missing prove Missing
  attach "table.csv" phase 1 Go { "Go." }
  route "Read" -> invoke Missing escalate "Ask again." note "Extra" { "A note." }
}
"#],
        &NoAttachments,
    );
    let mut invalid: Vec<_> = snapshot
        .diagnostics
        .iter()
        .filter_map(|d| match &d.code {
            DiagnosticCode::InvalidSkillKindField {
                kind: SkillKind::Prompt,
                field,
            } => Some(field.as_str()),
            _ => None,
        })
        .collect();
    invalid.sort();
    assert_eq!(
        invalid,
        [
            "attach", "drop", "escalate", "goal", "note", "phase", "prove", "route", "use"
        ]
    );
    assert!(snapshot.compiled_skills.is_empty());
}

#[test]
fn avoid_fixes_escape_quoted_prose_and_skip_the_unrendered_side_of_a_preference() {
    let snapshot = workspace(
        &[r#"
module demo
term Better { label "new \"label\"\\name\nnext\tword" definition "New label." avoid "old" }
premise Fact "Fact" { status accepted when_false "False" }
principle Visible from Fact { status accepted rule "Prefer." prefers "old" over "old" }
principle Hidden from Fact { status accepted rule "Prefer." prefers "old" over "old" frame positive }
skill Choose : router {
  title "old"
  trigger "Choose"
  description "old"
  route "old" -> invoke Write
}
skill Write : rule { trigger "Write" use Visible, Hidden body """old!""" }
"#],
        &NoAttachments,
    );
    assert_eq!(
        snapshot.stats.warning_count, 7,
        "{:?}",
        snapshot.diagnostics
    );
    let mut rewritten = snapshot.files[0].content.clone();
    for diagnostic in snapshot.diagnostics.iter().rev() {
        let fix = diagnostic.quick_fix.as_ref().unwrap();
        assert_eq!(
            &snapshot.files[0].content[fix.span.start_byte..fix.span.end_byte],
            "old"
        );
        rewritten.replace_range(fix.span.start_byte..fix.span.end_byte, &fix.replacement);
    }
    let edited = workspace(&[&rewritten], &NoAttachments);
    assert!(edited.diagnostics.is_empty(), "{:?}", edited.diagnostics);
    let label = &edited.terms[0].label;
    let router = &edited.skills[0];
    assert_eq!(&router.title, label);
    assert_eq!(router.description.as_ref(), Some(label));
    assert_eq!(&router.routes[0].when, label);
    assert_eq!(edited.skills[1].body, Some(format!("{label}!")));
    for principle in &edited.principles {
        assert_eq!(principle.prefers.as_ref(), Some(label));
        let expected = match principle.frame {
            FramingMode::PositiveOnly => "old",
            FramingMode::Balanced => label,
        };
        assert_eq!(principle.over.as_deref(), Some(expected));
    }
}
