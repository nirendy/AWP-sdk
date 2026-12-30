use awp_core::*;
use awp_workspace::{
    apply_edits, plan_rename, project_graph, reanalyze, relation_index, resolve_delivery,
};

fn read(files: &[(&str, &str)]) -> WorkspaceSnapshot {
    reanalyze(&WorkspaceSnapshot {
        files: files
            .iter()
            .map(|&(path, text)| SourceFile::local(FileId::new(path), path, text, 1))
            .collect(),
        ..Default::default()
    })
}

#[test]
fn renaming_a_project_keeps_declared_edges_distinct_from_shared_repositories() {
    let before = read(&[(
        "press.awp",
        r#"module press
project Archive { repositories "papers" }
project Editor { depends_on Archive repositories "papers" }
project Index { related_to Archive }
"#,
    )]);
    let old = ProjectId::new("press#project:archive");
    let edits = plan_rename(&before, &old.into(), "Library").unwrap();
    let after = apply_edits(&before, &edits).unwrap();
    let library = ProjectId::new("press#project:library");
    let editor = ProjectId::new("press#project:editor");
    let graph = project_graph(&after);
    let links = &graph.projects[&library];
    assert_eq!(links.used_by.iter().collect::<Vec<_>>(), [&editor]);
    assert!(links.shared_repositories[&editor].contains("papers"));
    let index = relation_index(&after);
    let inbound = index.used_by(&library.into());
    assert!(
        inbound.iter().any(|edge| edge.kind == RelationKind::Related
            && edge.from.as_str() == "press#project:index")
    );
    assert!(
        inbound
            .iter()
            .any(|edge| edge.kind == RelationKind::Uses && edge.from.as_str() == editor.as_str())
    );
}

#[test]
fn a_qualified_policy_cannot_be_replaced_by_a_similarly_named_local_rule() {
    let mut seed = read(&[
        (
            "local/book.awp",
            "module local loadout Desk { policies: [press.review] }",
        ),
        (
            "local/policies/press-review.yaml",
            "rules: [{id: wrong, description: Local, status: accepted}]",
        ),
        (
            "press/policies/review.yaml",
            "rules: [{id: right, description: Shared, status: accepted}, {id: trial, description: Experimental, status: proposed}]",
        ),
    ]);
    for name in ["local", "press"] {
        seed.remote_sources.push(RemoteSourceStatus {
            id: SourceId::canonical(name),
            label: name.into(),
            kind: RemoteKind::Local,
            state: SyncState::Connected,
            revision: None,
            file_count: 0,
        });
    }
    let s = reanalyze(&seed);
    let receiver = DeliveryReceiver::Loadout(LoadoutId::new("local#loadout:desk"));
    let report = resolve_delivery(&s, &receiver, None).unwrap();
    assert_eq!(report.items[0].id, "press#policy:review/right");
    assert_eq!(
        report.left_out_not_approved[0].id,
        "press#policy:review/trial"
    );
}
