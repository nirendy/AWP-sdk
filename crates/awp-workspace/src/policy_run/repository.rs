use crate::load::{directory, posix, walk};
use anyhow::Result;
use awp_core::{PolicyViolation, rule_offset};
use globset::{GlobBuilder, GlobMatcher};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
    process::Command,
};

enum Entry {
    Written(String),
    Stored,
    Linked,
}

pub(super) struct Repository {
    root: PathBuf,
    files: BTreeMap<String, Entry>,
}

impl Repository {
    pub fn open(root: &Path) -> Result<Self> {
        let root = directory(root)?;
        let paths = match tracked(&root) {
            Some(paths) => paths,
            None => walked(&root)?,
        };
        let entries = paths.into_iter().filter_map(|path| {
            let entry = inspect(&root, &path)?;
            Some((path, entry))
        });
        Ok(Self {
            files: entries.collect(),
            root,
        })
    }

    pub fn written(files: BTreeMap<String, String>) -> Self {
        let files = files.into_iter();
        Self {
            root: PathBuf::new(),
            files: files
                .map(|(path, text)| (path, Entry::Written(text)))
                .collect(),
        }
    }

    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    pub fn is_link(&self, path: &str) -> bool {
        matches!(self.files.get(path), Some(Entry::Linked))
    }

    pub fn holds(&self, path: &str) -> bool {
        self.files.contains_key(path)
    }

    pub fn text(&self, path: &str) -> Result<String, PolicyViolation> {
        let refuse =
            |reason: &str| violation(format!("Cannot read the file. {reason}"), path, None);
        if let Some(Entry::Written(text)) = self.files.get(path) {
            return Ok(text.clone());
        }
        match inspect(&self.root, path) {
            Some(Entry::Stored) => {}
            Some(_) => return Err(refuse("The path goes through a symbolic link.")),
            None => return Err(refuse("It is not a regular file in the repository.")),
        }
        fs::canonicalize(self.root.join(path))
            .map_err(|error| refuse(&error.to_string()))
            .and_then(|file| match file.starts_with(&self.root) {
                true => fs::read_to_string(file).map_err(|error| refuse(&error.to_string())),
                false => Err(refuse("It is outside the repository.")),
            })
    }
}

fn inspect(root: &Path, path: &str) -> Option<Entry> {
    let mut place = root.to_owned();
    let mut is_file = false;
    for part in Path::new(path).components() {
        let Component::Normal(name) = part else {
            return None;
        };
        place.push(name);
        let kind = fs::symlink_metadata(&place).ok()?.file_type();
        if kind.is_symlink() {
            return Some(Entry::Linked);
        }
        is_file = kind.is_file();
    }
    is_file.then_some(Entry::Stored)
}

fn tracked(root: &Path) -> Option<BTreeSet<String>> {
    let mut command = Command::new("git");
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        command.env_remove(name);
    }
    let output = command
        .arg("-C")
        .arg(root)
        .args(["-c", "core.fsmonitor=false", "ls-files", "-z"])
        .args(["--cached", "--others", "--exclude-standard"])
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    let listed = String::from_utf8_lossy(&output.stdout);
    let paths: BTreeSet<_> = listed.split_terminator('\0').map(str::to_owned).collect();
    (!paths.is_empty()).then_some(paths)
}

fn walked(root: &Path) -> Result<BTreeSet<String>> {
    let mut paths = BTreeSet::new();
    for entry in walk(root) {
        let entry = entry?;
        if entry.file_type().is_file() || entry.path_is_symlink() {
            paths.insert(posix(entry.path().strip_prefix(root)?)?);
        }
    }
    Ok(paths)
}

pub(super) struct Globs(Vec<(String, GlobMatcher)>);

impl Globs {
    pub fn new(patterns: &[String]) -> Result<Self, String> {
        let globs = patterns.iter().map(|pattern| {
            let pattern = pattern.trim_start_matches("./").trim_end_matches('/');
            let glob = GlobBuilder::new(pattern).literal_separator(true).build();
            glob.map(|glob| (pattern.to_owned(), glob.compile_matcher()))
                .map_err(|error| error.to_string())
        });
        globs.collect::<Result<_, _>>().map(Self)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn matches(&self, path: &str) -> bool {
        self.0.iter().any(|(_, glob)| glob.is_match(path))
    }

    pub fn covers(&self, path: &str) -> bool {
        self.is_empty()
            || self.matches(path)
            || self.0.iter().any(|(pattern, _)| {
                let rest = path.strip_prefix(pattern.as_str());
                pattern == "." || rest.is_some_and(|rest| rest.starts_with('/'))
            })
    }

    pub fn unmatched<'a>(&'a self, paths: &'a [&str]) -> impl Iterator<Item = &'a str> {
        let unmatched = self
            .0
            .iter()
            .filter(|(_, glob)| !paths.iter().any(|path| glob.is_match(path)));
        unmatched.map(|(pattern, _)| pattern.as_str())
    }
}

pub(super) struct Lines(Vec<usize>);

impl Lines {
    pub fn new(text: &str) -> Self {
        Self(text.match_indices('\n').map(|(start, _)| start).collect())
    }

    pub fn at(&self, start: usize) -> usize {
        self.0.partition_point(|end| *end < start) + 1
    }
}

pub(super) fn line_at(text: &str, start: usize) -> usize {
    text[..start].matches('\n').count() + 1
}

pub(super) fn line_of(text: &str, id: &str) -> Option<usize> {
    rule_offset(text, id).map(|start| line_at(text, start))
}

pub(super) fn violation(
    message: impl Into<String>,
    file: &str,
    line: Option<usize>,
) -> PolicyViolation {
    PolicyViolation {
        message: message.into(),
        file: Some(file.to_owned()),
        line,
    }
}
