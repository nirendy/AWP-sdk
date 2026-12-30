use crate::{
    RemoteSourceSpec, ToolOverrides, WorkspaceManifest, diff_lines, disk, git, silverbullet,
    validation,
};
use anyhow::{Context, Result, bail, ensure};
use awp_core::{
    FileDiff, FileId, PublishBlockReason, PublishMode, PublishPreview, PublishResult,
    PublishWarning, SourceFile, SourceId, SourceOrigin, SyncState, WorkspaceSnapshot,
};
use globset::GlobSet;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub(crate) struct Change<'a> {
    pub(crate) file: &'a SourceFile,
    pub(crate) relative: &'a str,
}

fn source<'a>(manifest: &'a WorkspaceManifest, file: &SourceFile) -> Result<&'a RemoteSourceSpec> {
    if let Some(id) = file.origin.source_id() {
        return manifest
            .sources
            .iter()
            .find(|spec| spec.id() == id)
            .with_context(|| format!("Unknown source {id}"));
    }
    let locals: Vec<_> = manifest
        .sources
        .iter()
        .filter_map(|spec| match spec {
            RemoteSourceSpec::Local { path, .. } => Some((path, spec)),
            _ => None,
        })
        .collect();
    if let [(_, only)] = locals.as_slice() {
        return Ok(only);
    }
    locals
        .into_iter()
        .filter(|(root, _)| Path::new(&file.path).starts_with(root))
        .max_by_key(|(root, _)| root.components().count())
        .map(|(_, spec)| spec)
        .with_context(|| format!("No local source for {}", file.id))
}

fn change<'a>(spec: &RemoteSourceSpec, file: &'a SourceFile) -> Result<Change<'a>> {
    let relative = match (spec, &file.origin) {
        (
            RemoteSourceSpec::Local { id, path, .. },
            SourceOrigin::LocalManaged {
                source_id,
                relative_path,
                ..
            },
        ) if id == source_id && path.join(relative_path) == Path::new(&file.path) => relative_path,
        (RemoteSourceSpec::Local { path, .. }, SourceOrigin::Local) => Path::new(&file.path)
            .strip_prefix(path)
            .with_context(|| format!("{} is outside its source", file.id))?
            .to_str()
            .context("Expected a UTF-8 path")?,
        (
            RemoteSourceSpec::SilverBullet { id, space, .. },
            SourceOrigin::SilverBullet {
                source_id,
                space: loaded,
                remote_path,
                ..
            },
        ) if id == source_id && space == loaded => remote_path,
        (
            RemoteSourceSpec::GitRepo {
                id,
                repo_url,
                branch,
                ..
            },
            SourceOrigin::GitRemote {
                source_id,
                repo_url: loaded,
                branch: base,
                relative_path,
                ..
            },
        ) if id == source_id && repo_url == loaded && branch == base => relative_path,
        _ => bail!("{} does not belong to {}", file.id, spec.id()),
    };
    validation::relative(relative)?;
    Ok(Change { file, relative })
}

impl Change<'_> {
    fn locked(&self, locks: &GlobSet) -> bool {
        self.file.origin.is_read_only() || locks.is_match(self.relative)
    }
}

fn lookup<'a>(snapshot: &'a WorkspaceSnapshot, id: &FileId) -> Result<&'a SourceFile> {
    snapshot
        .file(id)
        .with_context(|| format!("Unknown file {id}"))
}

fn base_revision<'a>(snapshot: &'a WorkspaceSnapshot, source_id: &SourceId) -> Option<&'a str> {
    snapshot
        .remote_sources
        .iter()
        .find(|status| status.id == *source_id)
        .and_then(|status| status.revision.as_deref())
        .filter(|revision| !revision.trim().is_empty())
}

pub fn preview_publish(
    manifest: &WorkspaceManifest,
    snapshot: &WorkspaceSnapshot,
    files: &[FileId],
) -> Result<Vec<PublishPreview>> {
    validation::manifest(manifest)?;
    let _lock = disk::CacheLock::acquire(&manifest.cache_dir)?;
    let requested = if files.is_empty() {
        snapshot.files.iter().collect::<Vec<_>>()
    } else {
        files
            .iter()
            .map(|id| lookup(snapshot, id))
            .collect::<Result<_>>()?
    };
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for file in requested {
        groups
            .entry(source(manifest, file)?.id())
            .or_default()
            .push(file);
    }
    let mut previews = Vec::new();
    for spec in &manifest.sources {
        let Some(group) = groups.remove(spec.id()) else {
            continue;
        };
        let mut preview = PublishPreview {
            source_id: spec.id().clone(),
            target_label: spec.label().to_owned(),
            mode: spec.mode(),
            changes: Vec::new(),
            warnings: Vec::new(),
            blocked_reason: None,
        };
        let locks = validation::patterns(spec.read_only())?;
        let root = spec.root(&manifest.cache_dir)?;
        if snapshot.remote_sources.iter().any(|status| {
            status.id == *spec.id() && matches!(status.state, SyncState::Offline { .. })
        }) {
            preview.warnings.push(PublishWarning::StaleCache {
                source_id: spec.id().clone(),
            });
        }
        let missing_base = matches!(spec, RemoteSourceSpec::GitRepo { .. })
            && base_revision(snapshot, spec.id()).is_none();
        for file in group {
            let target = change(spec, file).and_then(|change| {
                let path = disk::target(&root, change.relative)?;
                Ok((change, path))
            });
            let Ok((change, path)) = target else {
                preview.blocked_reason = Some(PublishBlockReason::InvalidPath {
                    file: file.id.clone(),
                });
                continue;
            };
            let before = if path.try_exists()? {
                fs::read_to_string(path)?
            } else {
                String::new()
            };
            if files.is_empty() && before == file.content {
                continue;
            }
            if change.locked(&locks) {
                preview.blocked_reason = Some(PublishBlockReason::ReadOnlyPath {
                    file: file.id.clone(),
                });
            } else if missing_base {
                preview.blocked_reason = Some(PublishBlockReason::MissingRevision {
                    file: file.id.clone(),
                });
            }
            if matches!(
                file.origin,
                SourceOrigin::SilverBullet { revision: None, .. }
            ) {
                preview.warnings.push(PublishWarning::MissingRevision {
                    file: file.id.clone(),
                });
            }
            let (lines, added, removed) = diff_lines(&before, &file.content);
            preview.changes.push(FileDiff {
                file: file.id.clone(),
                display_path: change.relative.to_owned(),
                lines,
                added,
                removed,
            });
        }
        if !preview.changes.is_empty() || preview.blocked_reason.is_some() {
            previews.push(preview);
        }
    }
    Ok(previews)
}

pub fn publish_changes(
    manifest: &WorkspaceManifest,
    snapshot: &WorkspaceSnapshot,
    source_id: &SourceId,
    files: &[FileId],
    message: &str,
) -> Result<PublishResult> {
    publish_changes_with_tools(
        manifest,
        snapshot,
        source_id,
        files,
        message,
        &ToolOverrides::default(),
    )
}

pub fn publish_changes_with_tools(
    manifest: &WorkspaceManifest,
    snapshot: &WorkspaceSnapshot,
    source_id: &SourceId,
    files: &[FileId],
    message: &str,
    tools: &ToolOverrides,
) -> Result<PublishResult> {
    ensure!(!files.is_empty(), "Select files to publish");
    ensure!(
        !message.trim().is_empty() && !message.contains('\0') && !message.trim().starts_with('-'),
        "Invalid commit message"
    );
    validation::manifest(manifest)?;
    let _lock = disk::CacheLock::acquire(&manifest.cache_dir)?;
    let spec = manifest
        .sources
        .iter()
        .find(|s| s.id() == source_id)
        .with_context(|| format!("Unknown source {source_id}"))?;
    let locks = validation::patterns(spec.read_only())?;
    let root = spec.root(&manifest.cache_dir)?;
    let mut seen = BTreeSet::new();
    let mut changes = Vec::new();
    for id in files {
        let file = lookup(snapshot, id)?;
        ensure!(
            source(manifest, file)?.id() == source_id,
            "Wrong source for {id}"
        );
        let change = change(spec, file)?;
        ensure!(!change.locked(&locks), "{} is read-only", change.relative);
        ensure!(
            seen.insert(change.relative),
            "Duplicate target {}",
            change.relative
        );
        disk::target(&root, change.relative)?;
        changes.push(change);
    }
    match spec {
        RemoteSourceSpec::Local { path, .. } => {
            if snapshot.root_path.as_deref().map(Path::new) == Some(path) {
                awp_workspace::save_files(snapshot, files)?;
            } else {
                let local = WorkspaceSnapshot {
                    root_path: Some(path.to_string_lossy().into_owned()),
                    files: changes.iter().map(|change| change.file.clone()).collect(),
                    ..WorkspaceSnapshot::default()
                };
                awp_workspace::save_files(&local, files)?;
            }
            Ok(PublishResult {
                mode: PublishMode::LocalWrite,
                commit: None,
                pr_url: None,
                branch: None,
                files: changes
                    .iter()
                    .map(|change| change.relative.to_owned())
                    .collect(),
            })
        }
        RemoteSourceSpec::SilverBullet { .. } => {
            silverbullet::publish(spec, &root, &changes, message, tools)
        }
        RemoteSourceSpec::GitRepo { .. } => {
            let loaded = base_revision(snapshot, source_id)
                .context("Missing Git base revision. Sync before publishing.")?;
            git::publish(spec, &manifest.cache_dir, &changes, message, loaded, tools)
        }
    }
}
