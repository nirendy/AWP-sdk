mod publish;

use crate::{RemoteSourceSpec, command, disk};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, process::Command};

pub(crate) use publish::publish;

#[derive(Deserialize, Serialize)]
struct Mirror {
    repo_url: String,
    branch: String,
    revision: String,
}

pub(crate) fn git(dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR")
        .env("GIT_LITERAL_PATHSPECS", "1")
        .env("GIT_TERMINAL_PROMPT", "0");
    cmd
}

fn output(cmd: &mut Command) -> Result<String> {
    Ok(String::from_utf8(command::run(cmd)?.stdout)?
        .trim()
        .to_owned())
}

fn metadata(root: &Path) -> Result<std::path::PathBuf> {
    let dir = root.join(".git");
    disk::directory(root, &dir)?;
    disk::target(&dir, "awp-cache.json")
}

pub(crate) fn cached(spec: &RemoteSourceSpec, root: &Path) -> Result<Option<String>> {
    let RemoteSourceSpec::GitRepo {
        repo_url, branch, ..
    } = spec
    else {
        anyhow::bail!("Expected a Git source");
    };
    if !root.try_exists()? {
        return Ok(None);
    }
    let path = metadata(root)?;
    ensure!(
        path.try_exists()?,
        "Refusing unmanaged Git checkout {}",
        root.display()
    );
    let mirror: Mirror = serde_json::from_slice(&fs::read(path)?)?;
    ensure!(
        mirror.repo_url == *repo_url && mirror.branch == *branch,
        "Git cache belongs to another source or branch"
    );
    Ok(Some(mirror.revision))
}

fn record(root: &Path, repo_url: &str, branch: &str) -> Result<()> {
    let mirror = Mirror {
        repo_url: repo_url.to_owned(),
        branch: branch.to_owned(),
        revision: output(git(root).args(["rev-parse", "HEAD"]))?,
    };
    disk::write(
        &root.join(".git"),
        "awp-cache.json",
        &serde_json::to_vec(&mirror)?,
    )
}

fn clone_into(root: &Path, repo_url: &str, branch: &str) -> Result<()> {
    let parent = root.parent().context("No cache directory")?;
    fs::create_dir_all(parent)?;
    let temp = parent.join(format!(".clone-{}", disk::unique()));
    fs::create_dir(&temp)?;
    let clone = || -> Result<()> {
        command::run(
            git(parent)
                .args([
                    "clone",
                    "--no-local",
                    "--single-branch",
                    "--branch",
                    branch,
                    "--",
                    repo_url,
                ])
                .arg(std::path::absolute(&temp)?),
        )?;
        record(&temp, repo_url, branch)?;
        fs::rename(&temp, root)?;
        Ok(())
    };
    let result = clone();
    if result.is_err() {
        let _ = fs::remove_dir_all(temp);
    }
    result
}

fn fetch(spec: &RemoteSourceSpec, root: &Path) -> Result<String> {
    let RemoteSourceSpec::GitRepo {
        repo_url, branch, ..
    } = spec
    else {
        anyhow::bail!("Expected a Git source");
    };
    let upstream = format!("refs/remotes/origin/{branch}");
    if cached(spec, root)?.is_none() {
        clone_into(root, repo_url, branch)?;
    } else {
        let top = output(git(root).args(["rev-parse", "--show-toplevel"]))?;
        ensure!(
            Path::new(&top).canonicalize()? == root.canonicalize()?,
            "Git checkout is outside its cache"
        );
        for args in [
            ["remote", "get-url", "origin"].as_slice(),
            &["remote", "get-url", "--push", "origin"],
        ] {
            ensure!(
                output(git(root).args(args))? == *repo_url,
                "Git origin differs from manifest"
            );
        }
        command::run(git(root).args([
            "fetch",
            "origin",
            &format!("+refs/heads/{branch}:{upstream}"),
        ]))?;
    }
    output(git(root).args(["rev-parse", "--verify", &upstream]))
}

pub(crate) fn sync(spec: &RemoteSourceSpec, root: &Path) -> Result<()> {
    let RemoteSourceSpec::GitRepo {
        repo_url, branch, ..
    } = spec
    else {
        anyhow::bail!("Expected a Git source");
    };
    let revision = fetch(spec, root)?;
    command::run(git(root).args(["checkout", "--detach", "--force", &revision]))?;
    record(root, repo_url, branch)
}

pub(crate) fn tracked_paths(root: &Path) -> Result<Vec<String>> {
    let tree = command::run(git(root).args(["ls-tree", "-r", "-z", "--name-only", "HEAD"]))?;
    let paths = String::from_utf8(tree.stdout)?;
    let mut files = Vec::new();
    for relative in paths.split_terminator('\0') {
        let path = root.join(relative);
        disk::directory(root, path.parent().context("Missing Git path parent")?)?;
        if disk::metadata(&path)?.is_some_and(|meta| meta.is_file()) {
            files.push(relative.to_owned());
        }
    }
    Ok(files)
}
