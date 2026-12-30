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
        instruction_files: vec![file.to_string(), "absent.md".into()],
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
