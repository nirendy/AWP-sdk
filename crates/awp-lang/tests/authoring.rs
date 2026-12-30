use awp_core::*;
use awp_lang::*;

const FOUNDATION: &str = r#"
module base
premise Drift "Instructions can go stale." {
  when_false "All examples match the latest release."
  status accepted owner "Editors"
}
premise Audience { status accepted statement "Readers need context." when_false "The task is self-contained." }
principle Verify from all Drift, Audience {
  status accepted rule "Check the example." prefers "a live run" over "an old transcript"
  frame positive ref "review.md"
}
principle Clarify from any Drift Audience { status accepted rule "Define new terms." }
outcome Proof { check "Record the result." evidence command_output }
bundle Checks { use Verify prove Proof }
bundle Review { use Checks Clarify }
term Sample { definition "A representative case." avoid "specimen", "dummy" }
guard VerifyExamples {
  prevents "Stale examples" mode warn runs_at "review" check "run"
  serves Verify tensions Clarify
}
"#;

const GUIDE: &str = r#"
module guide
skill Summarize : prompt {
  title "Unneeded title" trigger "Summarize: \"draft\""
  body "Keep one line.\nUse \"quotes\" and \\paths.\t\n\n"
}
skill ReviewDraft : rule { trigger "Review a draft" use base.Checks }
skill Publish : workflow {
  trigger "Publish a draft" prove base.Proof
  phase 2 Send { "Send the draft." exit "Receipt saved." }
  phase 1 Read { "Read the draft." exit "Ready." }
}
skill Direct : router {
  trigger "Choose a task"
  route "A short draft" -> invoke Summarize
  route "A layout" -> consult Table
  route "Release day" -> tell_user Publish
  escalate "Ask the editor."
  note "Timing" { "Use local dates." "Include the year." }
}
skill Table : reference {
  trigger "Check the table"
  body """
    | Key | Value |
    | --- | --- |
    | A | 1 |

      Indented detail
    """
  attach "data.csv"
}
skill Form : template {
  trigger "Create a form" body """Title: {{title}}
  Text: {{body}}""" attach "data.csv"
}
workflow Release {
  title "Release a guide" goal "Publish the guide."
  step 2 Confirm { title "Confirm release" manual }
  step 1 Write { title "Write a draft" skill Publish next Confirm }
  use base.Verify from base.Audience
}
loadout Editors { use base.Review include ReviewDraft, Publish }
profile Local { harness "reader", "writer" always_on_budget 100 include Editors }
overlay Source {
  upstream "demo/guide" pin "v1" path "draft" mode tenet_overlay
  drops "Header" because "Supplied by the template"
  compiles_to Form
}
"#;

struct Files;

impl AttachmentResolver for Files {
    fn resolve(&self, owner: &SourceFile, path: &str) -> Option<String> {
        match (owner.path.as_str(), path) {
            ("guide.awp", "data.csv") => Some("a".repeat(64)),
            ("rules.awp", "review.md") => Some("b".repeat(64)),
            _ => None,
        }
    }
}

fn source(path: &str, content: &str) -> SourceFile {
    SourceFile::local(FileId::new(path), path, content, 1)
}

fn build(reverse: bool) -> WorkspaceSnapshot {
    let mut files = vec![source("guide.awp", GUIDE), source("rules.awp", FOUNDATION)];
    if reverse {
        files.reverse();
    }
    let snapshot = analyze(
        WorkspaceSnapshot {
            files,
            ..Default::default()
        },
        &Files,
    );
    assert!(
        snapshot.diagnostics.is_empty(),
        "{:#?}",
        snapshot.diagnostics
    );
    snapshot
}

fn artifact<'a>(snapshot: &'a WorkspaceSnapshot, symbol: &str) -> &'a CompiledSkill {
    snapshot
        .compiled_skill(&SkillId::canonical(&ModuleId::new("guide"), symbol))
        .unwrap()
}

fn body(artifact: &CompiledSkill) -> &str {
    artifact.markdown.split_once("\n---\n\n").unwrap().1
}

#[test]
fn prompt_uses_only_the_author_body_and_can_earn_an_a_without_gates() {
    let snapshot = build(false);
    let prompt = artifact(&snapshot, "Summarize");
    assert_eq!(
        body(prompt),
        "Keep one line.\nUse \"quotes\" and \\paths.\t\n"
    );
    let description = prompt
        .markdown
        .lines()
        .find_map(|s| s.strip_prefix("description: "))
        .unwrap();
    assert_eq!(
        serde_json::from_str::<String>(description).unwrap(),
        "Summarize: \"draft\""
    );
    let rating = rate_skill(&snapshot, &prompt.skill_id).unwrap();
    assert_eq!(rating.grade, RatingGrade::A);
    assert!(rating.reasons.contains(&RatingReason::ConcisePrompt));
    assert!(!rating.reasons.contains(&RatingReason::MissingOutcomeGates));
}

#[test]
fn inherited_gates_follow_ordered_phases_and_never_leak_into_the_base_skill() {
    let snapshot = build(false);
    let workflow = artifact(&snapshot, "Publish");
    let text = body(workflow);
    let first = text.find("Read the draft.").unwrap();
    let second = text.find("Send the draft.").unwrap();
    let end = text.find("Receipt saved.").unwrap();
    assert!(text.find("## Phases").unwrap() < first && first < second && second < end);
    assert!(end < text.find("## Outcome verification").unwrap());
    assert!(!text.contains("Check the example."));
    assert!(workflow.attachments.is_empty());
    assert_eq!(workflow.relative_path, "publish/SKILL.md");
    let editors = &snapshot.loadouts[0].id;
    let loaded = snapshot
        .compiled_skill_in_loadout(&workflow.skill_id, editors)
        .unwrap();
    assert_eq!(loaded.relative_path, "editors/publish/SKILL.md");
    assert!(body(loaded).contains("Check the example."));
    let verify = snapshot
        .principle(&PrincipleId::new("base#principle:verify"))
        .unwrap();
    assert_eq!(
        loaded.attachments,
        [Attachment {
            path: "review.md".into(),
            exists: true,
            sha256: Some("b".repeat(64)),
            span: verify.span.clone(),
        }]
    );
    assert_eq!(
        compile_skill(&snapshot, &workflow.skill_id, Some(editors)).as_ref(),
        Some(loaded)
    );
    assert_eq!(body(loaded).matches("Record the result.").count(), 1);
    assert_eq!(
        snapshot.workflows[0].steps[0].skill,
        Some(workflow.skill_id.clone())
    );
    assert!(snapshot.workflows[0].steps[1].manual_gate);
    assert!(
        compile_skill(
            &snapshot,
            &artifact(&snapshot, "Table").skill_id,
            Some(editors)
        )
        .is_none()
    );
}

#[test]
fn positive_rules_keep_the_tradeoff_and_falsifier_in_the_graph_only() {
    let snapshot = build(false);
    let rule = artifact(&snapshot, "ReviewDraft");
    assert!(body(rule).contains("a live run"));
    assert!(body(rule).contains("[review.md](review.md)"));
    assert!(!body(rule).contains("an old transcript"));
    assert!(
        rule.rating
            .reasons
            .contains(&RatingReason::GroundedPrinciples { count: 1 })
    );
    assert!(
        rule.rating
            .reasons
            .contains(&RatingReason::HasOutcomeGates { count: 1 })
    );
    let graph = compile_graph_json(&snapshot);
    let node = |id: &str| {
        graph["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == id)
            .unwrap()
    };
    assert_eq!(node("base#principle:verify")["over"], "an old transcript");
    assert_eq!(node("base#premise:drift")["status"], "accepted");
    assert_eq!(
        node("base#premise:drift")["when_false"],
        "All examples match the latest release."
    );
    assert_eq!(node("guide#skill:direct")["skill_kind"], "router");
    assert_eq!(node("guide#overlay:source")["target"], "guide#skill:form");
    assert_eq!(node("base#term:sample")["label"], "Sample");
    assert_eq!(node("guide#profile:local")["harnesses"][1], "writer");
    let edge = |from: &str, kind: &str, to: &str| {
        graph["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["from"] == from && e["kind"] == kind && e["to"] == to)
    };
    assert!(edge(
        "base#guard:verify-examples",
        "serves",
        "base#principle:verify"
    ));
    assert!(edge(
        "base#guard:verify-examples",
        "tensions",
        "base#principle:clarify"
    ));
    assert!(edge("base#principle:verify", "from", "base#premise:drift"));
    assert!(edge("guide#skill:direct", "routes", "guide#skill:publish"));
    assert!(edge(
        "guide#loadout:editors",
        "includes",
        "guide#skill:publish"
    ));
    assert!(edge("base#bundle:checks", "proves", "base#outcome:proof"));
    let reversed = build(true);
    assert_eq!(
        serde_json::to_vec(&graph).unwrap(),
        serde_json::to_vec(&compile_graph_json(&reversed)).unwrap()
    );
    assert_eq!(snapshot.compiled_skills, reversed.compiled_skills);
    for compiled in &snapshot.compiled_skills {
        assert!(compiled.markdown.ends_with('\n'));
        assert!(!compiled.markdown.ends_with("\n\n"));
    }
}

#[test]
fn only_rendered_principles_add_companions_and_a_shared_path_is_copied_once() {
    let guide = r#"
module guide
skill Excluded : rule { trigger "Edit" drop base.Verify, base.Repeat }
skill Ask : prompt { trigger "Ask" body "Ask." }
skill Form : template { trigger "Fill" body "Fill." }
skill Read : reference { trigger "Read" body "Read." }
skill Included : rule { trigger "Check" attach "data.csv" "data.csv" }
loadout Team { use base.Verify, base.Repeat include Excluded, Ask, Form, Read, Included }
"#;
    let rules = format!(
        r#"{FOUNDATION}
principle Repeat from Drift {{ status accepted rule "Repeat." ref "review.md" }}"#
    );
    let snapshot = analyze(
        WorkspaceSnapshot {
            files: vec![source("guide.awp", guide), source("rules.awp", &rules)],
            ..Default::default()
        },
        &Files,
    );
    assert!(
        snapshot.diagnostics.is_empty(),
        "{:?}",
        snapshot.diagnostics
    );
    for variant in snapshot
        .compiled_skills
        .iter()
        .filter(|s| s.loadout_id.is_some())
    {
        let skill = snapshot.skill(&variant.skill_id).unwrap();
        assert_eq!(
            compile_skill(&snapshot, &skill.id, variant.loadout_id.as_ref()).as_ref(),
            Some(variant)
        );
        if skill.symbol == "Included" {
            assert_eq!(variant.attachments.len(), 2);
            assert!(variant.attachments.contains(&skill.attachments[0]));
            assert_eq!(variant.markdown.matches("[review.md]").count(), 2);
            assert_eq!(variant.markdown.matches("[data.csv]").count(), 1);
        } else {
            assert!(variant.attachments.is_empty());
            assert!(!variant.markdown.contains("review.md"));
        }
    }
}

#[test]
fn a_verified_attachment_does_not_validate_a_missing_reference_from_another_file() {
    let snapshot = analyze(
        WorkspaceSnapshot {
            files: vec![
                source(
                    "rules.awp",
                    r#"
module base
premise Fact "Fact" { status accepted when_false "False" }
principle Check from Fact { status accepted rule "Check." ref "data.csv" }
"#,
                ),
                source(
                    "guide.awp",
                    r#"
module guide
skill Check : rule { trigger "Check" use base.Check attach "data.csv" }
"#,
                ),
            ],
            ..Default::default()
        },
        &Files,
    );
    assert_eq!(snapshot.stats.error_count, 1);
    let compiled = artifact(&snapshot, "Check");
    assert_eq!(compiled.markdown.matches("[data.csv]").count(), 1);
    assert_eq!(
        compile_skill(&snapshot, &compiled.skill_id, None).as_ref(),
        Some(compiled)
    );
}

#[test]
fn routes_keep_their_action_and_notes_do_not_extend_the_escalation() {
    let snapshot = build(false);
    let router = artifact(&snapshot, "Direct");
    let (routes, rest) = body(router).split_once("## Escalation").unwrap();
    assert!(routes.contains("Invoke summarize"));
    assert!(routes.contains("Consult table"));
    assert!(routes.contains("Tell user publish"));
    let (escalation, notes) = rest.split_once("## Notes").unwrap();
    assert!(escalation.contains("Ask the editor."));
    assert!(notes.contains("### Timing\n\nUse local dates.\nInclude the year."));
    assert!(
        router
            .rating
            .reasons
            .contains(&RatingReason::TypedRoutes { count: 3 })
    );
}

#[test]
fn reference_tables_and_template_indentation_survive_companion_links() {
    let snapshot = build(false);
    for (symbol, expected) in [
        (
            "Table",
            "| Key | Value |\n| --- | --- |\n| A | 1 |\n\n  Indented detail",
        ),
        ("Form", "Title: {{title}}\n  Text: {{body}}"),
    ] {
        let compiled = artifact(&snapshot, symbol);
        let (verbatim, links) = body(compiled).split_once("\n\n## Attachments").unwrap();
        assert_eq!(verbatim, expected);
        assert!(links.contains("[data.csv](data.csv)"));
        assert_eq!(compiled.attachments[0].sha256, Some("a".repeat(64)));
        assert!(
            compiled
                .rating
                .reasons
                .contains(&RatingReason::VerifiedAttachments {
                    verified: 1,
                    total: 1
                })
        );
    }
}
