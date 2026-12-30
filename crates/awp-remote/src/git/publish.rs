use super::{fetch, git, output};
use crate::{PrTool, RemoteSourceSpec, ToolOverrides, command, disk, publish::Change};
use anyhow::{Context, Result, ensure};
use awp_core::{PublishMode, PublishResult, kebab_slug};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

struct Worktree<'a> {
    mirror: &'a Path,
    path: PathBuf,
    unpublished: Option<String>,
}

impl<'a> Worktree<'a> {
    fn create(mirror: &'a Path, cache: &Path, branch: &str, revision: &str) -> Result<Self> {
        let parent = cache.join("worktrees");
        disk::directory(cache, &parent)?;
        fs::create_dir_all(&parent)?;
        let path = std::path::absolute(parent.join(disk::unique()))?;
        fs::create_dir(&path)?;
        let mut tree = Self {
            mirror,
            path,
            unpublished: None,
        };
        command::run(git(mirror).args(["branch", "--", branch, revision]))?;
        tree.unpublished = Some(branch.to_owned());
        command::run(
            git(mirror)
                .args(["worktree", "add", "--"])
                .arg(&tree.path)
                .arg(branch),
        )?;
        Ok(tree)
    }
}

impl Drop for Worktree<'_> {
    fn drop(&mut self) {
        let _ = git(self.mirror)
            .args(["worktree", "remove", "--force", "--force"])
            .arg(&self.path)
            .output();
        let _ = fs::remove_dir_all(&self.path);
        if let Some(branch) = &self.unpublished {
            let _ = git(self.mirror)
                .args(["branch", "-D", "--", branch])
                .output();
        }
    }
}

fn open_pr(
    spec: &RemoteSourceSpec,
    tree: &Path,
    head: &str,
    title: &str,
    message: &str,
    tools: &ToolOverrides,
) -> Result<Option<String>> {
    let RemoteSourceSpec::GitRepo {
        pr_tool,
        pr_host,
        branch,
        ..
    } = spec
    else {
        anyhow::bail!("Expected a Git source");
    };
    let mut cmd = match pr_tool {
        PrTool::Forgejo => {
            let mut cmd = Command::new(&tools.fj);
            cmd.arg("pr");
            if let Some(host) = pr_host {
                cmd.args(["-H", host]);
            }
            cmd.arg("-C").arg(tree).args([
                "create", title, "--body", message, "--base", branch, "--head", head,
            ]);
            cmd
        }
        PrTool::GitHub => {
            let mut cmd = Command::new(&tools.gh);
            cmd.args([
                "pr", "create", "--base", branch, "--head", head, "--title", title, "--body",
                message,
            ]);
            cmd
        }
    };
    let result = command::run(cmd.current_dir(tree))?;
    for stream in [&result.stdout, &result.stderr] {
        let text = String::from_utf8_lossy(stream);
        if let Some(url) = text
            .split_whitespace()
            .map(|word| word.trim_matches(['<', '>', '(', ')', '"', ',', '.', '\'']))
            .find(|word| word.starts_with("https://") || word.starts_with("http://"))
        {
            return Ok(Some(url.to_owned()));
        }
    }
    Ok(None)
}

pub(crate) fn publish(
    spec: &RemoteSourceSpec,
    cache: &Path,
    changes: &[Change<'_>],
    message: &str,
    loaded: &str,
    tools: &ToolOverrides,
) -> Result<PublishResult> {
    let RemoteSourceSpec::GitRepo { branch_prefix, .. } = spec else {
        anyhow::bail!("Expected a Git source");
    };
    let mirror = spec.root(cache)?;
    let revision = fetch(spec, &mirror)?;
    ensure!(
        loaded == revision,
        "Git branch changed. Sync before publishing."
    );
    let title = message.trim().lines().next().context("Empty PR title")?;
    let slug: String = kebab_slug(title).chars().take(40).collect();
    let slug = if slug.is_empty() { "change" } else { &slug };
    let head = format!(
        "{branch_prefix}{slug}-{}",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    );
    let mut tree = Worktree::create(&mirror, cache, &head, &revision)?;
    let paths: Vec<_> = changes.iter().map(|change| change.relative).collect();
    for path in &paths {
        disk::target(&tree.path, path)?;
    }
    for change in changes {
        disk::write(&tree.path, change.relative, change.file.content.as_bytes())?;
    }
    if let Some(cmd) = &tools.check_command {
        let (program, args) = cmd.split_first().context("Empty check command")?;
        command::run(Command::new(program).args(args).current_dir(&tree.path))
            .context("Check command failed")?;
    }
    for change in changes {
        let path = disk::target(&tree.path, change.relative)?;
        ensure!(
            fs::read(&path)? == change.file.content.as_bytes(),
            "Check command changed {}. Review before publishing.",
            change.relative
        );
    }
    command::run(git(&tree.path).args(["add", "--"]).args(&paths))?;
    command::run(
        git(&tree.path)
            .args(["commit", "-m", message, "--only", "--"])
            .args(&paths),
    )?;
    let commit = output(git(&tree.path).args(["rev-parse", "HEAD"]))?;
    command::run(git(&tree.path).args(["push", "-u", "origin", &head]))?;
    tree.unpublished = None;
    let url = open_pr(spec, &tree.path, &head, title, message, tools).with_context(|| {
        format!("Pushed {head} at {commit}, but could not open the pull request")
    })?;
    Ok(PublishResult {
        mode: PublishMode::GitPullRequest,
        commit: Some(commit),
        pr_url: url,
        branch: Some(head),
        files: paths.into_iter().map(String::from).collect(),
    })
}
