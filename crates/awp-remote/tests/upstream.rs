use awp_remote::{cached_upstream_files, fetch_upstream_files};
use std::{fs, path::Path, process::Command};

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(root)
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "user.name=Example",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().into()
}

#[test]
fn reads_only_requested_text_blobs_and_reuses_them_offline() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    git(dir, &["init", "-b", "main"]);
    fs::create_dir(dir.join("src")).unwrap();
    fs::write(dir.join("src/doc"), "base\n").unwrap();
    fs::write(dir.join("binary"), [255]).unwrap();
    git(dir, &["add", "src/doc", "binary"]);
    git(dir, &["commit", "-m", "initial"]);
    let pin = git(dir, &["rev-parse", "HEAD"]);
    git(dir, &["clone", "--bare", ".", "origin.git"]);
    let origin = dir.join("origin.git");
    git(&origin, &["config", "uploadpack.allowFilter", "true"]);
    let url = format!("file://{}", origin.display());
    let paths = ["src/doc".into(), "missing".into(), "src".into()];
    let cache = dir.join("cache");
    assert!(cached_upstream_files(&cache, &url, &pin, &paths).is_empty());
    let files = fetch_upstream_files(&cache, &url, &pin, &paths).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files["src/doc"], "base\n");
    assert_eq!(
        fetch_upstream_files(&cache, &url, "main", &paths[..1]).unwrap(),
        files
    );
    fs::rename(origin, dir.join("offline")).unwrap();
    assert_eq!(
        fetch_upstream_files(&cache, &url, &pin, &paths).unwrap(),
        files
    );
    assert!(fetch_upstream_files(&cache, &url, "main", &paths).is_err());
    assert_eq!(cached_upstream_files(&cache, &url, "main", &paths), files);
    assert_eq!(cached_upstream_files(&cache, &url, &pin, &paths), files);
    assert_eq!(
        fetch_upstream_files(&cache, &url, &pin, &paths[..1]).unwrap(),
        files
    );
}

#[test]
fn rejects_unsafe_requests_before_creating_cache() {
    let root = tempfile::tempdir().unwrap();
    let cache = root.path().join("cache");
    let url = "file:///absent";
    for path in [
        "", "../file", "a/../b", "/root", "-flag", "a:b", "a\\b", "bad\0",
    ] {
        assert!(fetch_upstream_files(&cache, url, "main", &[path.into()]).is_err());
    }
    for pin in ["", "-pin", "a..b", "a:b", "main\n"] {
        assert!(fetch_upstream_files(&cache, url, pin, &[]).is_err());
    }
    for bad in ["", "-url", "ext::bad", "https://host\n", "/tmp"] {
        assert!(fetch_upstream_files(&cache, bad, "main", &[]).is_err());
    }
    assert!(!cache.exists());
}

fn served(dir: &Path) -> String {
    git(dir, &["init", "-b", "main"]);
    git(dir, &["config", "uploadpack.allowFilter", "true"]);
    fs::write(dir.join("doc"), "first\n").unwrap();
    fs::write(dir.join("binary"), [255]).unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-m", "First"]);
    git(dir, &["rev-parse", "HEAD"])
}

#[test]
fn a_branch_is_resolved_again_while_a_commit_stays_fixed() {
    let root = tempfile::tempdir().unwrap();
    let origin = root.path().join("origin");
    fs::create_dir(&origin).unwrap();
    let first = served(&origin);
    let cache = root.path().join("cache");
    let url = format!("file://{}", origin.display());
    let paths = ["doc".to_owned()];
    let fetch = |pin: &str| fetch_upstream_files(&cache, &url, pin, &paths).unwrap()["doc"].clone();
    let cached = |pin: &str| cached_upstream_files(&cache, &url, pin, &paths);
    assert_eq!(fetch("main"), "first\n");
    assert_eq!(cached(&first)["doc"], "first\n");
    fs::write(origin.join("doc"), "second\n").unwrap();
    git(&origin, &["commit", "-am", "Second"]);
    assert_eq!(cached("main")["doc"], "first\n");
    assert_eq!(fetch("main"), "second\n");
    assert_eq!(fetch(&first), "first\n");
    assert_eq!(cached("main")["doc"], "second\n");
    fs::rename(&origin, root.path().join("away")).unwrap();
    assert!(fetch_upstream_files(&cache, &url, "main", &paths).is_err());
    assert_eq!(cached("main")["doc"], "second\n");
    assert_eq!(fetch(&first.to_uppercase()), "first\n");
}

#[test]
fn a_file_that_cannot_be_read_is_an_error_and_not_an_absence() {
    let root = tempfile::tempdir().unwrap();
    let origin = root.path().join("origin");
    fs::create_dir(&origin).unwrap();
    let pin = served(&origin);
    let cache = root.path().join("cache");
    let url = format!("file://{}", origin.display());
    let fetch = |path: &str| fetch_upstream_files(&cache, &url, &pin, &[path.to_owned()]);
    assert!(fetch("missing").unwrap().is_empty());
    let error = format!("{:#}", fetch("binary").unwrap_err());
    assert!(error.contains("binary is not UTF-8"), "{error}");
    let away = root.path().join("away");
    fs::rename(&origin, &away).unwrap();
    let error = format!("{:#}", fetch("doc").unwrap_err());
    assert!(error.contains("upstream file doc"), "{error}");
    assert!(fetch("missing").unwrap().is_empty());
    fs::rename(&away, &origin).unwrap();
    assert_eq!(fetch("doc").unwrap()["doc"], "first\n");
}
