#![cfg(unix)]

mod common;

use awp_core::{PublishMode, SourceOrigin, SyncState};
use awp_remote::{
    PrTool, RemoteSourceSpec, ToolOverrides, WorkspaceManifest, load_cached_sources, load_manifest,
    publish_changes_with_tools, sync_manifest,
};
use common::{edit, script};
use std::{fs, os::unix::fs::symlink, path::Path, process::Command};
use tempfile::{TempDir, tempdir};

fn git(dir: &Path, args: &[&str]) -> String {
    let result = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap().trim().to_owned()
}

fn identity(dir: &Path) {
    git(dir, &["config", "user.name", "Example"]);
    git(dir, &["config", "user.email", "author@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    git(dir, &["config", "core.hooksPath", "/dev/null"]);
}

fn setup() -> (TempDir, WorkspaceManifest, ToolOverrides) {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "--bare", "-b", "main", "remote.git"]);
    git(root, &["init", "-b", "main", "checkout"]);
    let repo = root.join("checkout");
    identity(&repo);
    fs::write(repo.join("rules.awp"), "old\n").unwrap();
    fs::write(repo.join("locked.awp"), "locked\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "Initial"]);
    git(&repo, &["remote", "add", "origin", "../remote.git"]);
    git(&repo, &["push", "origin", "main"]);
    fs::write(repo.join("rules.awp"), "in progress\n").unwrap();
    script(
        &root.join("check"),
        r#"
import pathlib
assert pathlib.Path('rules.awp').read_text() == 'edited rules.awp\n★\n'
"#,
    );
    script(
        &root.join("pr"),
        r#"
import sys, pathlib
tree = pathlib.Path.cwd()
assert tree.parent.name == 'worktrees'
assert (tree/'rules.awp').read_text() == 'edited rules.awp\n★\n'
args = sys.argv[1:]
if '-H' in args:
    assert args[:4] == ['pr','-H','example.invalid','-C']
    assert pathlib.Path(args[4]).resolve() == tree
    assert args[5:12] == ['create','Update rules','--body','Update rules\n\nDetails','--base','main','--head']
    assert args[12].startswith('awp/update-rules-')
    print('PR opened: https://example.invalid/project/pulls/42',file=sys.stderr)
else:
    assert args[:5] == ['pr','create','--base','main','--head']
    assert args[6:] == ['--title','Update rules','--body','Update rules\n\nDetails']
    print('https://example.invalid/project/pull/44')
"#,
    );
    let path = root.join("git.yaml");
    fs::write(
        &path,
        format!(
            r#"
version: 1
name: Test
cache_dir: cache
sources:
  - kind: git_repo
    id: catalog
    label: Catalog
    repo_url: {0}/remote.git
    pr_host: example.invalid
    read_only: ["locked.*"]
"#,
            root.display()
        ),
    )
    .unwrap();
    let manifest = load_manifest(&path).unwrap();
    let tools = ToolOverrides {
        gh: root.join("pr"),
        fj: root.join("pr"),
        check_command: Some(vec![root.join("check").to_str().unwrap().to_owned()]),
        ..Default::default()
    };
    (tmp, manifest, tools)
}

fn no_worktrees(manifest: &WorkspaceManifest, mirror: &Path) {
    assert_eq!(
        fs::read_dir(manifest.cache_dir.join("worktrees"))
            .unwrap()
            .count(),
        0
    );
    assert_eq!(
        git(mirror, &["worktree", "list", "--porcelain"])
            .matches("worktree ")
            .count(),
        1
    );
}

#[test]
fn pull_requests_change_only_a_disposable_worktree_and_a_new_remote_branch() {
    let (tmp, mut manifest, tools) = setup();
    assert_eq!(
        load_cached_sources(&manifest).unwrap()[0].status.state,
        SyncState::Idle
    );
    let source = sync_manifest(&manifest).unwrap().remove(0);
    assert_eq!(source.status.state, SyncState::Connected);
    assert!(source.file_origins["locked.awp"].is_read_only());
    fs::write(source.root.join("untracked.awp"), "not in HEAD").unwrap();
    assert_eq!(load_cached_sources(&manifest).unwrap()[0], source);
    assert_eq!(sync_manifest(&manifest).unwrap()[0], source);
    identity(&source.root);
    let snapshot = edit(&source, &["rules.awp"]);
    let files = [snapshot.files[0].id.clone()];
    let remote = tmp.path().join("remote.git");
    for (tool, url) in [
        (PrTool::Forgejo, "https://example.invalid/project/pulls/42"),
        (PrTool::GitHub, "https://example.invalid/project/pull/44"),
    ] {
        if let RemoteSourceSpec::GitRepo { pr_tool, .. } = &mut manifest.sources[0] {
            *pr_tool = tool;
        }
        let result = publish_changes_with_tools(
            &manifest,
            &snapshot,
            &source.id,
            &files,
            "Update rules\n\nDetails",
            &tools,
        )
        .unwrap();
        assert_eq!(result.mode, PublishMode::GitPullRequest);
        assert_eq!(result.pr_url.as_deref(), Some(url));
        let head = result.branch.unwrap();
        assert_eq!(git(&remote, &["rev-parse", &head]), result.commit.unwrap());
        assert_eq!(
            git(&remote, &["show", &format!("{head}:rules.awp")]),
            "edited rules.awp\n★"
        );
        assert_eq!(git(&remote, &["show", "main:rules.awp"]), "old");
        assert_eq!(
            fs::read_to_string(source.root.join("rules.awp")).unwrap(),
            "old\n"
        );
        assert_eq!(
            fs::read_to_string(tmp.path().join("checkout/rules.awp")).unwrap(),
            "in progress\n"
        );
        no_worktrees(&manifest, &source.root);
    }
    fs::rename(remote, tmp.path().join("unavailable")).unwrap();
    let offline = sync_manifest(&manifest).unwrap().remove(0);
    assert!(matches!(offline.status.state, SyncState::Offline { .. }));
    assert_eq!(offline.file_origins, source.file_origins);
    assert_eq!(offline.status.revision, source.status.revision);
}

#[test]
fn failed_checks_and_new_upstream_symlinks_cannot_escape_the_worktree() {
    let (tmp, manifest, tools) = setup();
    let source = sync_manifest(&manifest).unwrap().remove(0);
    identity(&source.root);
    let mut snapshot = edit(&source, &["rules.awp"]);
    let files = [snapshot.files[0].id.clone()];
    script(&tmp.path().join("check"), "raise SystemExit(1)");
    let err = publish_changes_with_tools(
        &manifest,
        &snapshot,
        &source.id,
        &files,
        "Bad change",
        &tools,
    )
    .unwrap_err();
    assert!(err.to_string().contains("Check command failed"));
    no_worktrees(&manifest, &source.root);
    assert_eq!(git(&source.root, &["branch", "--list", "awp/*"]), "");
    let checkout = tmp.path().join("checkout");
    let target = tmp.path().join("outside");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("secret"), "untouched").unwrap();
    symlink(target.join("secret"), checkout.join("file-link")).unwrap();
    symlink(&target, checkout.join("dir-link")).unwrap();
    git(&checkout, &["add", "file-link", "dir-link"]);
    git(&checkout, &["commit", "-m", "Add links"]);
    git(&checkout, &["push", "origin", "main"]);
    let err = publish_changes_with_tools(
        &manifest,
        &snapshot,
        &source.id,
        &files,
        "Stale edit",
        &tools,
    )
    .unwrap_err();
    assert!(err.to_string().contains("branch changed"));
    snapshot.remote_sources[0].revision = Some(" ".into());
    let preview = awp_remote::preview_publish(&manifest, &snapshot, &files).unwrap();
    assert_eq!(
        preview[0].blocked_reason,
        Some(awp_core::PublishBlockReason::MissingRevision {
            file: files[0].clone()
        })
    );
    snapshot.remote_sources.clear();
    let err = publish_changes_with_tools(
        &manifest,
        &snapshot,
        &source.id,
        &files,
        "Missing base",
        &tools,
    )
    .unwrap_err();
    assert!(err.to_string().contains("Missing Git base revision"));
    snapshot.remote_sources.push(source.status.clone());
    snapshot.remote_sources[0].revision = Some(git(&checkout, &["rev-parse", "HEAD"]));
    for path in ["dir-link/secret", "file-link"] {
        if let SourceOrigin::GitRemote { relative_path, .. } = &mut snapshot.files[0].origin {
            *relative_path = path.into();
        }
        let err =
            publish_changes_with_tools(&manifest, &snapshot, &source.id, &files, "Unsafe", &tools)
                .unwrap_err();
        assert!(err.to_string().contains("Refusing link"), "{err:#}");
        no_worktrees(&manifest, &source.root);
        assert_eq!(
            fs::read_to_string(target.join("secret")).unwrap(),
            "untouched"
        );
    }
    assert_eq!(
        git(
            &tmp.path().join("remote.git"),
            &["branch", "--format=%(refname:short)"]
        ),
        "main"
    );
}

#[test]
fn a_user_checkout_cannot_be_assumed_to_be_a_managed_mirror() {
    let (tmp, manifest, _) = setup();
    let repos = manifest.cache_dir.join("repos");
    fs::create_dir_all(&repos).unwrap();
    let unexpected = repos.join("catalog");
    fs::rename(tmp.path().join("checkout"), &unexpected).unwrap();
    let err = sync_manifest(&manifest).unwrap_err();
    assert!(format!("{err:#}").contains("unmanaged Git checkout"));
    assert_eq!(
        fs::read_to_string(unexpected.join("rules.awp")).unwrap(),
        "in progress\n"
    );
}
