use awp_core::{FileId, SourceFile, SyncedSource, WorkspaceSnapshot};
use std::{fs, os::unix::fs::PermissionsExt, path::Path};

pub fn script(path: &Path, body: &str) {
    fs::write(path, format!("#!/usr/bin/env python3\n{body}")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

pub fn edit(source: &SyncedSource, paths: &[&str]) -> WorkspaceSnapshot {
    let files = paths
        .iter()
        .map(|path| {
            let mut file = SourceFile::local(
                FileId::new(format!("{}/{}", source.id, path)),
                source.root.join(path).to_string_lossy(),
                format!("edited {path}\n★\n"),
                2,
            );
            file.origin = source.file_origins[*path].clone();
            file
        })
        .collect();
    WorkspaceSnapshot {
        files,
        remote_sources: vec![source.status.clone()],
        ..WorkspaceSnapshot::default()
    }
}
