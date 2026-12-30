use crate::{command, disk, git::git, validation};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    process::Command,
};

fn hash(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

fn commit_of(pin: &str) -> Option<String> {
    let is_whole = matches!(pin.len(), 40 | 64) && pin.bytes().all(|c| c.is_ascii_hexdigit());
    is_whole.then(|| pin.to_ascii_lowercase())
}

struct Cache<'a> {
    root: &'a Path,
    repo: String,
    resolved: String,
    fixed: Option<String>,
}

impl<'a> Cache<'a> {
    fn new(root: &'a Path, url: &str, pin: &str) -> Result<Self> {
        ensure!(
            !url.contains(char::is_control)
                && ["https://", "http://", "ssh://", "git@", "file://"]
                    .iter()
                    .any(|prefix| url
                        .strip_prefix(prefix)
                        .is_some_and(|s| !s.trim().is_empty() && !s.starts_with('-'))),
            "Invalid upstream URL"
        );
        ensure!(
            !pin.is_empty()
                && !pin.starts_with('-')
                && !pin.contains("..")
                && pin
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._/-".contains(&c)),
            "Invalid upstream pin"
        );
        let repo = format!("upstreams/{}", hash(url));
        Ok(Self {
            root,
            resolved: format!("{repo}/refs/{}", hash(pin)),
            repo,
            fixed: commit_of(pin),
        })
    }

    fn last_commit(&self) -> Option<String> {
        self.fixed.clone().or_else(|| {
            let file = disk::target(self.root, &self.resolved).ok()?;
            commit_of(fs::read_to_string(file).ok()?.trim())
        })
    }

    fn blob(&self, commit: &str, path: &str) -> String {
        format!("{}/blobs/{commit}/{path}", self.repo)
    }

    fn read(&self, commit: &str, paths: &[String]) -> BTreeMap<String, String> {
        paths
            .iter()
            .filter_map(|path| {
                safe(path).ok()?;
                let file = disk::target(self.root, &self.blob(commit, path)).ok()?;
                Some((path.clone(), fs::read_to_string(file).ok()?))
            })
            .collect()
    }
}

fn safe(path: &str) -> Result<()> {
    ensure!(!path.contains(".."), "Invalid upstream path");
    validation::relative(path)
}

pub fn cached_upstream_files(
    cache_dir: &Path,
    repo_url: &str,
    pin: &str,
    paths: &[String],
) -> BTreeMap<String, String> {
    Cache::new(cache_dir, repo_url, pin)
        .ok()
        .and_then(|cache| Some(cache.read(&cache.last_commit()?, paths)))
        .unwrap_or_default()
}

fn isolated(dir: &Path) -> Command {
    let mut cmd = git(dir);
    cmd.args([
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "protocol.file.allow=user",
    ])
    .env_remove("GIT_OBJECT_DIRECTORY")
    .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES");
    cmd
}

pub fn fetch_upstream_files(
    cache_dir: &Path,
    repo_url: &str,
    pin: &str,
    paths: &[String],
) -> Result<BTreeMap<String, String>> {
    let cache = Cache::new(cache_dir, repo_url, pin)?;
    for path in paths {
        safe(path)?;
    }
    if let Some(commit) = &cache.fixed {
        let known = cache.read(commit, paths);
        if known.len() == paths.iter().collect::<BTreeSet<_>>().len() {
            return Ok(known);
        }
    }
    let dir = cache_dir.join(&cache.repo).join("repo.git");
    disk::directory(cache_dir, &dir)?;
    let _lock = disk::CacheLock::acquire(&cache_dir.join(&cache.repo))?;
    if !dir.join("HEAD").try_exists()? {
        fs::create_dir_all(&dir)?;
        command::run(isolated(&dir).args(["init", "--bare", "."]))?;
    }
    let run = || {
        let mut cmd = isolated(&dir);
        cmd.args([
            "--git-dir=.",
            "-c",
            "remote.origin.promisor=true",
            "-c",
            "remote.origin.partialclonefilter=blob:none",
            "-c",
        ])
        .arg(format!("remote.origin.url={repo_url}"));
        cmd
    };
    let reference = format!("refs/awp/{}", hash(pin));
    let is_known = |commit: &String| -> Result<bool> {
        Ok(run()
            .env("GIT_NO_LAZY_FETCH", "1")
            .args(["cat-file", "-e", &format!("{commit}^{{commit}}")])
            .output()?
            .status
            .success())
    };
    let commit = match &cache.fixed {
        Some(commit) if is_known(commit)? => commit.clone(),
        _ => {
            let fetch = |filtered: bool| {
                let mut cmd = run();
                cmd.args(["fetch", "--depth", "1"]);
                if filtered {
                    cmd.arg("--filter=blob:none");
                }
                command::run(cmd.args(["--", repo_url, pin]))
            };
            fetch(true).or_else(|_| fetch(false))?;
            command::run(run().args(["update-ref", &reference, "FETCH_HEAD^{commit}"]))?;
            let commit = command::run(run().args(["rev-parse", "--verify", &reference]))?;
            let commit = String::from_utf8(commit.stdout)?;
            let commit = commit_of(commit.trim());
            let commit = cache.fixed.clone().or(commit);
            commit.context("Git returned an invalid upstream commit")?
        }
    };
    let mut result = cache.read(&commit, paths);
    for path in paths {
        if result.contains_key(path) {
            continue;
        }
        let entry = command::run(run().args(["ls-tree", "-z", &commit, "--", path]))?;
        let entry = String::from_utf8(entry.stdout)?;
        let mut fields = entry.split(['\t', ' ']).skip(1);
        let (Some("blob"), Some(object)) = (fields.next(), fields.next()) else {
            continue;
        };
        let output = command::run(run().args(["cat-file", "blob", object]))
            .with_context(|| format!("Cannot read upstream file {path}"))?;
        let text = String::from_utf8(output.stdout)
            .with_context(|| format!("Upstream file {path} is not UTF-8 text"))?;
        disk::write(cache_dir, &cache.blob(&commit, path), text.as_bytes())?;
        result.insert(path.clone(), text);
    }
    if cache.fixed.is_none() {
        disk::write(cache_dir, &cache.resolved, commit.as_bytes())?;
    }
    Ok(result)
}
