use anyhow::{Context, Result};
use awp_core::{FileId, SourceFile, WorkspaceSnapshot};
use awp_workspace::{
    LoadOptions, apply_in_memory_edit, load_workspace, load_workspace_with_overlays,
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

pub(super) struct Documents {
    options: LoadOptions,
    open: BTreeMap<FileId, String>,
    pub snapshot: WorkspaceSnapshot,
}

impl Documents {
    pub fn load(options: LoadOptions) -> Result<Self> {
        let snapshot = load_workspace(&options)?;
        Ok(Self {
            options,
            open: BTreeMap::new(),
            snapshot,
        })
    }

    pub fn reload(&mut self) -> Result<()> {
        let open = self.open.keys().filter_map(|id| self.snapshot.file(id));
        self.snapshot = load_workspace_with_overlays(&self.options, open)?;
        Ok(())
    }

    pub fn edit(&mut self, uri: &str, text: String) -> Option<FileId> {
        let file = self.file(uri)?;
        if self
            .snapshot
            .file(&file)
            .is_none_or(|source| source.content != text)
        {
            self.snapshot = apply_in_memory_edit(&self.snapshot, &file, text);
        }
        self.open.insert(file.clone(), uri.to_owned());
        Some(file)
    }

    pub fn close(&mut self, uri: &str) -> Result<()> {
        if let Some(file) = self.file(uri) {
            self.open.remove(&file);
        }
        self.reload()
    }

    pub fn is_open(&self, file: &FileId) -> bool {
        self.open.contains_key(file)
    }

    pub fn source(&self, uri: &str) -> Option<&SourceFile> {
        self.snapshot.file(&self.file(uri)?)
    }

    pub fn uri(&self, source: &SourceFile) -> String {
        self.open
            .get(&source.id)
            .cloned()
            .unwrap_or_else(|| encode(&source.path))
    }

    fn file(&self, uri: &str) -> Option<FileId> {
        if let Some((file, _)) = self.open.iter().find(|(_, open)| *open == uri) {
            return Some(file.clone());
        }
        let path = canonical(&path(uri)?);
        if let Some(source) = self
            .snapshot
            .files
            .iter()
            .find(|source| Path::new(&source.path) == path)
        {
            return Some(source.id.clone());
        }
        let relative = path
            .strip_prefix(self.snapshot.root_path.as_deref()?)
            .ok()?;
        relative
            .extension()
            .is_some_and(|extension| extension == "awp")
            .then(|| FileId::try_from(relative.to_str()?.replace('\\', "/")).ok())
            .flatten()
    }
}

fn canonical(path: &Path) -> PathBuf {
    fs::canonicalize(path)
        .ok()
        .or_else(|| {
            Some(
                fs::canonicalize(path.parent()?)
                    .ok()?
                    .join(path.file_name()?),
            )
        })
        .unwrap_or_else(|| path.to_owned())
}

pub(super) fn path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let encoded = &rest[rest.find('/')?..];
    let mut bytes = Vec::with_capacity(encoded.len());
    let mut input = encoded.bytes();
    while let Some(byte) = input.next() {
        if byte == b'%' {
            let digits = [input.next()?, input.next()?];
            let digits = std::str::from_utf8(&digits).ok()?;
            bytes.push(u8::from_str_radix(digits, 16).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok().map(PathBuf::from)
}

fn encode(path: &str) -> String {
    let mut uri = String::from("file://");
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

pub(super) fn root(params: &serde_json::Value) -> Result<PathBuf> {
    let uri = params["workspaceFolders"][0]["uri"]
        .as_str()
        .or_else(|| params["rootUri"].as_str());
    match (uri, params["rootPath"].as_str()) {
        (Some(uri), _) => path(uri).with_context(|| format!("Cannot open {uri}")),
        (None, Some(path)) => Ok(path.into()),
        (None, None) => Ok(std::env::current_dir()?),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reload_keeps_open_versions_and_resolves_edits_together() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().canonicalize().unwrap();
        fs::write(root.join("base.awp"), "module old").unwrap();
        let uri = |file: &str| encode(root.join(file).to_str().unwrap());
        let (base, child) = (uri("base.awp"), uri("child.awp"));
        let mut docs = Documents::load(LoadOptions { root, vault: None }).unwrap();
        docs.edit(&base, "module base".into()).unwrap();
        let text = r#"module base
skill Read : prompt { trigger "Read" body "Read." }
loadout Common { include Read }"#;
        docs.edit(&base, text.into()).unwrap();
        docs.edit(
            &child,
            "module child\nloadout Next { extends base.Common }".into(),
        )
        .unwrap();
        let before = docs.snapshot.files.clone();
        docs.reload().unwrap();
        assert_eq!(
            docs.snapshot.stats.error_count, 0,
            "{:?}",
            docs.snapshot.diagnostics
        );
        assert_eq!(docs.source(&base).unwrap().version, 3);
        assert_eq!(docs.snapshot.files, before);
        assert_eq!(
            docs.snapshot.loadouts[1].skills,
            docs.snapshot.loadouts[0].skills
        );
    }
}
