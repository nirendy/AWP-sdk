use super::{hierarchy::load, *};

#[test]
fn entity_titles_join_the_matching_project_folder() {
    let snapshot = load(&[
        ("projects/my-garden/overview.md", "# Plot"),
        ("entities/My Garden.md", "---\ntitle: Courtyard\n---"),
    ]);
    assert_eq!(snapshot.projects.len(), 1);
    let project = &snapshot.projects[0];
    assert_eq!(project.name, "Courtyard");
    assert_eq!(project.slug, "my-garden");
    assert!(project.entity_file.is_some() && project.overview_file.is_some());
}

#[test]
fn a_latin1_patch_is_skipped_without_losing_other_files() {
    let path = "catalog/loadouts/tools/patches/fix/change.patch";
    let (root, local) = source(
        "sample",
        RemoteKind::Local,
        &[(path, ""), ("projects/plot/overview.md", "# Plot")],
        SourceLayout {
            marketplace_root: Some(".".into()),
            ..library_layout()
        },
        |_, _| SourceOrigin::Local,
    );
    fs::write(root.path().join(path), b"+caf\xe9\n").unwrap();
    let snapshot = load_federated(&[local]).unwrap();
    assert_eq!(snapshot.files.len(), 1);
    assert_eq!(snapshot.documents.len(), 1);
    assert_eq!(snapshot.documents[0].kind, DocumentKind::Overview);
    assert_eq!(snapshot.stats.warning_count, 1);
    assert_eq!(snapshot.diagnostics[0].span.file.as_str(), path);
}

#[test]
fn decisions_find_all_sibling_tenets_and_keep_distinct_area_ids() {
    let snapshot = load(&[
        (
            "projects/plot/tenets.yaml",
            "tenets: {vision:one: {status: accepted, text: One}}",
        ),
        (
            "projects/plot/tenets.yml",
            "tenets: {vision:two: {status: accepted, text: Two}}",
        ),
        (
            "projects/plot/base-tenets.yaml",
            "tenets: {vision:three: {status: accepted, text: Three}}",
        ),
        (
            "projects/plot/base-tenets.yml",
            "tenets: {vision:four: {status: accepted, text: Four}}",
        ),
        (
            "projects/plot/proposed-tenets.yaml",
            "tenets: {vision:five: {status: accepted, text: Five}}",
        ),
        (
            "projects/plot/proposed-tenets.yml",
            "tenets: {vision:six: {status: accepted, text: Six}}",
        ),
        (
            "projects/plot/tenets/a.yaml",
            "tenets: {vision:seven: {status: accepted, text: Seven}}",
        ),
        (
            "projects/plot/tenets/b.yml",
            "tenets: {vision:eight: {status: accepted, text: Eight}}",
        ),
        (
            "projects/plot/decisions/a/plan.md",
            "---\narea: north\ntenets: {serves: [one, two, three, four, five, six, seven, eight]}\n---",
        ),
        (
            "projects/plot/decisions/b/plan.md",
            "---\narea: south\nupstream: [missing]\n---",
        ),
    ]);
    assert_eq!(snapshot.decisions[0].serves.len(), 8);
    assert_ne!(snapshot.decisions[0].id, snapshot.decisions[1].id);
    assert_eq!(snapshot.stats.error_count, 0);
    assert_eq!(snapshot.stats.warning_count, 1);
    assert!(
        matches!(&snapshot.diagnostics[0].code, DiagnosticCode::UnresolvedSymbol {symbol} if symbol == "missing")
    );
}

#[test]
fn alternatives_depend_on_direct_parents_and_cycles_stop_at_weakened() {
    let snapshot = load(&[(
        "projects/plot/tenets.yaml",
        r#"tenets:
  premise:a: {text: A, when_false: Missing}
  premise:b: {text: B, when_false: Missing}
  vision:goal: {text: Goal}
  principle:both: {text: Both, from: [premise:a, premise:b]}
  principle:single: {text: Single, grounding: any, from: [principle:both]}
  principle:mix: {text: Mix, grounding: any, from: [premise:a, vision:goal]}
  principle:together: {text: Together, grounding: any, from: [premise:a, principle:single]}
  principle:cycle: {text: Cycle, grounding: any, from: [premise:a, principle:cycle]}
"#,
    )]);
    let premise = snapshot.premises.iter().find(|p| p.symbol == "a").unwrap();
    let report = snapshot.falsification_for(&premise.id).unwrap();
    let severity = |name| {
        report
            .items
            .iter()
            .find(|item| item.label == name)
            .unwrap()
            .severity
    };
    assert_eq!(severity("single"), ImpactSeverity::Falls);
    assert_eq!(severity("mix"), ImpactSeverity::Weakened);
    assert_eq!(severity("together"), ImpactSeverity::Falls);
    assert_eq!(severity("cycle"), ImpactSeverity::Weakened);
}

#[test]
fn uninstalled_workflow_skills_link_to_catalog_overlays_and_retry_is_not_forward() {
    let snapshot = load(&[
        (
            "catalog/catalog.json",
            r#"{"assets":[{"id":"skill:sort","kind":"skill","name":"Arrange","installName":"order","source":{"type":"repository","url":"https://example.org/tools","path":"."}}]}"#,
        ),
        (
            "src/workflows/run.ts",
            r#"const flow = {
            nodes: [
                {id:"a", name:"A", skillId:"skill:sort"},
                {id:"b", name:"B", skillId:"order"},
                {id:"c", name:"C", skillId:"Arrange"},
                {id:"d", name:"D", skillId:"sample#skill:sort"},
                {id:"e", name:"E", skillId:"unknown"}
            ],
            edges: [edge("a","b","next"),edge("b","a","retry")]
        };"#,
        ),
    ]);
    let steps = &snapshot.workflows[0].steps;
    let overlay = &snapshot.overlays[0].id;
    for step in &steps[..4] {
        assert_eq!(step.overlay.as_ref(), Some(overlay));
        assert!(step.skill.is_none());
    }
    assert!(steps[4].invocation().is_none());
    assert_eq!(steps[0].next, ["b"]);
    assert!(steps[1].next.is_empty());
    assert!(snapshot.symbol(&overlay.clone().into()).is_some());
}

#[test]
fn a_receipt_for_older_text_loses_its_word_on_the_new_text() {
    let mut snapshot = load(&[("standing/tone.md", "Plain words.")]);
    let file = snapshot.files[0].id.clone();
    let harness = HarnessRecord {
        id: "a".into(),
        name: "First".into(),
        instruction_files: Some(vec![file.to_string(), "absent.md".into()]),
        ..HarnessRecord::default()
    };
    snapshot.harnesses.push(harness);
    let receiver = DeliveryReceiver::Harness("a".into());
    let items = |snapshot: &WorkspaceSnapshot| {
        let report = resolve_delivery(snapshot, &receiver, None).unwrap();
        report.items
    };
    let live = items(&snapshot);
    let revision = live[0].source_rev.clone();
    let evidence = |revision: Option<String>| DeliveryEvidence {
        source_rev: revision.clone(),
        installed_rev: revision,
        loaded_state: LoadedState::Loaded,
        owned_tokens: Some(900),
        on_demand_tokens: Some(70),
        ..DeliveryEvidence::default()
    };
    let receipts = [
        (file.to_string(), evidence(revision.clone())),
        ("absent.md".to_owned(), evidence(Some("v1".into()))),
    ];
    snapshot.delivery_observations = vec![DeliveryObservation {
        items: receipts.into(),
        ..DeliveryObservation::default()
    }];
    for item in items(&snapshot) {
        assert_eq!(item.status, DeliveryStatus::Current);
        assert_eq!(item.loaded_state, LoadedState::Loaded);
        assert_eq!(
            (item.owned_tokens, item.on_demand_tokens),
            (Some(900), Some(70))
        );
    }

    let text = "Plain words. Then a longer rule for every page.";
    let edited = apply_in_memory_edit(&snapshot, &file, text.into());
    let edited = items(&edited);
    assert_ne!(edited[0].source_rev, revision);
    assert_eq!(edited[0].installed_rev, revision);
    assert_eq!(edited[0].status, DeliveryStatus::Drifted);
    assert_eq!(edited[0].loaded_state, LoadedState::Unknown);
    assert_ne!(edited[0].owned_tokens, live[0].owned_tokens);
    assert!(edited[0].owned_tokens.unwrap() < 900);
    assert_eq!(edited[0].on_demand_tokens, None);
    assert_eq!(edited[1].status, DeliveryStatus::Current);
}

#[test]
fn missing_and_unknown_statuses_never_approve_decisions_and_dates_survive_reanalysis() {
    let s = load(&[
        (
            "projects/plot/decisions/first.md",
            "---\nnode_id: first\nreview_by: 2028-02-29\npriority: 4\nconfidence: 88\nreview_trigger: Rain\n---\n# First",
        ),
        (
            "projects/plot/decisions/next.md",
            "---\nnode_id: next\nstatus: unrecognized\n---\n# Next",
        ),
        (
            "projects/plot/tenets.yaml",
            "tenets:\n  premise:loss: {text: Lost pages, status: superseded, review_by: 2028-01-01}\n  vision:print: {text: Print, status: experimental, review_by: 2028-02-28}",
        ),
        (
            "projects/plot/guards.yaml",
            "guards: [{id: check, prevents: Loss, priority: 3, review_by: 2028-02-29, status: proposed}]",
        ),
        (
            "projects/plot/software-patches.yaml",
            "software_patches:\n  - id: fix\n    target_software: Printer\n    why: Lost pages\n    bug_premise: premise:loss\n    status: accepted",
        ),
    ]);
    assert_eq!(s.decisions.len(), 2);
    assert!(
        s.decisions
            .iter()
            .all(|d| d.status.approval_group() == ApprovalGroup::NoStatus)
    );
    let first = &s.decisions[0];
    assert_eq!(
        (
            first.priority,
            first.confidence,
            first.review_trigger.as_deref()
        ),
        (Some(4), Some(88), Some("Rain"))
    );
    assert_eq!(s.guards[0].priority, Some(3));
    assert!(!is_review_overdue("2027-02-29", "2028-02-29"));
    assert_eq!(collect_review_reminders(&s, "2028-02-29").len(), 1);
    assert_eq!(collect_review_reminders(&s, "2028-03-01").len(), 3);
    assert_eq!(s.software_patches.len(), 1, "{:?}", s.diagnostics);
    assert!(matches!(
        s.software_patches[0].scope,
        SoftwarePatchScope::Project { .. }
    ));
    let rebuilt = reanalyze(&s);
    assert_eq!(rebuilt.software_patches, s.software_patches);
    assert_eq!(
        software_patch_findings(&rebuilt, "2028-03-01", None)[0].reason,
        RetirementReason::BugRetired
    );
}

#[test]
fn a_confidence_above_the_scale_is_reported_and_never_shown() {
    let s = load(&[
        (
            "projects/plot/decisions/first.md",
            "---\nnode_id: first\nconfidence: 101\n---\n# First",
        ),
        (
            "projects/plot/tenets.yaml",
            "tenets:\n  premise:loss: {text: Lost pages, confidence: 255}\n  premise:gain: {text: More pages, confidence: 100}",
        ),
        (
            "projects/plot/guards.yaml",
            "guards: [{id: check, prevents: Loss, confidence: 300}]",
        ),
        (
            "projects/plot/software-patches.yaml",
            "software_patches: [{id: fix, target_software: Printer, why: Lost pages, confidence: 101}]",
        ),
    ]);
    let known: Vec<_> = s.premises.iter().map(|item| item.confidence).collect();
    assert_eq!(known.iter().flatten().collect::<Vec<_>>(), [&100]);
    assert_eq!(s.decisions[0].confidence, None);
    assert_eq!(s.guards[0].confidence, None);
    assert_eq!(s.software_patches[0].confidence, None);
    let warned = s.diagnostics.iter().filter(|item| {
        matches!(&item.code, DiagnosticCode::SyntaxError { detail } if detail.contains("0 to 100"))
    });
    assert_eq!(warned.count(), 4, "{:?}", s.diagnostics);
}

#[test]
fn a_repository_patch_belongs_to_one_owner_in_every_place() {
    let entity = |repo: &str| format!("---\ntitle: Plot\nrepositories: [{repo}]\n---");
    let patch = "software_patches: [{id: fix, scope: {repo: press}, target_software: Printer, why: Lost pages}]";
    let owner = |repo: &str| {
        let s = load(&[
            ("projects/plot/overview.md", "# Plot"),
            ("entities/plot.md", &entity(repo)),
            ("shared/software-patches.yaml", patch),
        ]);
        let patch = &s.software_patches[0];
        let id = AnyEntityId::from(patch.id.clone());
        let scope = s.symbol(&id).unwrap().scope.clone();
        assert_eq!(scope, s.patch_owner(patch));
        let project = AnyEntityId::from(s.projects[0].id.clone());
        let relations = awp_workspace::relation_index(&s);
        let is_linked = relations.uses(&id).iter().any(|edge| edge.to == project);
        (scope == s.projects[0].scope, is_linked)
    };
    assert_eq!(owner("press"), (true, true));
    assert_eq!(owner("other"), (false, false));
}

#[test]
fn pinned_catalog_overlay_is_available_only_when_mounted() {
    let mut s = load(&[
        (
            "catalog/catalog.json",
            r#"{"assets":[{"id":"skill:sort","kind":"skill","name":"Arrange","source":{"type":"repository","url":"https://example.org/tools","path":".","revision":"v1"}}]}"#,
        ),
        (
            "catalog/loadouts/desk/.awp/loadout.json",
            r#"{"loadout":{"members":[{"kind":"addOn","ref":"skill:sort"}]}}"#,
        ),
    ]);
    assert_eq!(s.overlays.len(), 1);
    assert!(s.skills.is_empty());
    let check = |s: &WorkspaceSnapshot| {
        audit_workspace(s, "2027-01-01")
            .findings
            .into_iter()
            .find(|f| f.category == AuditCategory::Orphan)
    };
    assert_eq!(check(&s), None);
    s.loadouts[0].add_ons.clear();
    assert!(check(&s).unwrap().message.contains("unmounted"));
}

#[test]
fn policy_short_names_prefer_the_owner_source_and_list_remaining_candidates() {
    let make = |id, files: &[(&str, &str)]| {
        source(
            id,
            RemoteKind::Local,
            files,
            SourceLayout {
                awp_roots: vec![".".into()],
                ..Default::default()
            },
            |_, _| SourceOrigin::Local,
        )
    };
    let (_a, a) = make(
        "alpha",
        &[
            (
                "a.awp",
                "module left\npremise Fact \"One.\" { status accepted }",
            ),
            (
                "policies/sample.yaml",
                "rules:\n  - {id: use, description: Check, tenets: [Fact]}",
            ),
        ],
    );
    let (_b, b) = make(
        "beta",
        &[(
            "b.awp",
            "module right\npremise Fact \"Two.\" { status falsified }",
        )],
    );
    let mut s = load_federated(&[a, b]).unwrap();
    assert_eq!(s.policies.len(), 1);
    assert_eq!(s.premises.len(), 2);
    let report = audit_workspace(&s, "2027-01-01");
    assert!(!report.fails(false), "{report:?}");
    assert!(
        !report
            .findings
            .iter()
            .any(|f| f.category == AuditCategory::Orphan)
    );
    s.remote_sources.clear();
    let report = audit_workspace(&s, "2027-01-01");
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.why.contains("left#premise:fact") && f.why.contains("right#premise:fact")),
        "{report:?}"
    );
}

#[test]
fn editing_a_source_keeps_empty_owners_locked_files_and_manifest_patches() {
    let (_library_root, library) = library();
    let (market_root, market) = market();
    fs::create_dir(market_root.path().join("catalog/loadouts/empty")).unwrap();
    let patch: SoftwarePatch = serde_json::from_str(
        r#"{"id":"desk#software_patch:fix","name":"Fix","target_software":"Printer","why":"Lost pages"}"#,
    ).unwrap();
    let snapshot = load_configured(
        &[library, market],
        &[],
        &[],
        &[],
        &[],
        std::slice::from_ref(&patch),
    )
    .unwrap();
    let file = FileId::new("library/projects/alpha/glossary.yaml");
    let locked = FileId::new("library/standing/tone.md");
    let edited = apply_in_memory_edit(&snapshot, &file, "terms: []".into());
    assert_eq!(edited.software_patches, [patch]);
    let empty_project = ProjectId::new("library#project:empty");
    let empty_loadout = LoadoutId::new("market#loadout:empty");
    assert!(edited.project(&empty_project).is_some());
    assert!(edited.loadout(&empty_loadout).is_some());
    let source = edited.file(&file).unwrap();
    assert_eq!(
        source.scope,
        Scope::Project(ProjectId::new("library#project:alpha"))
    );
    assert_eq!(source.content, "terms: []");
    assert_eq!(edited.file(&locked), snapshot.file(&locked));
    assert!(!is_editable(edited.file(&locked).unwrap()));
    assert_eq!(
        apply_in_memory_edit(&edited, &locked, String::new()),
        edited
    );
}
