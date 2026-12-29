use crate::{
    confined::{ensure_writable, write_atomic},
    load::{build, is_awp, is_imported, posix, reanalyze},
    safe_path::SafeRelPath,
};
use anyhow::{Context, Result, bail};
use awp_core::*;
use std::{collections::BTreeMap, path::Path};

pub fn apply_in_memory_edit(
    snapshot: &WorkspaceSnapshot,
    file: &FileId,
    content: String,
) -> WorkspaceSnapshot {
    let mut files = snapshot.files.clone();
    if let Some(source) = files.iter_mut().find(|source| &source.id == file) {
        if is_imported(file) {
            return snapshot.clone();
        }
        source.content = content;
        source.version += 1;
    } else if let Some(source) = new_file(snapshot, file, content) {
        files.push(source);
    } else {
        return snapshot.clone();
    }
    build(snapshot.root_path.clone(), files)
}

fn new_file(snapshot: &WorkspaceSnapshot, file: &FileId, content: String) -> Option<SourceFile> {
    let relative = SafeRelPath::parse(file.as_str()).ok()?;
    if !is_awp(Path::new(relative.as_str())) {
        return None;
    }
    let path = relative.under(Path::new(snapshot.root_path.as_deref()?));
    Some(SourceFile {
        id: file.clone(),
        path: path.to_str()?.to_owned(),
        content,
        version: 1,
    })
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
    let mut next = snapshot.clone();
    for (file, mut edits) in by_file {
        let source = next
            .files
            .iter_mut()
            .find(|source| &source.id == file)
            .with_context(|| format!("{file} is not in this workspace"))?;
        if is_imported(file) {
            bail!("{file} is an imported record. Edit it at its source.");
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
    Ok(reanalyze(&next))
}

pub fn apply_quick_fix(
    snapshot: &WorkspaceSnapshot,
    diagnostic: &Diagnostic,
) -> Option<WorkspaceSnapshot> {
    let fix = diagnostic.quick_fix.as_ref()?;
    let source = snapshot
        .file(&fix.span.file)
        .filter(|source| !is_imported(&source.id))?;
    let range = fix.span.start_byte..fix.span.end_byte;
    source.content.get(range.clone())?;
    let mut content = source.content.clone();
    content.replace_range(range, &fix.replacement);
    Some(apply_in_memory_edit(snapshot, &source.id, content))
}

pub fn save_files(snapshot: &WorkspaceSnapshot, files: &[FileId]) -> Result<()> {
    let root = snapshot
        .root_path
        .as_deref()
        .map(Path::new)
        .context("This workspace has no folder")?;
    let sources = files
        .iter()
        .map(|id| {
            let source = snapshot
                .file(id)
                .with_context(|| format!("{id} is not in this workspace"))?;
            let path = Path::new(&source.path);
            if is_imported(id) || !is_awp(path) {
                bail!("{id} is an imported record. Edit it at its source.");
            }
            let relative = path
                .strip_prefix(root)
                .with_context(|| format!("{id} is outside {}", root.display()))?;
            let relative = SafeRelPath::parse(&posix(relative)?)?;
            ensure_writable(root, &relative)?;
            Ok((relative, source))
        })
        .collect::<Result<Vec<_>>>()?;
    for (relative, source) in sources {
        write_atomic(root, &relative, source.content.as_bytes())?;
    }
    Ok(())
}
