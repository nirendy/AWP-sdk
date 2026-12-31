use awp_core::{DiffLineKind, PublishMode};
use awp_remote::{
    RemoteSourceSpec, diff_lines, is_manifest_path, load_cached_sources, load_manifest,
    preview_publish, publish_changes,
};
use std::{fs, path::Path};
use tempfile::tempdir;

#[test]
fn paths_are_relative_to_the_manifest_or_home_independent_of_the_process_directory() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("workspace.yml");
    fs::write(
        &path,
        r#"
version: 1
name: Example
cache_dir: local-cache
sources:
  - {kind: local, id: one, label: First, path: ./project}
  - {kind: local, id: two, label: Second, path: ~/projects}
"#,
    )
    .unwrap();
    let manifest = load_manifest(&path).unwrap();
    assert_eq!(manifest.cache_dir, temp.path().join("local-cache"));
    let [
        RemoteSourceSpec::Local { path: first, .. },
        RemoteSourceSpec::Local { path: second, .. },
    ] = manifest.sources.as_slice()
    else {
        panic!("Expected local sources");
    };
    assert_eq!(*first, temp.path().join("project"));
    assert_eq!(*second, dirs::home_dir().unwrap().join("projects"));
    assert!(is_manifest_path(&path));
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/remote-manifest.yaml");
    assert!(is_manifest_path(&example));
    let mut example = load_manifest(&example).unwrap();
    assert!(example.cache_dir.starts_with(dirs::home_dir().unwrap()));
    example.cache_dir = temp.path().join("empty");
    let sources = load_cached_sources(&example).unwrap();
    let snapshot = awp_workspace::load_federated(&sources).unwrap();
    assert!(!snapshot.files.is_empty());
    assert!(
        snapshot
            .files
            .iter()
            .all(|file| matches!(file.origin, awp_core::SourceOrigin::LocalManaged { .. }))
    );
    assert!(!is_manifest_path(Path::new("file.yaml.awp")));
}

#[test]
fn rejects_ambiguous_ids_unsafe_arguments_and_traversal_before_sync() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("workspace.yml");
    for (source, expected) in [
        ("kind: local, id: other, path: ../outside", "Path traversal"),
        ("kind: local, id: first, path: project", "Duplicate source"),
        ("kind: local, id: '', path: project", "invalid source ID"),
        (
            "kind: silverbullet, id: other, space: --url",
            "Unsafe argument",
        ),
        (
            "kind: silverbullet, id: other, space: Docs, commit_prefix: ../",
            "Unsafe relative",
        ),
        (
            "kind: silverbullet, id: other, space: Docs, layout: {projects_dir: /tmp}",
            "Unsafe relative",
        ),
        (
            "kind: git_repo, id: other, repo_url: --upload-pack=other",
            "Unsafe argument",
        ),
        (
            "kind: git_repo, id: other, repo_url: 'ext::run something'",
            "Invalid Git URL",
        ),
        (
            "kind: git_repo, id: other, repo_url: https://example.invalid/one/../two",
            "Unsafe Git URL",
        ),
        (
            "kind: git_repo, id: other, repo_url: 'https://example.invalid/one;bad'",
            "Unsafe argument",
        ),
        (
            "kind: git_repo, id: other, repo_url: git@example.invalid:org/catalog.git, branch: --force",
            "Unsafe Git branch",
        ),
        (
            "kind: git_repo, id: other, repo_url: /repo.git, branch_prefix: ../",
            "Unsafe Git branch",
        ),
        (
            "kind: git_repo, id: other, repo_url: /repo.git, check_command: []",
            "unknown field",
        ),
    ] {
        fs::write(&path, format!("version: 1\nname: Example\ncache_dir: cache\nsources:\n  - {{kind: local, id: first, path: project, label: One}}\n  - {{label: Two, {source}}}\n")).unwrap();
        let err = load_manifest(&path).unwrap_err();
        assert!(format!("{err:#}").contains(expected), "{source}: {err:#}");
    }
}

#[test]
fn line_diff_preserves_repeated_context_and_detects_a_changed_line_ending() {
    let (lines, added, removed) = diff_lines("a\nb\na\nc\n", "a\nx\nb\na\nd\n");
    assert_eq!((added, removed), (2, 1));
    let view = lines
        .iter()
        .map(|line| (line.kind, line.text.as_str()))
        .collect::<Vec<_>>();
    use DiffLineKind::{Added, Context, Removed};
    assert_eq!(
        view,
        [
            (Context, "a"),
            (Added, "x"),
            (Context, "b"),
            (Context, "a"),
            (Removed, "c"),
            (Added, "d")
        ]
    );
    let (_, added, removed) = diff_lines("a", "a\n");
    assert_eq!((added, removed), (1, 1));
}

#[test]
fn equal_named_local_files_in_different_sources_have_separate_previews_and_writes() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("multi.yaml");
    fs::write(&path,r#"
version: 1
name: Projects
cache_dir: cache
sources:
  - {kind: local, id: first, label: One, path: first, layout: {awp_roots: ["."]}, read_only: ["*.awp"]}
  - {kind: local, id: second, label: Two, path: second, layout: {awp_roots: ["."]}}
"#).unwrap();
    for dir in ["first", "second"] {
        fs::create_dir(tmp.path().join(dir)).unwrap();
        fs::write(
            tmp.path().join(dir).join("rules.awp"),
            format!("module {dir}\n"),
        )
        .unwrap();
    }
    let manifest = load_manifest(&path).unwrap();
    let sources = load_cached_sources(&manifest).unwrap();
    let mut snapshot = awp_workspace::load_federated(&sources).unwrap();
    assert!(
        preview_publish(&manifest, &snapshot, &[])
            .unwrap()
            .is_empty()
    );
    for file in &mut snapshot.files {
        file.content.push('\n');
    }
    let preview = preview_publish(&manifest, &snapshot, &[]).unwrap();
    assert_eq!(preview.len(), 2);
    assert_eq!(preview[0].changes[0].added, 1);
    assert!(preview[0].blocked_reason.is_some());
    assert!(preview[1].blocked_reason.is_none());
    let files = [preview[1].changes[0].file.clone()];
    let result = publish_changes(&manifest, &snapshot, &sources[1].id, &files, "Save").unwrap();
    assert_eq!(result.mode, PublishMode::LocalWrite);
    assert_eq!(
        fs::read_to_string(sources[0].root.join("rules.awp")).unwrap(),
        "module first\n"
    );
    assert_eq!(
        fs::read_to_string(sources[1].root.join("rules.awp")).unwrap(),
        "module second\n\n"
    );
}

#[test]
fn manifest_cannot_select_programs_or_implicitly_read_an_entire_space() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("sources.yaml");
    let docs = "kind: silverbullet, space: Docs, layout: {projects_dir: work}";
    let repo = "kind: git_repo, repo_url: /repo.git";
    for (source, field) in [
        (docs, "cli_bin: /tmp/script"),
        (docs, "commit_tool: /tmp/script"),
        (repo, "pr_bin: /tmp/script"),
        (repo, "check_command: [/tmp/script]"),
        (repo, "unknown: command"),
    ] {
        fs::write(&path, format!("version: 1\nname: Test\ncache_dir: cache\nsources:\n  - {{id: docs, label: Docs, {source}, {field}}}\n")).unwrap();
        let err = load_manifest(&path).unwrap_err();
        assert!(
            format!("{err:#}").contains("unknown field"),
            "{field}: {err:#}"
        );
    }
    for layout in ["{}", "{awp_roots: []}", "{rubric_paths: [report.yaml]}"] {
        fs::write(&path, format!("version: 1\nname: Test\ncache_dir: cache\nsources:\n  - {{id: docs, label: Docs, kind: silverbullet, space: Docs, layout: {layout}}}\n")).unwrap();
        let err = load_manifest(&path).unwrap_err();
        assert!(
            err.to_string().contains("explicit root directory"),
            "{err:#}"
        );
    }
}

#[test]
fn local_globs_apply_to_both_indexed_files_and_new_targets() {
    use awp_core::{FileId, PublishBlockReason, SourceFile, SourceOrigin};
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("sources.yaml");
    fs::write(&path, r#"
version: 1
name: Projects
cache_dir: cache
sources:
  - {kind: local, id: notes, label: Notes, path: notes, layout: {awp_roots: ["."]}, read_only: ["locked/**"]}
"#).unwrap();
    let root = tmp.path().join("notes");
    fs::create_dir_all(root.join("locked")).unwrap();
    fs::write(root.join("locked/one.awp"), "module one").unwrap();
    let manifest = load_manifest(&path).unwrap();
    let sources = awp_remote::sync_manifest(&manifest).unwrap();
    let source = &sources[0];
    let origin = &source.file_origins["locked/one.awp"];
    assert_eq!(
        *origin,
        SourceOrigin::LocalManaged {
            source_id: source.id.clone(),
            relative_path: "locked/one.awp".into(),
            read_only: true,
        }
    );
    assert_eq!(origin.source_id(), Some(&source.id));
    assert!(origin.is_read_only());
    let mut snapshot = awp_workspace::load_federated(&sources).unwrap();
    snapshot.files[0].content = "module edited".into();
    let mut created = SourceFile::local(
        FileId::new("locked/new.awp"),
        root.join("locked/new.awp").to_string_lossy(),
        "module created",
        1,
    );
    snapshot.files.push(created.clone());
    created.id = FileId::new("locked/third.awp");
    created.path = root.join("locked/third.awp").to_str().unwrap().to_owned();
    created.origin = SourceOrigin::LocalManaged {
        source_id: source.id.clone(),
        relative_path: "locked/third.awp".into(),
        read_only: false,
    };
    snapshot.files.push(created);
    for file in &snapshot.files {
        let ids = std::slice::from_ref(&file.id);
        let preview = preview_publish(&manifest, &snapshot, ids).unwrap();
        assert_eq!(
            preview[0].blocked_reason,
            Some(PublishBlockReason::ReadOnlyPath {
                file: file.id.clone()
            })
        );
        let err = publish_changes(&manifest, &snapshot, &source.id, ids, "Save").unwrap_err();
        assert!(err.to_string().contains("read-only"), "{err:#}");
    }
    assert_eq!(
        fs::read_to_string(root.join("locked/one.awp")).unwrap(),
        "module one"
    );
    assert_eq!(fs::read_dir(root.join("locked")).unwrap().count(), 1);
}

#[test]
fn large_diffs_keep_shared_ends_and_bound_work_in_the_middle() {
    use DiffLineKind::{Added, Context, Removed};
    let prefix = "common\n".repeat(10_000);
    let left = "old\n".repeat(10_000);
    let right = "new\n".repeat(10_000);
    let (lines, added, removed) = diff_lines(
        &format!("{prefix}{left}shared\nold\nend\n"),
        &format!("{prefix}{right}shared\nnew\nend\n"),
    );
    assert_eq!((added, removed), (10_002, 10_002));
    assert!(lines[..10_000].iter().all(|line| line.kind == Context));
    assert!(
        lines[10_000..20_002]
            .iter()
            .all(|line| line.kind == Removed)
    );
    assert!(lines[20_002..30_004].iter().all(|line| line.kind == Added));
    assert_eq!(lines.last().unwrap().kind, Context);
    let (_, added, removed) = diff_lines(
        &format!("{prefix}a\nshared\nb\n{prefix}"),
        &format!("{prefix}x\nshared\ny\n{prefix}"),
    );
    assert_eq!((added, removed), (2, 2));
}

#[test]
fn refreshed_permissions_and_revisions_do_not_hide_a_change_of_target() {
    use awp_core::{SourceId, SourceOrigin};
    let local = |id: &str, path: &str, read_only| SourceOrigin::LocalManaged {
        source_id: SourceId::new(id),
        relative_path: path.into(),
        read_only,
    };
    let space = |name: &str, revision: &str| SourceOrigin::SilverBullet {
        source_id: SourceId::new("docs"),
        space: name.into(),
        remote_path: "a.md".into(),
        revision: Some(revision.into()),
        read_only: false,
    };
    let git = |repo: &str, branch: &str| SourceOrigin::GitRemote {
        source_id: SourceId::new("docs"),
        repo_url: repo.into(),
        relative_path: "a.md".into(),
        branch: branch.into(),
        read_only: false,
    };
    let original = local("docs", "a.md", false);
    assert!(original.same_target(&local("docs", "a.md", true)));
    assert!(!original.same_target(&local("other", "a.md", false)));
    assert!(!original.same_target(&local("docs", "other.md", false)));
    assert!(!original.same_target(&SourceOrigin::Local));
    let first = space("Docs", "r1");
    assert!(first.same_target(&space("Docs", "r2")));
    assert!(!first.same_target(&space("Other", "r1")));
    assert!(!first.same_target(&original));
    let main = git("docs", "main");
    assert!(!main.same_target(&first));
    assert!(!main.same_target(&git("docs", "dev")));
    assert!(!main.same_target(&git("other", "main")));
}

#[test]
fn rulings_and_manifest_patches_survive_reanalysis_without_masking_new_drift() {
    use awp_core::{OverlapDecision, RetirementReason, SurfaceFindingKind};
    use awp_workspace::{analyze_surfaces, reanalyze, software_patch_findings};
    let dir = tempdir().unwrap();
    let path = dir.path().join("workspace.yaml");
    fs::create_dir(dir.path().join("docs")).unwrap();
    for name in ["guide.md", "copy.md"] {
        fs::write(dir.path().join("docs").join(name), "Read the draft.").unwrap();
    }
    fs::write(
        dir.path().join("docs/rules.awp"),
        r#"module rules
premise Bug { statement "The editor drops text." when_false "All text is kept." status falsified }
"#,
    )
    .unwrap();
    fs::write(&path,r#"version: 1
name: Editing
cache_dir: cache
sources:
  - {kind: local, id: docs, label: Editing, path: docs, layout: {awp_roots: ["."]}}
harnesses:
  - {id: editor, name: Editor, instruction_files: [guide.md, copy.md]}
surfaces:
  - {id: guide, name: Guide, owner: author, file: guide.md, defines: [review]}
  - {id: copy, name: Copy, owner: reviewer, file: copy.md, defines: [review], origin: built, built_from: guide}
overlap_rulings:
  - {left: guide, right: copy, ruling: intended_copy, reason: Shared policy}
software_patches:
  - id: rules#software_patch:keep-text
    name: Keep text
    scope: {repo: books}
    target_software: Editor
    why: Preserve text
    bug_premise: rules#premise:bug
    status: accepted
"#).unwrap();
    let manifest = load_manifest(&path).unwrap();
    let mut s = manifest
        .snapshot(&load_cached_sources(&manifest).unwrap())
        .unwrap();
    let report = analyze_surfaces(&s);
    assert_eq!(report.load_orders["editor"], ["guide", "copy"]);
    assert!(report.findings.is_empty());
    assert_eq!(report.rulings[0].decision, OverlapDecision::IntendedCopy);
    s.files
        .iter_mut()
        .find(|f| f.id.as_str() == "copy.md")
        .unwrap()
        .content
        .push('!');
    let s = reanalyze(&s);
    let after = analyze_surfaces(&s);
    assert_eq!(after.findings.len(), 1);
    assert_eq!(
        after.findings[0].kind,
        SurfaceFindingKind::BuiltVsSourceDrift
    );
    assert_eq!(
        software_patch_findings(&s, "2028-01-01", None)[0].reason,
        RetirementReason::BugFalsified
    );
    assert_eq!(s.falsifications[0].ready_to_retire.len(), 1);
    let named = awp_workspace::resolve_symbol(&s, "keep-text");
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].id, s.software_patches[0].id.clone().into());
    assert_eq!(named[0].span, None);
    assert_eq!(named[0].scope, s.patch_owner(&s.software_patches[0]));
    assert!(awp_workspace::plan_rename(&s, &named[0].id, "Other").is_err());

    let rules = dir.path().join("docs/rules.awp");
    let twin = "software_patch KeepText { target_software \"Editor\" why \"Again\" }";
    fs::write(&rules, fs::read_to_string(&rules).unwrap() + twin).unwrap();
    let sources = load_cached_sources(&manifest).unwrap();
    let twice = manifest.snapshot(&sources).unwrap();
    assert_eq!(twice.software_patches, s.software_patches);
    assert_eq!(twice.stats.error_count, 1, "{:?}", twice.diagnostics);

    let text = fs::read_to_string(&path).unwrap();
    let rated = |percent: usize| {
        let line = format!("    why: Preserve text\n    confidence: {percent}\n");
        fs::write(&path, text.replace("    why: Preserve text\n", &line)).unwrap();
        load_manifest(&path)
    };
    assert!(rated(100).is_ok());
    let refused = format!("{:#}", rated(101).unwrap_err());
    assert!(refused.contains("Invalid confidence"), "{refused}");
}

#[test]
fn a_harness_cycle_or_unknown_base_rejects_the_manifest() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("workspace.yml");
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/composition.yaml");
    let phone = load_manifest(&example).unwrap().harnesses.pop().unwrap();
    assert_eq!(phone.extends.as_deref(), Some("desktop"));
    for (base, expected) in [("one", "cycle"), ("lost", "No declaration for lost")] {
        let text = format!(
            "version: 1\nname: Example\ncache_dir: cache\nsources:\n  - {{kind: local, id: a, label: A, path: a}}\nharnesses:\n  - {{id: one, name: One, extends: {base}}}\n"
        );
        fs::write(&path, text).unwrap();
        let error = format!("{:#}", load_manifest(&path).unwrap_err());
        assert!(error.contains(expected), "{error}");
    }
}
