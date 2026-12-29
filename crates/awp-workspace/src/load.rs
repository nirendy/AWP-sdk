use crate::{safe_path::SafeRelPath, vault};
use anyhow::{Context, Result, bail};
use awp_core::*;
use awp_lang::AttachmentResolver;
use sha2::{Digest, Sha256};
use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};
use walkdir::{DirEntry, WalkDir};

const IGNORED_DIRECTORIES: [&str; 3] = [".git", "node_modules", "target"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadOptions {
    pub root: PathBuf,
    pub vault: Option<PathBuf>,
}

pub fn load_workspace(options: &LoadOptions) -> Result<WorkspaceSnapshot> {
    let root = directory(&options.root)?;
    let mut files = read_files(&root, "", is_awp)?;
    if let Some(vault) = &options.vault {
        files.extend(read_files(&directory(vault)?, "vault/", vault::is_record)?);
    }
    Ok(build(Some(utf8(&root)?.to_owned()), files))
}

pub fn reanalyze(snapshot: &WorkspaceSnapshot) -> WorkspaceSnapshot {
    build(snapshot.root_path.clone(), snapshot.files.clone())
}

pub(crate) fn build(root_path: Option<String>, files: Vec<SourceFile>) -> WorkspaceSnapshot {
    let attachments = DiskAttachments {
        root: root_path
            .as_deref()
            .and_then(|root| fs::canonicalize(root).ok()),
    };
    let mut seed = WorkspaceSnapshot {
        root_path,
        files,
        ..WorkspaceSnapshot::default()
    };
    vault::import(&mut seed);
    let mut snapshot = awp_lang::analyze(seed, &attachments);
    vault::soften_ungrounded(&mut snapshot);
    snapshot
}

pub(crate) fn is_awp(path: &Path) -> bool {
    path.extension() == Some(OsStr::new("awp"))
}

pub(crate) fn is_imported(file: &FileId) -> bool {
    !is_awp(Path::new(file.as_str()))
}

fn directory(path: &Path) -> Result<PathBuf> {
    let canonical =
        fs::canonicalize(path).with_context(|| format!("Cannot open {}", path.display()))?;
    if !canonical.is_dir() {
        bail!("{} is not a directory", path.display());
    }
    Ok(canonical)
}

fn utf8(path: &Path) -> Result<&str> {
    path.to_str()
        .with_context(|| format!("{} is not a UTF-8 path", path.display()))
}

fn read_files(root: &Path, prefix: &str, include: fn(&Path) -> bool) -> Result<Vec<SourceFile>> {
    let mut files = Vec::new();
    for entry in WalkDir::new(root)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(visited)
    {
        let entry = entry?;
        let relative = entry.path().strip_prefix(root)?;
        if !entry.file_type().is_file() || !include(relative) {
            continue;
        }
        let path = utf8(entry.path())?;
        files.push(SourceFile {
            id: FileId::try_from(format!("{prefix}{}", posix(relative)?))?,
            path: path.to_owned(),
            content: fs::read_to_string(path).with_context(|| format!("Cannot read {path}"))?,
            version: 1,
        });
    }
    Ok(files)
}

fn visited(entry: &DirEntry) -> bool {
    entry.depth() == 0
        || !entry.file_type().is_dir()
        || !IGNORED_DIRECTORIES
            .iter()
            .any(|name| entry.file_name() == *name)
}

pub(crate) fn posix(relative: &Path) -> Result<String> {
    let parts: Vec<_> = relative
        .components()
        .map(|part| utf8(Path::new(part.as_os_str())))
        .collect::<Result<_>>()?;
    Ok(parts.join("/"))
}

struct DiskAttachments {
    root: Option<PathBuf>,
}

impl AttachmentResolver for DiskAttachments {
    fn resolve(&self, owner: &SourceFile, path: &str) -> Option<String> {
        let path = SafeRelPath::companion(path).ok()?;
        read_companion(self.root.as_deref()?, owner, &path).map(|bytes| digest(&bytes))
    }
}

pub(crate) fn read_companion(
    root: &Path,
    owner: &SourceFile,
    path: &SafeRelPath,
) -> Option<Vec<u8>> {
    Path::new(&owner.path)
        .parent()
        .into_iter()
        .chain([root])
        .find_map(|base| locate(root, base, path))
        .and_then(|file| fs::read(file).ok())
}

pub(crate) fn digest(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn locate(root: &Path, base: &Path, path: &SafeRelPath) -> Option<PathBuf> {
    let mut current = fs::canonicalize(base).ok()?;
    for part in path.parts() {
        if !current.starts_with(root) {
            return None;
        }
        current = fs::canonicalize(current.join(part)).ok()?;
    }
    (current.starts_with(root) && current.is_file()).then_some(current)
}
