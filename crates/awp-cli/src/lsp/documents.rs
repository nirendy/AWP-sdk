use anyhow::{Context, Result};
use awp_core::{FileId, SourceFile, WorkspaceSnapshot};
use awp_workspace::{LoadOptions, apply_in_memory_edit, load_workspace};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

struct Open {
    uri: String,
    text: String,
}

pub(super) struct Documents {
    options: LoadOptions,
    open: BTreeMap<FileId, Open>,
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
        let mut snapshot = load_workspace(&self.options)?;
        for (file, document) in &self.open {
            snapshot = overlay(&snapshot, file, &document.text);
        }
        self.snapshot = snapshot;
        Ok(())
    }

    pub fn edit(&mut self, uri: &str, text: String) -> Option<FileId> {
        let file = self.file(uri)?;
        self.snapshot = overlay(&self.snapshot, &file, &text);
        let uri = uri.to_owned();
        self.open.insert(file.clone(), Open { uri, text });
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
            .map_or_else(|| encode(&source.path), |document| document.uri.clone())
    }

    fn file(&self, uri: &str) -> Option<FileId> {
        if let Some((file, _)) = self.open.iter().find(|(_, document)| document.uri == uri) {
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

fn overlay(snapshot: &WorkspaceSnapshot, file: &FileId, text: &str) -> WorkspaceSnapshot {
    if snapshot
        .file(file)
        .is_some_and(|source| source.content == text)
    {
        return snapshot.clone();
    }
    apply_in_memory_edit(snapshot, file, text.to_owned())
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
