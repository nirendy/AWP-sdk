use crate::{ingest, safe_path::SafeRelPath, vault};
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
    let mut files = read_files(&root, "", |path| {
        is_awp(path) || vault::is_patch_file(path) || path.to_str().is_some_and(ingest::is_policy)
    })?;
    if let Some(vault) = &options.vault {
        files.extend(read_files(&directory(vault)?, "vault/", vault::is_record)?);
    }
    Ok(build(WorkspaceSnapshot {
        root_path: Some(utf8(&root)?.to_owned()),
        files,
        ..WorkspaceSnapshot::default()
    }))
}

pub fn reanalyze(snapshot: &WorkspaceSnapshot) -> WorkspaceSnapshot {
    rebuild(snapshot, snapshot.files.clone())
}

pub(crate) fn rebuild(snapshot: &WorkspaceSnapshot, files: Vec<SourceFile>) -> WorkspaceSnapshot {
    build(WorkspaceSnapshot {
        root_path: snapshot.root_path.clone(),
        files,
        documents: snapshot.documents.clone(),
        projects: snapshot
            .projects
            .iter()
            .filter(|p| is_imported(&p.span.file))
            .cloned()
            .collect(),
        output_targets: snapshot.output_targets.clone(),
        loadouts: snapshot
            .loadouts
            .iter()
            .filter(|loadout| is_imported(&loadout.span.file))
            .cloned()
            .collect(),
        remote_sources: snapshot.remote_sources.clone(),
        harnesses: snapshot.harnesses.clone(),
        surfaces: snapshot.surfaces.clone(),
        overlap_rulings: snapshot.overlap_rulings.clone(),
        software_patches: snapshot
            .software_patches
            .iter()
            .filter(|p| p.span.is_none())
            .cloned()
            .collect(),
        delivery_observations: snapshot.delivery_observations.clone(),
        ..WorkspaceSnapshot::default()
    })
}

pub(crate) fn build(mut seed: WorkspaceSnapshot) -> WorkspaceSnapshot {
    let attachments = DiskAttachments {
        root: seed.root_path.clone(),
    };
    let citations = vault::import(&mut seed);
    ingest::import(&mut seed, &citations);
    let mut snapshot = awp_lang::analyze(seed, &attachments);
    ingest::settle(&mut snapshot);
    snapshot
}

pub(crate) fn is_awp(path: &Path) -> bool {
    path.extension() == Some(OsStr::new("awp"))
}

pub(crate) fn is_imported(file: &FileId) -> bool {
    !is_awp(Path::new(file.as_str()))
}

pub fn is_compiled(snapshot: &WorkspaceSnapshot, compiled: &CompiledSkill) -> bool {
    let is_declared = |span: &Span| !is_imported(&span.file);
    snapshot
        .skill(&compiled.skill_id)
        .is_some_and(|skill| is_declared(&skill.span))
        || compiled
            .loadout_id
            .as_ref()
            .and_then(|id| snapshot.loadout(id))
            .is_some_and(|loadout| is_declared(&loadout.span))
}

pub(crate) fn directory(path: &Path) -> Result<PathBuf> {
    let canonical =
        fs::canonicalize(path).with_context(|| format!("Cannot open {}", path.display()))?;
    if !canonical.is_dir() {
        bail!("{} is not a directory", path.display());
    }
    Ok(canonical)
}

pub(crate) fn utf8(path: &Path) -> Result<&str> {
    path.to_str()
        .with_context(|| format!("{} is not a UTF-8 path", path.display()))
}

fn read_files(root: &Path, prefix: &str, include: fn(&Path) -> bool) -> Result<Vec<SourceFile>> {
    let mut files = Vec::new();
    for entry in walk(root) {
        let entry = entry?;
        let relative = entry.path().strip_prefix(root)?;
        if !entry.file_type().is_file() || !include(relative) {
            continue;
        }
        let path = utf8(entry.path())?;
        files.push(SourceFile::local(
            FileId::try_from(format!("{prefix}{}", posix(relative)?))?,
            path,
            fs::read_to_string(path).with_context(|| format!("Cannot read {path}"))?,
            1,
        ));
    }
    Ok(files)
}

pub(crate) fn walk(root: &Path) -> impl Iterator<Item = walkdir::Result<DirEntry>> {
    WalkDir::new(root)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(visited)
}

pub(crate) fn visited(entry: &DirEntry) -> bool {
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
    root: Option<String>,
}

impl AttachmentResolver for DiskAttachments {
    fn resolve(&self, owner: &SourceFile, path: &str) -> Option<String> {
        let path = SafeRelPath::companion(path).ok()?;
        read_companion(self.root.as_deref(), owner, &path).map(|bytes| digest(&bytes))
    }
}

pub(crate) fn read_companion(
    workspace: Option<&str>,
    owner: &SourceFile,
    path: &SafeRelPath,
) -> Option<Vec<u8>> {
    let root = &fs::canonicalize(owner_root(workspace, owner)?).ok()?;
    Path::new(&owner.path)
        .parent()
        .into_iter()
        .chain([root.as_path()])
        .find_map(|base| locate(root, base, path))
        .and_then(|file| fs::read(file).ok())
}

fn owner_root<'a>(workspace: Option<&'a str>, owner: &'a SourceFile) -> Option<&'a str> {
    workspace
        .filter(|root| Path::new(&owner.path).starts_with(root))
        .or_else(|| {
            let (_, relative) = owner.id.as_str().split_once('/')?;
            owner.path.strip_suffix(relative)
        })
}

pub fn digest(bytes: &[u8]) -> String {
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
