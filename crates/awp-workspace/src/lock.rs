use crate::{load::is_imported, safe_path::SafeRelPath};
use awp_core::*;

pub fn is_editable(source: &SourceFile) -> bool {
    let is_reference_copy = is_imported(&source.id)
        && source.origin == SourceOrigin::Local
        && source.scope == Scope::Workspace;
    !is_reference_copy && !source.origin.is_read_only()
}

pub(crate) fn is_locked_place(
    snapshot: &WorkspaceSnapshot,
    owner: &SourceId,
    relative: &SafeRelPath,
) -> bool {
    let known: Vec<_> = snapshot
        .files
        .iter()
        .filter_map(|file| match &file.origin {
            SourceOrigin::LocalManaged {
                source_id,
                relative_path,
                read_only,
            } if source_id == owner => Some((relative_path.as_str(), *read_only)),
            _ => None,
        })
        .collect();
    let mut folders: Vec<_> = relative
        .folders()
        .map(|folder| format!("{}/", folder.as_str()))
        .collect();
    folders.insert(0, String::new());
    let nearest = folders.iter().rev().find_map(|folder| {
        let inside: Vec<_> = known
            .iter()
            .filter(|(path, _)| path.starts_with(folder.as_str()))
            .collect();
        (!inside.is_empty()).then_some(inside)
    });
    nearest.is_some_and(|files| files.iter().all(|(_, read_only)| *read_only))
}
