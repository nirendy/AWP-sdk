use awp_core::*;
use awp_lang::{NoAttachments, analyze};
use awp_workspace::{analyze_surfaces, relation_index, resolve_delivery};

fn workspace(text: &str) -> WorkspaceSnapshot {
    let snapshot = analyze(
        WorkspaceSnapshot {
            files: vec![SourceFile::local(
                FileId::new("book.awp"),
                "book.awp",
                text,
                1,
            )],
            ..Default::default()
        },
        &NoAttachments,
    );
    assert_eq!(snapshot.stats.error_count, 0, "{:?}", snapshot.diagnostics);
    snapshot
}

#[test]
fn spelling_and_ambiguous_aliases_cannot_create_dependencies() {
    let snapshot = workspace(
        r#"module book
term Draft { label "draft" definition "A draft." avoid "rough copy" "paper" related Draft }
term Page { label "page" definition "A leaf." avoid "paper" }
premise Loss { statement "DRAFT, redraft, drafts and draft_box." when_false "Fixed." status accepted }
vision Save { statement "Save a draft." from Loss status experimental priority 3 confidence 6 review_by "2028-03-01" }
principle Keep from Save { rule "Keep copies." status accepted }
skill Backup : rule { trigger "Save" use Keep }
decision First { title "Save a rough copy" serves Save terms Draft status proposed }
decision Second { title "Try paper" upstream First tensions Loss status experimental }
skill Write : prompt { trigger "Write" body "Prepare a draft." }
workflow Publish { step 1 Review { title "Review draft" skill Write } }
"#,
    );
    let index = relation_index(&snapshot);
    let id = TermId::new("book#term:draft");
    let groups = index.glossary_usages(&id).unwrap();
    assert_eq!(groups.explicit_links.len(), 1);
    assert_eq!(groups.preferred_mentions.len(), 4);
    assert_eq!(groups.avoided_hits.len(), 1);
    assert_eq!(groups.unclear_matches.len(), 1);
    let edges = index.used_by(&id.clone().into());
    assert_eq!(edges.len(), 1);
    assert_eq!(edges[0].from.as_str(), "book#decision:first");
    assert!(index.uses(&edges[0].from).contains(&edges[0]));
    let simulation = &snapshot.falsifications[0];
    assert_eq!(snapshot.visions[0].priority, Some(3));
    assert_eq!(snapshot.visions[0].confidence, Some(6));
    assert!(
        !snapshot
            .compiled_skills
            .iter()
            .any(|s| s.markdown.contains("Keep copies."))
    );
    assert_eq!(simulation.falls_count, 5);
    assert!(simulation.items.iter().all(|i| matches!(
        i.kind,
        SymbolKind::Vision | SymbolKind::Decision | SymbolKind::Principle | SymbolKind::Skill
    )));
    let graph = awp_lang::compile_graph_json(&snapshot);
    assert!(
        graph["edges"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["to"] != id.as_str())
    );
}

#[test]
fn only_active_skill_edits_reach_delivery_and_bug_retirement_does_not_change_it() {
    let mut snapshot = workspace(
        r#"module book
premise Lost { statement "Lost pages." when_false "All pages exist." status accepted }
software_patch Recover { scope repo "example/book" target_software "Printer" why "Pages disappear." bug_premise Lost status accepted review_by "2028-02-29" }
skill Write : prompt { trigger "Write" body "Prepare a draft." }
overlay Change { upstream "editor" path "write" pin "v1" mode patched compiles_to Write }
overlay Original { upstream "editor" path "write" pin "v1" mode as_is compiles_to Write }
loadout Notes { include Write }
"#,
    );
    let receiver = DeliveryReceiver::Loadout(snapshot.loadouts[0].id.clone());
    let report = resolve_delivery(&snapshot, &receiver, None).unwrap();
    assert_eq!(
        report.items[0].skill_patches,
        [OverlayId::new("book#overlay:change")]
    );
    let bug = &snapshot.premises[0].id;
    assert!(software_patch_findings(&snapshot, "2028-02-29", None).is_empty());
    assert_eq!(
        software_patch_findings(&snapshot, "2028-03-01", None)[0].reason,
        RetirementReason::ReviewOverdue
    );
    assert_eq!(
        software_patch_findings(&snapshot, "2028-02-29", Some(bug))[0].reason,
        RetirementReason::BugFalsified
    );
    assert_eq!(
        awp_lang::what_if_false(&snapshot, bug).ready_to_retire,
        [snapshot.software_patches[0].id.clone()]
    );
    for status in [
        PremiseStatus::Deprecated,
        PremiseStatus::Superseded,
        PremiseStatus::Falsified,
    ] {
        snapshot.premises[0].status = status;
        assert!(software_patch_findings(&snapshot, "2028-02-29", None)[0].ready_to_retire);
    }
    assert_eq!(
        resolve_delivery(&snapshot, &receiver, None).unwrap(),
        report
    );
}

#[test]
fn a_copy_ruling_cannot_hide_another_pair_a_writer_collision_or_drift() {
    use SurfaceFindingKind::*;
    let mut s = WorkspaceSnapshot::default();
    for (id, body) in [
        ("a", "Same"),
        ("b", "Same"),
        ("c", "Changed"),
        ("d", "Same"),
    ] {
        s.files
            .push(SourceFile::local(FileId::new(id), id, body, 1));
        s.surfaces.push(InstructionSurface {
            id: id.into(),
            name: id.into(),
            owner: id.into(),
            file: Some(FileId::new(id)),
            defines: vec!["style".into()],
            uses: vec!["tone".into()],
            adapts: vec!["length".into()],
            ..Default::default()
        });
    }
    s.surfaces[2].origin = SurfaceOrigin::Built;
    s.surfaces[2].built_from = Some("a".into());
    s.surfaces[3].source_path = Some("a".into());
    let before = analyze_surfaces(&s);
    for kind in [
        MultiWriterCollision,
        ExactCopyWithoutSharedOrigin,
        BuiltVsSourceDrift,
        UnreachedSurface,
        OverlapCandidate,
    ] {
        assert!(before.findings.iter().any(|f| f.kind == kind));
    }
    assert!(before.matrix["length"]["b"].contains(&Responsibility::Adapts));
    s.overlap_rulings.push(OverlapRuling {
        left: "a".into(),
        right: "b".into(),
        topic: None,
        reason: Some("Two audiences".into()),
        decision: OverlapDecision::IntendedCopy,
    });
    let after = analyze_surfaces(&s);
    assert_eq!(after.rulings, s.overlap_rulings);
    assert_eq!(after.findings.len() + 2, before.findings.len());
    s.surfaces.reverse();
    assert_eq!(after, analyze_surfaces(&s));
    s.files[2].content = "Same".into();
    assert!(!analyze_surfaces(&s).findings.iter().any(|f| matches!(
        f.kind,
        BuiltVsSourceDrift | ExactCopyWithoutSharedOrigin
    ) && f.left == "c"
        && f.right.as_deref() == Some("a")));
}

#[test]
fn equal_texts_of_one_record_keep_their_own_places() {
    let text = r#"module book
term Draft { label "draft" definition "A text." }
principle Keep { standalone rule "Keep a draft." prefers "Keep a draft." status accepted }
skill Write : prompt { trigger "Save the draft now" title "draft" body "draft" }
"#;
    let snapshot = workspace(text);
    let index = relation_index(&snapshot);
    let groups = index.glossary_usages(&TermId::new("book#term:draft"));
    let mentions = &groups.unwrap().preferred_mentions;
    let source = &snapshot.files[0].content;
    let expected: Vec<_> = source.match_indices("draft").map(|(at, _)| at).collect();
    let found: Vec<_> = mentions.iter().map(|usage| usage.span.start_byte).collect();
    assert_eq!(found, expected[1..]);
}

#[test]
fn a_confidence_is_a_percentage_in_every_declaration() {
    let read = |value: usize| {
        let text = format!(
            r#"module book
premise Lost {{ statement "Lost." when_false "Found." status accepted confidence {value} priority 200 }}"#
        );
        let file = SourceFile::local(FileId::new("book.awp"), "book.awp", text, 1);
        let seed = WorkspaceSnapshot {
            files: vec![file],
            ..Default::default()
        };
        analyze(seed, &NoAttachments)
    };
    let full = read(100);
    assert_eq!(full.stats.error_count, 0, "{:?}", full.diagnostics);
    assert_eq!(full.premises[0].confidence, Some(100));
    let beyond = read(101);
    assert_eq!(beyond.stats.error_count, 1);
    assert!(beyond.premises.is_empty());
}
