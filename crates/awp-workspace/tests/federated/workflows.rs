use super::*;

#[test]
fn catalog_options_link_to_pages_and_exclusions_are_documents() {
    let files = [
        (
            "workflow-names/routes.yaml",
            r#"group: Planning
workflows:
  - id: prepare
    name: Prepare
    when: Before work
    kind: choose
    page: plot/workflows/main.md
    steps:
      - name: Review
        from: Guide
        you: true
        only_if: Ready
        tenets: [premise:dry, principle:water]
      - name: Start
  - id: finish
    name: Finish
    steps: [Check, Close]
"#,
        ),
        (
            "workflow-names/not-workflows.yaml",
            "- projects/plot/workflows/archive.md\n",
        ),
        ("projects/plot/workflows/archive.md", "# Archive\n## Old\n"),
        ("projects/plot/workflows/main.md", "# Main\n"),
        (
            "projects/plot/workflows/group/README.md",
            "# Group\n## Description\n",
        ),
        ("projects/plot/workflows/README.md", "# Intro\n"),
        (
            "projects/plot/workflows/group/fixtures/case.yaml",
            "steps: [Wrong]",
        ),
        (
            "shared/tenets/core.yaml",
            "tenets:\n  premise:dry: {text: Soil dries., when_false: Rain.}\n  principle:water: {text: Water., from: [premise:dry]}",
        ),
    ];
    let layout = SourceLayout {
        workflow_names_dir: Some("workflow-names".into()),
        ..library_layout()
    };
    let (_root, local) = source("sample", RemoteKind::Local, &files, layout, |_, _| {
        SourceOrigin::Local
    });
    let snapshot = load_federated(&[local]).unwrap();
    assert_eq!(snapshot.workflows.len(), 2, "{:?}", snapshot.diagnostics);
    let flow = snapshot
        .workflows
        .iter()
        .find(|f| f.symbol == "prepare")
        .unwrap();
    assert_eq!(flow.module.as_str(), "sample.workflow-names.routes");
    assert_eq!(flow.group.as_deref(), Some("Planning"));
    assert_eq!(flow.triggers, ["Before work"]);
    assert_eq!(flow.kind.as_deref(), Some("choose"));
    assert!(flow.edges.is_empty());
    assert!(
        flow.backing_doc
            .as_ref()
            .unwrap()
            .as_str()
            .ends_with("main.md")
    );
    assert_eq!((flow.principles.len(), flow.premises.len()), (1, 1));
    let step = &flow.steps[0];
    assert_eq!(step.tenets.len(), 2);
    assert_eq!(step.note.as_deref(), Some("Guide"));
    assert!(step.manual_gate);
    assert_eq!(step.triggers, ["Ready"]);
    assert!(step.next.is_empty());
    assert_eq!(
        snapshot
            .workflows
            .iter()
            .find(|f| f.symbol == "finish")
            .unwrap()
            .edges[0]
            .kind,
        "next"
    );
    let kind = |suffix: &str| {
        snapshot
            .documents
            .iter()
            .find(|d| d.relative_path.ends_with(suffix))
            .map(|d| d.kind)
    };
    assert_eq!(kind("archive.md"), Some(DocumentKind::ProjectSpec));
    assert_eq!(kind("not-workflows.yaml"), Some(DocumentKind::WorkflowDoc));
    assert_eq!(kind("group/README.md"), Some(DocumentKind::Overview));
    assert_eq!(kind("workflows/README.md"), Some(DocumentKind::Overview));
    assert!(
        !snapshot
            .files
            .iter()
            .any(|f| f.id.as_str().ends_with("case.yaml"))
    );
}

#[test]
fn tracks_branch_only_to_known_targets_and_single_workflows_keep_order() {
    let snapshot = hierarchy::load(&[
        (
            "projects/plot/workflow-tree.yaml",
            r#"root: start
tracks:
  start:
    owner: editor
    tenets: [premise:dry]
    phases:
      - name: Plan
        steps: [Read, Write]
    links: [finish, absent]
  finish:
    steps: [Close]
"#,
        ),
        (
            "projects/plot/tenets.yaml",
            "tenets:\n  premise:dry: {text: Soil dries., when_false: Rain.}\n",
        ),
        (
            "projects/plot/workflows/deep/solo.yml",
            "title: Solo\ngoal: Learn\ntriggers: [Now]\nsteps: [Open, Read]\n",
        ),
        ("projects/plot/workflows/broken.yml", "steps: ["),
    ]);
    assert_eq!(snapshot.workflows.len(), 2);
    let tree = snapshot
        .workflows
        .iter()
        .find(|f| f.symbol == "workflow-tree")
        .unwrap();
    assert_eq!(
        tree.steps
            .iter()
            .map(|s| s.title.as_str())
            .collect::<Vec<_>>(),
        ["start", "Plan", "Read", "Write", "finish", "Close"]
    );
    assert_eq!(tree.steps[0].triggers, ["editor"]);
    assert_eq!(tree.steps[0].tenets.len(), 1);
    assert!(tree.steps[0].entry);
    assert!(tree.steps[3].next.is_empty());
    assert_eq!(tree.edges.len(), 5);
    assert!(
        tree.edges
            .iter()
            .any(|e| e.from == "start" && e.to == "finish" && e.kind == "branch")
    );
    let solo = snapshot
        .workflows
        .iter()
        .find(|f| f.title == "Solo")
        .unwrap();
    assert_eq!(solo.triggers, ["Now"]);
    assert_eq!(solo.goal.as_deref(), Some("Learn"));
    assert_eq!(solo.steps[0].next, [solo.steps[1].symbol.clone()]);
}

#[test]
fn loadout_decisions_prefer_local_tenets_then_project_tenets() {
    let snapshot = hierarchy::load(&[
        (
            "projects/plot/tenets.yaml",
            "tenets:\n  premise:dry: {text: Project., when_false: Rain.}\n  premise:rain: {text: Rain., when_false: Dry.}\n",
        ),
        (
            "projects/plot/specs/loadouts/tools/tenets.yml",
            "tenets:\n  premise:dry: {text: Local., when_false: Rain.}\n",
        ),
        (
            "projects/plot/decisions/loadouts/tools/water.md",
            "---\nnode_id: water\ntenets: {serves: [premise:dry, premise:rain]}\n---\n# Water\n",
        ),
        (
            "catalog/loadouts/tools/patches/index.json",
            r#"{"repo":"https://example.org/team/tools","pin":"v1","patches":[]}"#,
        ),
    ]);
    let decision = &snapshot.decisions[0];
    let local = snapshot
        .premises
        .iter()
        .find(|p| p.statement == "Local.")
        .unwrap();
    assert_eq!(decision.serves[0], local.id.clone().into());
    assert_eq!(decision.serves.len(), 2);
    assert_eq!(snapshot.patch_series[0].upstream_pin.as_deref(), Some("v1"));
    assert_eq!(
        snapshot.patch_series[0].upstream_url.as_deref(),
        Some("https://example.org/team/tools")
    );
}

fn shelf(id: &str, files: &[(&str, &str)]) -> (tempfile::TempDir, SyncedSource) {
    let layout = SourceLayout {
        workflow_names_dir: Some("workflow-names".into()),
        ..library_layout()
    };
    source(id, RemoteKind::Local, files, layout, |_, _| {
        SourceOrigin::Local
    })
}

fn kind(snapshot: &WorkspaceSnapshot, id: &str) -> DocumentKind {
    snapshot.document(&FileId::new(id)).unwrap().kind
}

#[test]
fn equal_catalog_names_in_two_folders_keep_separate_workflows() {
    let catalog = "workflows:\n- id: start\n  steps: [Open]\n";
    let folders = ["alpha", "beta", "beta/a-b", "beta/a_b"];
    let paths = folders.map(|folder| match folder.split_once('/') {
        Some((slug, deep)) => format!("projects/{slug}/workflows/{deep}/routes.yaml"),
        None => format!("projects/{folder}/workflows/routes.yaml"),
    });
    let files: Vec<_> = paths.iter().map(|path| (path.as_str(), catalog)).collect();
    let snapshot = hierarchy::load(&files);
    let mut ids: Vec<_> = snapshot.workflows.iter().map(|flow| &flow.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), files.len(), "{ids:?}");
    assert_eq!(snapshot.stats.error_count, 0, "{:?}", snapshot.diagnostics);
    assert_eq!(reanalyze(&snapshot), snapshot);
}

#[test]
fn an_exclusion_stays_in_its_source_unless_one_other_file_matches() {
    let note = "# Note\n";
    let list = "- projects/plot/workflows/own.md\n- projects/plot/workflows/far.md\n- projects/plot/workflows/twin.md\n";
    let own = "projects/plot/workflows/own.md";
    let far = "projects/plot/workflows/far.md";
    let twin = "projects/plot/workflows/twin.md";
    let (_first, names) = shelf(
        "names",
        &[("workflow-names/not-workflows.yaml", list), (own, note)],
    );
    let (_second, left) = shelf("left", &[(own, note), (far, note), (twin, note)]);
    let (_third, right) = shelf("right", &[(twin, note)]);
    let snapshot = load_federated(&[names, left, right]).unwrap();
    for (id, expected) in [
        (["names", own], DocumentKind::ProjectSpec),
        (["left", own], DocumentKind::WorkflowDoc),
        (["left", far], DocumentKind::ProjectSpec),
        (["left", twin], DocumentKind::WorkflowDoc),
        (["right", twin], DocumentKind::WorkflowDoc),
    ] {
        assert_eq!(kind(&snapshot, &id.join("/")), expected, "{id:?}");
    }
}

#[test]
fn a_page_resolves_in_its_source_and_crosses_only_without_doubt() {
    let note = "# Note\n";
    let catalog = "workflows:\n- {id: own, page: plot/workflows/own.md, steps: [Open]}\n- {id: far, page: plot/workflows/far.md, steps: [Open]}\n- {id: twin, page: plot/workflows/twin.md, steps: [Open]}\n";
    let own = "projects/plot/workflows/own.md";
    let far = "projects/plot/workflows/far.md";
    let twin = "projects/plot/workflows/twin.md";
    let (_first, left) = shelf("left", &[(own, note), (far, note), (twin, note)]);
    let (_second, names) = shelf(
        "names",
        &[("workflow-names/routes.yaml", catalog), (own, note)],
    );
    let (_third, right) = shelf("right", &[(twin, note)]);
    let snapshot = load_federated(&[left, names, right]).unwrap();
    let page = |symbol: &str| {
        let mut flows = snapshot.workflows.iter();
        let flow = flows.find(|flow| flow.symbol == symbol).unwrap();
        flow.backing_doc.as_ref().map(ToString::to_string)
    };
    assert_eq!(page("own"), Some(["names", own].join("/")));
    assert_eq!(page("far"), Some(["left", far].join("/")));
    assert_eq!(page("twin"), None);
}
