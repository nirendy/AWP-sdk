use awp_core::*;
use awp_workspace::load_federated;
use std::{fs, path::Path};
use tempfile::TempDir;

const LIBRARY: [(&str, &str); 29] = [
    (
        "shared/tenets/core.yaml",
        "tenets:\n  premise:notes-fade:\n    text: Notes fade.\n    review_when: Notes stay fresh.\n  principle:check-notes:\n    derives_from: [premise:notes-fade]\n    text: Check the memo.\n",
    ),
    (
        "shared/tenets/words.yaml",
        "terms:\n- term: Note\n  definition: A short record.\n  avoid: [memo]\n",
    ),
    ("shared/rubric.yaml", "title: Clarity\ncriteria: []\n"),
    ("shared/workflows/start.md", "# Start here\n\nRead first.\n"),
    ("shared/workflows/deep/skipped.md", "# Too deep\n"),
    ("standing/tone.md", "---\ntitle: Tone\n---\nBe plain.\n"),
    (
        "projects/alpha/tenets.yaml",
        "imports: { core: ../../shared/tenets/core.yaml }\ntenets:\n  principle:sow:\n    derives_from: [core#premise:notes-fade]\n    text: Fill a planter, a hopper or a memo.\n",
    ),
    (
        "projects/alpha/glossary.yaml",
        "terms:\n- term: Bed\n  definition: A growing box.\n  avoid: [planter]\n",
    ),
    (
        "projects/alpha/guards.yaml",
        "guards:\n- id: depth\n  prevents: Shallow seeds.\n  tenets: { serves: [principle:sow] }\n",
    ),
    (
        "projects/alpha/budgets.yaml",
        "class doc: 1-150\n**/*.md: doc\n",
    ),
    ("projects/alpha/workflows/main.md", "# Alpha route\n"),
    (
        "projects/alpha/marketplace.json",
        r#"{"extra": 1, "project": {"id": "alpha", "name": "Alpha Garden"}, "profiles": ["steady"], "members": [{"ref": "reading", "kind": "loadout"}, {"ref": "skill:solo", "kind": "addOn"}, {"ref": "lost", "kind": "loadout"}]}"#,
    ),
    (
        "projects/alpha/workflow.json",
        r#"{"projectAdapter": {"interface": {"dispatcher": "projects/alpha/workflows/main.md"}}}"#,
    ),
    (
        "projects/beta/tenets.yaml",
        "imports: { core: ../../shared/tenets/core.yaml }\ntenets:\n  principle:mill:\n    derives_from: [core#premise:notes-fade]\n    text: Fill a planter, a hopper or a memo.\n",
    ),
    (
        "projects/beta/glossary.yaml",
        "terms:\n- term: Bin\n  definition: A grain box.\n  avoid: [hopper]\n",
    ),
    ("projects/beta/budgets.yaml", "class doc: 1-90\n"),
    ("projects/beta/workflows/main.md", "# Beta route\n"),
    (
        "projects/beta/marketplace.json",
        r#"{"project": {"name": "Beta Mill"}, "members": [{"ref": "writing", "kind": "loadout"}]}"#,
    ),
    (
        "projects/beta/workflow.json",
        r#"{"projectAdapter": {"interface": {"dispatcher": "beta.md"}}}"#,
    ),
    (
        "advisers/planner/profile.yaml",
        "slug: planner\nname: Day Planner\ndescription: Plans days.\nremit: Own the day.\nwatches: [standing]\nadapters:\n  chat: { desired: true }\n  mail: { desired: false }\n",
    ),
    ("advisers/planner/SOUL.md", "# Calm voice\n"),
    (
        "advisers/planner/tenets.yaml",
        "tenets:\n  premise:days-slip:\n    text: Days slip.\n    review_when: Days hold.\n",
    ),
    (
        "advisers/planner/workflows.yaml",
        "- daily-plan\n- review\n",
    ),
    (
        "advisers/planner/skills/group/plan/SKILL.md",
        "---\nname: plan\ndescription: Plan a day.\n---\n\n# Plan\n\nList the hours.\n",
    ),
    ("advisers/checker/profile.yaml", "title: Checker\n"),
    ("advisers/checker/SOUL.md", "# Exact voice\n"),
    ("advisers/checker/workflows.yaml", "- audit\n"),
    (
        "advisers/checker/skills/plan/SKILL.md",
        "---\nname: plan\ndescription: Plan a check.\n---\nCompare results.\n",
    ),
    ("advisers/notes/draft.md", "Not a seat.\n"),
];

const CATALOG: [(&str, &str); 9] = [
    (
        "catalog/loadouts/reading/skills/skim/SKILL.md",
        "---\nname: skim\ndescription: Skim a page.\n---\nRead the headings.\n",
    ),
    (
        "catalog/loadouts/reading/patches/index.json",
        r#"{"productId": "reader", "patches": [{"id": "one"}, {"id": "two"}]}"#,
    ),
    (
        "catalog/loadouts/writing/skills/draft/SKILL.md",
        "---\nname: draft\ndescription: Draft a page.\n---\nWrite one idea.\n",
    ),
    (
        "catalog/loadouts/writing/skills/trim/SKILL.md",
        "---\nname: trim\ndescription: Trim a page.\n---\nCut one idea.\n",
    ),
    (
        "catalog/advisers.json",
        r#"{"defaultLoadouts": ["reading"], "advisers": [{"id": "planner", "name": "Other", "loadouts": ["writing", "reading"]}, {"id": "scout", "name": "Scout", "loadouts": []}]}"#,
    ),
    (
        "catalog/policy.json",
        r#"{"profiles": [{"id": "steady", "members": [{"ref": "writing", "kind": "loadout"}]}], "hostGlobalProject": {"profiles": ["steady"], "hosts": {"desk": {"members": [{"ref": "reading", "kind": "loadout"}]}}}}"#,
    ),
    (
        "catalog/fleet-hosts.json",
        r#"[{"id": "desk", "harnesses": ["one", "two"]}, {"id": "shelf", "harnesses": []}]"#,
    ),
    ("catalog/catalog.json", r#"{"assets": []}"#),
    ("workflow-names/daily-plan.yaml", "title: Daily plan\n"),
];

fn write(root: &Path, path: &str, content: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

pub fn source(
    id: &str,
    kind: RemoteKind,
    files: &[(&str, &str)],
    layout: SourceLayout,
    origin: impl Fn(SourceId, String) -> SourceOrigin,
) -> (TempDir, SyncedSource) {
    let root = tempfile::tempdir().unwrap();
    for (path, content) in files {
        write(root.path(), path, content);
    }
    let id = SourceId::new(id);
    let source = SyncedSource {
        id: id.clone(),
        label: id.to_string(),
        kind,
        root: root.path().into(),
        status: RemoteSourceStatus {
            id: id.clone(),
            label: id.to_string(),
            kind,
            state: SyncState::Connected,
            revision: Some("r1".into()),
            file_count: files.len(),
        },
        file_origins: files
            .iter()
            .map(|(path, _)| ((*path).to_owned(), origin(id.clone(), (*path).to_owned())))
            .collect(),
        layout,
    };
    (root, source)
}

pub fn library_layout() -> SourceLayout {
    SourceLayout {
        global_tenets_dirs: vec!["shared/tenets/".into()],
        global_workflows_dirs: vec!["shared/workflows".into()],
        standing_dirs: vec!["standing".into()],
        rubric_paths: vec!["shared/rubric.yaml".into()],
        projects_dir: Some("projects".into()),
        advisers_dir: Some("./advisers".into()),
        ..SourceLayout::default()
    }
}

pub fn library() -> (TempDir, SyncedSource) {
    let (root, source) = source(
        "library",
        RemoteKind::SilverBullet,
        &LIBRARY,
        library_layout(),
        |source_id, path| SourceOrigin::SilverBullet {
            source_id,
            space: "Shared".into(),
            read_only: path.ends_with("tone.md"),
            revision: Some(format!("rev {path}")),
            remote_path: path,
        },
    );
    fs::create_dir(root.path().join("projects/empty")).unwrap();
    (root, source)
}

pub fn market() -> (TempDir, SyncedSource) {
    let layout = SourceLayout {
        marketplace_root: Some(".".into()),
        workflow_names_dir: Some("workflow-names".into()),
        ..SourceLayout::default()
    };
    source(
        "market",
        RemoteKind::GitRepo,
        &CATALOG,
        layout,
        |source_id, relative_path| SourceOrigin::GitRemote {
            source_id,
            repo_url: "https://example.invalid/market.git".into(),
            relative_path,
            branch: "main".into(),
            read_only: false,
        },
    )
}

pub fn federation() -> ([TempDir; 2], WorkspaceSnapshot) {
    let (library_root, library) = library();
    let (market_root, market) = market();
    let snapshot = load_federated(&[library, market]).unwrap();
    ([library_root, market_root], snapshot)
}
