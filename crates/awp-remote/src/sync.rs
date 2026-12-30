use crate::{
    RemoteSourceSpec, ToolOverrides, WorkspaceManifest, disk, git, silverbullet, validation,
};
use anyhow::{Context, Result};
use awp_core::{RemoteSourceStatus, SourceOrigin, SyncState, SyncedSource};
use std::{collections::BTreeMap, path::Path};
use walkdir::WalkDir;

pub fn load_cached_sources(manifest: &WorkspaceManifest) -> Result<Vec<SyncedSource>> {
    load(manifest, None)
}

pub fn sync_manifest(manifest: &WorkspaceManifest) -> Result<Vec<SyncedSource>> {
    sync_manifest_with_tools(manifest, &ToolOverrides::default())
}

pub fn sync_manifest_with_tools(
    manifest: &WorkspaceManifest,
    tools: &ToolOverrides,
) -> Result<Vec<SyncedSource>> {
    load(manifest, Some(tools))
}

fn load(
    manifest: &WorkspaceManifest,
    refresh: Option<&ToolOverrides>,
) -> Result<Vec<SyncedSource>> {
    validation::manifest(manifest)?;
    let _lock = disk::CacheLock::acquire(&manifest.cache_dir)?;
    manifest
        .sources
        .iter()
        .map(|source| {
            load_source(source, &manifest.cache_dir, refresh)
                .with_context(|| format!("Cannot load source {}", source.id()))
        })
        .collect()
}

fn load_source(
    source: &RemoteSourceSpec,
    cache: &Path,
    refresh: Option<&ToolOverrides>,
) -> Result<SyncedSource> {
    let mut root = source.root(cache)?;
    let failure = if let Some(tools) = refresh {
        match source {
            RemoteSourceSpec::Local { .. } => None,
            RemoteSourceSpec::SilverBullet { .. } => silverbullet::sync(source, &root, tools).err(),
            RemoteSourceSpec::GitRepo { .. } => git::sync(source, &root).err(),
        }
    } else {
        None
    };
    let locks = validation::patterns(source.read_only())?;
    let mut file_origins = BTreeMap::new();
    let mut revision = None;
    let populated = match source {
        RemoteSourceSpec::SilverBullet { id, space, .. } => {
            if refresh.is_some() && failure.is_none() {
                root = source.root(cache)?;
            }
            let index = silverbullet::cached(source, &root)?;
            let populated = index.is_some();
            for (path, entry) in index.unwrap_or_default() {
                if root.join(&path).try_exists()? {
                    let origin = SourceOrigin::SilverBullet {
                        source_id: id.clone(),
                        space: space.clone(),
                        remote_path: path.clone(),
                        revision: Some(entry.revision),
                        read_only: locks.is_match(&path),
                    };
                    file_origins.insert(path, origin);
                }
            }
            populated
        }
        RemoteSourceSpec::GitRepo {
            id,
            branch,
            repo_url,
            ..
        } => {
            revision = git::cached(source, &root)?;
            if revision.is_some() {
                for path in git::tracked_paths(&root)? {
                    let origin = SourceOrigin::GitRemote {
                        source_id: id.clone(),
                        repo_url: repo_url.clone(),
                        relative_path: path.clone(),
                        branch: branch.clone(),
                        read_only: locks.is_match(&path),
                    };
                    file_origins.insert(path, origin);
                }
            }
            revision.is_some()
        }
        RemoteSourceSpec::Local { id, .. } => {
            if root.is_dir() {
                for path in paths(&root, cache)? {
                    let origin = SourceOrigin::LocalManaged {
                        source_id: id.clone(),
                        relative_path: path.clone(),
                        read_only: locks.is_match(&path),
                    };
                    file_origins.insert(path, origin);
                }
            }
            root.is_dir()
        }
    };
    let state = match failure {
        Some(error) => SyncState::Offline {
            detail: format!("{error:#}"),
        },
        None if populated => SyncState::Connected,
        None => SyncState::Idle,
    };
    let status = RemoteSourceStatus {
        id: source.id().clone(),
        label: source.label().into(),
        kind: source.kind(),
        state,
        revision,
        file_count: file_origins.len(),
    };
    Ok(SyncedSource {
        id: status.id.clone(),
        label: status.label.clone(),
        kind: status.kind,
        root,
        status,
        file_origins,
        layout: source.layout().clone(),
    })
}

fn paths(root: &Path, cache: &Path) -> Result<Vec<String>> {
    let lock = cache.join(".awp-cache.lock");
    let mut files = Vec::new();
    let entries = WalkDir::new(root)
        .follow_root_links(false)
        .into_iter()
        .filter_entry(|entry| {
            entry.depth() == 0
                || entry.path() != cache
                    && entry.path() != lock
                    && ![".git", "node_modules", "target"]
                        .iter()
                        .any(|name| entry.file_name() == *name)
        });
    for entry in entries {
        let entry = entry?;
        if entry.file_type().is_file() {
            let path = entry
                .path()
                .strip_prefix(root)?
                .to_str()
                .context("Non-UTF-8 source path")?;
            files.push(path.replace(std::path::MAIN_SEPARATOR, "/"));
        }
    }
    Ok(files)
}
