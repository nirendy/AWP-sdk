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
