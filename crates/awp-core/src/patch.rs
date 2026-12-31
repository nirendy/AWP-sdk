use DiffLineKind::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const LARGEST_COMPARISON: usize = 1_000_000;

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffLineKind {
    Context,
    Added,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffLine {
    #[serde(default)]
    pub old_line: Option<usize>,
    #[serde(default)]
    pub new_line: Option<usize>,
    pub kind: DiffLineKind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchTargetFile {
    pub path: String,
    pub hunks: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppliedFilePatch {
    pub path: String,
    pub base_text: String,
    pub before_selected: String,
    pub after_selected: String,
    pub selected_lines: Vec<DiffLine>,
    pub cumulative_lines: Vec<DiffLine>,
    pub failed_hunks: usize,
    #[serde(default)]
    pub cumulative_approximate: bool,
}

fn upstream_location(url: &str) -> Option<(&str, &str)> {
    let raw = url.trim().trim_end_matches('/');
    let (host, path) = match raw.strip_prefix("git@") {
        Some(remote) => remote.split_once(':')?,
        None => raw.split_once("://")?.1.split_once('/')?,
    };
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let path = path.trim_start_matches('/').trim_end_matches(".git");
    Some((host, path))
}

pub fn upstream_repo_key(url: &str) -> String {
    match upstream_location(url) {
        Some((host, path)) => [&host.to_lowercase(), path].join("/"),
        None => url.trim().trim_end_matches('/').into(),
    }
}

pub fn upstream_repo_titles<'a>(urls: impl Iterator<Item = &'a str>) -> BTreeMap<String, String> {
    let labels: BTreeMap<_, _> = urls
        .map(|url| (upstream_repo_key(url), upstream_repo_label(url)))
        .collect();
    let mut seen = BTreeSet::new();
    let shared: BTreeSet<_> = labels
        .values()
        .map(|label| label.to_lowercase())
        .filter(|label| !seen.insert(label.clone()))
        .collect();
    let title = |(key, label): (String, String)| {
        let place = key
            .strip_suffix(&label)
            .map(|place| place.trim_end_matches('/'));
        let title = match place.filter(|place| !place.is_empty()) {
            Some(place) if shared.contains(&label.to_lowercase()) => {
                [label.as_str(), place].join(" · ")
            }
            _ => label,
        };
        (key, title)
    };
    labels.into_iter().map(title).collect()
}

pub fn upstream_repo_label(url: &str) -> String {
    let Some((_, path)) = upstream_location(url) else {
        return url.into();
    };
    let mut parts = path.rsplit('/');
    match (parts.next(), parts.next()) {
        (Some(repo), Some(owner)) if !repo.is_empty() && !owner.is_empty() => {
            format!("{owner}/{repo}")
        }
        _ => url.into(),
    }
}

mod edit;
pub use edit::PatchEdit;

struct Hunk<'a> {
    bytes: std::ops::Range<usize>,
    start: usize,
    old: usize,
    new: usize,
    lines: Vec<(DiffLineKind, &'a str)>,
}

fn range(raw: &str, sign: char) -> Option<(usize, usize)> {
    let value = raw.strip_prefix(sign)?;
    let (start, len) = value.split_once(',').unwrap_or((value, "1"));
    Some((start.parse().ok()?, len.parse().ok()?))
}

fn header(line: &str) -> Option<Hunk<'_>> {
    let mut fields = line.strip_prefix("@@ ")?.split_whitespace();
    let (start, old) = range(fields.next()?, '-')?;
    let (_, new) = range(fields.next()?, '+')?;
    (fields.next()? == "@@").then(|| Hunk {
        bytes: 0..0,
        start: start.saturating_sub(usize::from(old != 0)),
        old,
        new,
        lines: vec![],
    })
}

fn target(raw: &str) -> Option<&str> {
    let name = raw.split('\t').next()?.trim_end_matches(['\r', '\n']);
    let path = name
        .strip_prefix("a/")
        .or_else(|| name.strip_prefix("b/"))
        .unwrap_or(name);
    (!path.is_empty() && path != "/dev/null").then_some(path)
}

fn parse(text: &str) -> Vec<(&str, Vec<Hunk<'_>>)> {
    let mut files: Vec<(&str, Vec<Hunk<'_>>)> = vec![];
    let mut lines = text
        .split_inclusive('\n')
        .scan(0, |at, line| {
            let start = *at;
            *at += line.len();
            Some((start, line))
        })
        .peekable();
    while let Some((start, line)) = lines.next() {
        if let Some(raw) = line.strip_prefix("diff --git ") {
            let split = raw.find(" b/").or_else(|| raw.find(' '));
            if let Some(at) = split
                && let Some(path) = target(&raw[at + 1..]).or_else(|| target(&raw[..at]))
            {
                files.push((path, vec![]));
            }
            continue;
        }
        if let Some(left) = line.strip_prefix("--- ")
            && let Some(right) = lines.peek().and_then(|(_, s)| s.strip_prefix("+++ "))
        {
            lines.next();
            if let Some(path) = target(right).or_else(|| target(left)) {
                files.push((path, vec![]));
            }
            continue;
        }
        let Some((_, hunks)) = files.last_mut() else {
            continue;
        };
        let Some(mut hunk) = header(line) else {
            continue;
        };
        let (mut old, mut new) = (0, 0);
        while let Some(&(_, raw)) = lines.peek() {
            if raw.starts_with("\\ No newline at end of file") {
                if let Some((_, last)) = hunk.lines.last_mut() {
                    *last = last.strip_suffix('\n').unwrap_or(last);
                }
                lines.next();
                continue;
            }
            if old >= hunk.old && new >= hunk.new {
                break;
            }
            let kind = match raw.as_bytes()[0] {
                b' ' => Context,
                b'-' => Removed,
                b'+' => Added,
                _ => break,
            };
            old += usize::from(kind != Added);
            new += usize::from(kind != Removed);
            hunk.lines.push((kind, &raw[1..]));
            lines.next();
        }
        hunk.bytes = start..lines.peek().map_or(text.len(), |(at, _)| *at);
        hunks.push(hunk);
    }
    files
}

pub fn patch_target_files(patch_text: &str) -> Vec<PatchTargetFile> {
    let mut files: Vec<PatchTargetFile> = vec![];
    for (path, hunks) in parse(patch_text) {
        if let Some(file) = files.iter_mut().find(|f| f.path == path) {
            file.hunks += hunks.len();
        } else {
            files.push(PatchTargetFile {
                path: path.into(),
                hunks: hunks.len(),
            });
        }
    }
    files
}

pub fn patch_target_paths(patch_text: &str) -> Vec<String> {
    patch_target_files(patch_text)
        .into_iter()
        .map(|f| f.path)
        .collect()
}

#[derive(Default)]
struct View {
    old: usize,
    new: usize,
    lines: Vec<DiffLine>,
    is_approximate: bool,
}
impl View {
    fn push(&mut self, kind: DiffLineKind, text: &str) {
        self.old += usize::from(kind != Added);
        self.new += usize::from(kind != Removed);
        self.lines.push(DiffLine {
            old_line: (kind != Added).then_some(self.old),
            new_line: (kind != Removed).then_some(self.new),
            kind,
            text: text.trim_end_matches(['\n', '\r']).into(),
        });
    }
}

impl Hunk<'_> {
    fn locate(&self, lines: &[&str], cursor: usize, offset: isize) -> Option<usize> {
        let old: Vec<_> = self
            .lines
            .iter()
            .filter(|(k, _)| *k != Added)
            .map(|(_, s)| *s)
            .collect();
        if old.len() != self.old
            || self.lines.iter().filter(|(k, _)| *k != Removed).count() != self.new
        {
            return None;
        }
        let expected = self.start.saturating_add_signed(offset);
        let radius = if old.is_empty() { 0 } else { 32 };
        (0..=radius)
            .flat_map(|i| [expected.checked_sub(i), expected.checked_add(i)])
            .flatten()
            .find(|&at| at >= cursor && lines.get(at..).is_some_and(|tail| tail.starts_with(&old)))
    }
}

pub fn apply_patch_series(
    path: &str,
    base_text: &str,
    patches: &[&str],
    selected_index: usize,
) -> AppliedFilePatch {
    let mut current = base_text.to_owned();
    let mut failed_hunks = 0;
    let mut selected_lines = vec![];
    let mut before_selected = String::new();
    let end = selected_index.min(patches.len());
    for index in 0..=end {
        let patch = patches.get(index).copied().unwrap_or_default();
        let selected = index == end;
        let input: Vec<_> = current.split_inclusive('\n').collect();
        let mut output = String::new();
        let mut view = View::default();
        let mut emit = |kind: DiffLineKind, line: &str| {
            if kind != Removed {
                output.push_str(line);
            }
            if selected {
                view.push(kind, line);
            }
        };
        let mut cursor = 0;
        let mut offset = 0;
        for hunk in parse(patch)
            .into_iter()
            .filter(|(file, _)| *file == path)
            .flat_map(|(_, h)| h)
        {
            let Some(at) = hunk.locate(&input, cursor, offset) else {
                failed_hunks += 1;
                continue;
            };
            offset = (at as isize).saturating_sub(hunk.start as isize);
            for line in &input[cursor..at] {
                emit(Context, line);
            }
            for (kind, line) in hunk.lines {
                emit(kind, line);
            }
            cursor = at + hunk.old;
        }
        for line in &input[cursor..] {
            emit(Context, line);
        }
        if selected {
            before_selected = current;
            selected_lines = view.lines;
        }
        current = output;
    }
    let cumulative = compared(base_text, &current);
    AppliedFilePatch {
        path: path.into(),
        base_text: base_text.into(),
        before_selected,
        selected_lines,
        cumulative_approximate: cumulative.is_approximate,
        cumulative_lines: cumulative.lines,
        after_selected: current,
        failed_hunks,
    }
}

pub fn compare_lines(old: &str, new: &str) -> Vec<DiffLine> {
    compared(old, new).lines
}

fn compared(old: &str, new: &str) -> View {
    let old: Vec<_> = old.split_inclusive('\n').collect();
    let new: Vec<_> = new.split_inclusive('\n').collect();
    let mut changes = View::default();
    compare(&old, &new, &mut changes);
    changes
}

fn append(out: &mut View, lines: &[&str], kind: DiffLineKind) {
    for line in lines {
        out.push(kind, line);
    }
}

fn compare(old: &[&str], new: &[&str], out: &mut View) {
    let same = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    append(out, &old[..same], DiffLineKind::Context);
    let (old, new) = (&old[same..], &new[same..]);
    let suffix = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (old, tail) = old.split_at(old.len() - suffix);
    let new = &new[..new.len() - suffix];
    let is_large = old.len().saturating_mul(new.len()) > LARGEST_COMPARISON;
    out.is_approximate |= is_large;
    if old.is_empty() || new.is_empty() || is_large {
        append(out, old, DiffLineKind::Removed);
        append(out, new, DiffLineKind::Added);
    } else if old.len() == 1 {
        if let Some(index) = new.iter().position(|line| line == &old[0]) {
            append(out, &new[..index], DiffLineKind::Added);
            append(out, old, DiffLineKind::Context);
            append(out, &new[index + 1..], DiffLineKind::Added);
        } else {
            append(out, old, DiffLineKind::Removed);
            append(out, new, DiffLineKind::Added);
        }
    } else {
        let mid = old.len() / 2;
        let split = midpoint(old, new, mid);
        compare(&old[..mid], &new[..split], out);
        compare(&old[mid..], &new[split..], out);
    }
    append(out, tail, DiffLineKind::Context);
}

fn midpoint(old: &[&str], new: &[&str], mid: usize) -> usize {
    let left = lengths(old[..mid].iter(), new.iter());
    let right = lengths(old[mid..].iter().rev(), new.iter().rev());
    (0..=new.len())
        .rev()
        .max_by_key(|&i| left[i] + right[new.len() - i])
        .unwrap_or_default()
}

fn lengths<'a, 'b>(
    old: impl Iterator<Item = &'a &'a str>,
    new: impl ExactSizeIterator<Item = &'b &'b str> + Clone,
) -> Vec<usize> {
    let mut row = vec![0; new.len() + 1];
    for line in old {
        let mut diagonal = 0;
        for (i, candidate) in new.clone().enumerate() {
            let length = if line == candidate {
                diagonal + 1
            } else {
                row[i].max(row[i + 1])
            };
            diagonal = std::mem::replace(&mut row[i + 1], length);
        }
    }
    row
}
