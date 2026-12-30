use awp_core::{OverlapDecision, OverlapRuling};
use awp_remote::{WorkspaceManifest, load_manifest};
use awp_ui::tr_relations;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

const KEY: &str = "overlap_rulings:";

pub(super) fn problem(manifest: &Path) -> Option<&'static str> {
    let is_locked = fs::metadata(manifest).is_ok_and(|data| data.permissions().readonly());
    is_locked.then_some(tr_relations!(rule_read_only))
}

fn unsupported() -> String {
    tr_relations!(rule_unsupported).to_owned()
}

fn is_same_question(a: &OverlapRuling, b: &OverlapRuling) -> bool {
    let is_straight = a.left == b.left && a.right == b.right;
    let is_crossed = a.left == b.right && a.right == b.left;
    a.topic == b.topic && (is_straight || is_crossed)
}

fn merged(mut rulings: Vec<OverlapRuling>, ruling: &OverlapRuling) -> Vec<OverlapRuling> {
    let mut known = rulings.iter_mut();
    match known.find(|known| is_same_question(known, ruling)) {
        Some(known) => known.decision = ruling.decision.clone(),
        None => rulings.push(ruling.clone()),
    }
    rulings
}

fn quoted(text: &str) -> String {
    let mut quoted = String::from('"');
    for letter in text.chars() {
        match letter {
            '"' | '\\' => quoted.extend(['\\', letter]),
            letter if letter.is_control() => {
                quoted.push_str(&format!("\\U{:08x}", u32::from(letter)));
            }
            letter => quoted.push(letter),
        }
    }
    quoted.push('"');
    quoted
}

fn written(ruling: &OverlapRuling) -> Vec<String> {
    let (decision, owner) = match &ruling.decision {
        OverlapDecision::KeepOneOwner { owner } => ("keep_one_owner", Some(owner)),
        OverlapDecision::IntendedCopy => ("intended_copy", None),
        OverlapDecision::NotTheSame => ("not_the_same", None),
        OverlapDecision::Later => ("later", None),
    };
    let fields = [
        ("left", Some(quoted(&ruling.left))),
        ("right", Some(quoted(&ruling.right))),
        ("ruling", Some(decision.to_owned())),
        ("owner", owner.map(|owner| quoted(owner))),
        ("topic", ruling.topic.as_deref().map(quoted)),
        ("reason", ruling.reason.as_deref().map(quoted)),
    ];
    let fields = fields.into_iter().enumerate();
    let lines = fields.filter_map(|(place, (name, value))| {
        let start = if place == 0 { "  - " } else { "    " };
        Some([start, name, ": ", &value?].concat())
    });
    lines.collect()
}

fn has_note(line: &str) -> bool {
    let (mut quote, mut before) = (None, ' ');
    for letter in line.chars() {
        match quote {
            Some(open) if open == letter => quote = None,
            Some(_) => {}
            None if before.is_whitespace() && matches!(letter, '"' | '\'') => quote = Some(letter),
            None if before.is_whitespace() && letter == '#' => return true,
            None => {}
        }
        before = letter;
    }
    false
}

fn edited(text: &str, rulings: &[OverlapRuling]) -> Result<String, String> {
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<_> = text.lines().collect();
    let start = lines.iter().position(|line| line.starts_with(KEY));
    let start = start.unwrap_or(lines.len());
    let is_inside = |line: &&&str| {
        let first = line.chars().next();
        first.is_none_or(|first| first.is_whitespace() || matches!(first, '-' | '#'))
    };
    let held = lines.iter().skip(start + 1).take_while(is_inside);
    let mut end = (start + 1 + held.count()).min(lines.len());
    let is_trailing = |line: &str| line.trim().is_empty() || line.starts_with('#');
    while end > start + 1 && is_trailing(lines[end - 1]) {
        end -= 1;
    }
    let block = &lines[start.min(end)..end];
    if block.iter().any(|line| has_note(line)) {
        return Err(unsupported());
    }
    let mut kept: Vec<_> = lines[..start].iter().map(ToString::to_string).collect();
    kept.push(KEY.to_owned());
    kept.extend(rulings.iter().flat_map(written));
    kept.extend(lines[end..].iter().map(ToString::to_string));
    kept.push(String::new());
    Ok(kept.join(ending))
}

struct Draft {
    path: PathBuf,
    file: File,
}

fn private_file() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}

impl Draft {
    fn beside(target: &Path, text: &str) -> io::Result<Self> {
        let name = target.file_name().unwrap_or_default().to_string_lossy();
        let name = [".", &name, ".", &std::process::id().to_string(), ".yaml"].concat();
        let path = target.with_file_name(name);
        let file = private_file().open(&path)?;
        let mut draft = Self { path, file };
        draft.file.write_all(text.as_bytes())?;
        Ok(draft)
    }

    fn replace(&self, target: &Path) -> io::Result<()> {
        let permissions = fs::metadata(target)?.permissions();
        self.file.set_permissions(permissions)?;
        self.file.sync_all()?;
        fs::rename(&self.path, target)?;
        let directory = target.parent().unwrap_or(target);
        File::open(directory).and_then(|directory| directory.sync_all())
    }
}

impl Drop for Draft {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub(super) struct Saved {
    pub rulings: Vec<OverlapRuling>,
    pub text: String,
}

pub(super) fn save(manifest: &Path, opened: &str, ruling: &OverlapRuling) -> Result<Saved, String> {
    let unreadable = |error: io::Error| error.to_string();
    let conflict = || tr_relations!(rule_conflict).to_owned();
    let target = fs::canonicalize(manifest).map_err(unreadable)?;
    if fs::read_to_string(&target).map_err(unreadable)? != opened {
        return Err(conflict());
    }
    let before = load_manifest(&target).map_err(|error| format!("{error:#}"))?;
    let rulings = merged(before.overlap_rulings.clone(), ruling);
    let text = edited(opened, &rulings)?;
    let draft = Draft::beside(&target, &text).map_err(unreadable)?;
    let after = load_manifest(&draft.path).map_err(|_| unsupported())?;
    let expected = WorkspaceManifest {
        overlap_rulings: rulings,
        ..before
    };
    if after != expected {
        return Err(unsupported());
    }
    if fs::read_to_string(&target).map_err(unreadable)? != opened {
        return Err(conflict());
    }
    draft.replace(&target).map_err(unreadable)?;
    let rulings = expected.overlap_rulings;
    Ok(Saved { rulings, text })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_draft_is_private_until_it_takes_the_permissions_of_the_file_it_replaces() {
        let name = ["awp-draft-", &std::process::id().to_string()].concat();
        let root = std::env::temp_dir().join(name);
        fs::create_dir_all(&root).unwrap();
        let target = root.join("workspace.yaml");
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        fs::write(&target, "old").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();
        let draft = Draft::beside(&target, "new").unwrap();
        assert_eq!(mode(&draft.path), 0o600);
        draft.replace(&target).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "new");
        assert_eq!(mode(&target), 0o640);
        fs::remove_dir_all(&root).unwrap();
    }
}
