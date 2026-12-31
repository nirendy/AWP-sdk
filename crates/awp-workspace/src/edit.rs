use crate::{
    confined::{ensure_writable, write_atomic},
    load::{WorkspaceInputs, build, is_awp, posix},
    lock::{is_editable, is_locked_place},
    safe_path::SafeRelPath,
};
use anyhow::{Context, Result, bail};
use awp_core::*;
use std::{
    collections::BTreeMap,
    path::{Component, Path},
};

pub fn apply_in_memory_edit(
    snapshot: &WorkspaceSnapshot,
    file: &FileId,
    content: String,
) -> WorkspaceSnapshot {
    let mut inputs = WorkspaceInputs::from(snapshot);
    if inputs.replace(file, content, Change::Edit) {
        build(inputs)
    } else {
        snapshot.clone()
    }
}

pub(crate) enum Change {
    Edit,
    Overlay(u64),
    Preview,
}

impl WorkspaceInputs {
    pub(crate) fn replace(&mut self, file: &FileId, content: String, change: Change) -> bool {
        if let Some(source) = self.files.iter_mut().find(|source| &source.id == file) {
            if !matches!(change, Change::Preview) && !is_editable(source) {
                return false;
            }
            source.content = content;
            match change {
                Change::Edit => source.version += 1,
                Change::Overlay(version) => source.version = version,
                Change::Preview => {}
            }
        } else if let Some(mut source) = self.new_file(file, content) {
            if let Change::Overlay(version) = change {
                source.version = version;
            }
            self.files.push(source);
        } else {
            return false;
        }
        true
    }

    fn new_file(&self, file: &FileId, content: String) -> Option<SourceFile> {
        let sources = &self.remote_sources;
        let owner = sources
            .iter()
            .find(|source| source.kind == RemoteKind::Local);
        if owner.is_none() && !sources.is_empty() {
            return None;
        }
        let prefix = owner
            .filter(|_| sources.len() > 1)
            .map_or_else(String::new, |owner| format!("{}/", owner.id));
        let relative = file
            .as_str()
            .strip_prefix(&prefix)
            .and_then(|path| SafeRelPath::parse(path).ok())?;
        if !is_awp(Path::new(relative.as_str())) {
            return None;
        }
        let path = relative.under(Path::new(self.root_path.as_deref()?));
        let mut source = SourceFile::local(file.clone(), path.to_str()?, content, 1);
        if let Some(owner) = owner {
            let is_taken = path.symlink_metadata().is_ok();
            if is_taken || is_locked_place(&self.files, &owner.id, &relative) {
                return None;
            }
            source.origin = SourceOrigin::LocalManaged {
                source_id: owner.id.clone(),
                relative_path: relative.as_str().to_owned(),
                read_only: false,
            };
        }
        Some(source)
    }
}

pub fn apply_edits(
    snapshot: &WorkspaceSnapshot,
    edits: &[RenameEdit],
) -> Result<WorkspaceSnapshot> {
    let mut by_file: BTreeMap<&FileId, Vec<&RenameEdit>> = BTreeMap::new();
    for edit in edits {
        if edit.span.file != edit.file {
            bail!("The edit of {} has a span in {}", edit.file, edit.span.file);
        }
        by_file.entry(&edit.file).or_default().push(edit);
    }
    let mut next = WorkspaceInputs::from(snapshot);
    for (file, mut edits) in by_file {
        let source = next
            .files
            .iter_mut()
            .find(|source| &source.id == file)
            .with_context(|| format!("{file} is not in this workspace"))?;
        if !is_editable(source) {
            bail!("{file} is read-only here. Edit it at its source.");
        }
        edits.sort_by_key(|edit| std::cmp::Reverse((edit.span.start_byte, edit.span.end_byte)));
        let mut limit = source.content.len();
        for edit in edits {
            let range = edit.span.start_byte..edit.span.end_byte;
            if range.end > limit || source.content.get(range.clone()).is_none() {
                bail!(
                    "Overlapping or outdated edit at {file}:{}",
                    edit.span.start_line
                );
            }
            limit = range.start;
            source.content.replace_range(range, &edit.new_text);
        }
        source.version += 1;
    }
    Ok(build(next))
}

pub fn apply_quick_fix(
    snapshot: &WorkspaceSnapshot,
    diagnostic: &Diagnostic,
) -> Option<WorkspaceSnapshot> {
    let fix = diagnostic.quick_fix.as_ref()?;
    let source = snapshot
        .file(&fix.span.file)
        .filter(|source| is_editable(source))?;
    let range = fix.span.start_byte..fix.span.end_byte;
    source.content.get(range.clone())?;
    let mut content = source.content.clone();
    content.replace_range(range, &fix.replacement);
    Some(apply_in_memory_edit(snapshot, &source.id, content))
}

pub fn save_files(snapshot: &WorkspaceSnapshot, files: &[FileId]) -> Result<()> {
    let sources = files
        .iter()
        .map(|id| {
            let source = snapshot
                .file(id)
                .with_context(|| format!("{id} is not in this workspace"))?;
            let path = Path::new(&source.path);
            if !source.origin.is_local() {
                bail!("{id} belongs to a remote source. Publish the change instead.");
            }
            if !is_editable(source) {
                bail!("{id} is read-only here. Edit it at its source.");
            }
            let root = save_root(snapshot, source)?;
            let relative = path
                .strip_prefix(root)
                .with_context(|| format!("{id} is outside {}", root.display()))?;
            let relative = SafeRelPath::parse(&posix(relative)?)?;
            ensure_writable(root, &relative)?;
            Ok((root, relative, source))
        })
        .collect::<Result<Vec<_>>>()?;
    for (root, relative, source) in sources {
        write_atomic(root, &relative, source.content.as_bytes())?;
    }
    Ok(())
}

fn save_root<'a>(snapshot: &'a WorkspaceSnapshot, source: &'a SourceFile) -> Result<&'a Path> {
    if let SourceOrigin::LocalManaged { relative_path, .. } = &source.origin {
        let (path, relative) = (Path::new(&source.path), Path::new(relative_path));
        let depth = relative.components().count();
        let is_plain = relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        return path
            .ancestors()
            .nth(depth)
            .filter(|_| is_plain && path.ends_with(relative))
            .with_context(|| format!("{} does not match its source", source.id));
    }
    snapshot
        .root_path
        .as_deref()
        .map(Path::new)
        .context("This workspace has no folder")
}
