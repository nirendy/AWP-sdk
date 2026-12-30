use anyhow::{Result, bail, ensure};
use awp_core::{RemoteKind, SyncState, SyncedSource, WorkspaceSnapshot};
#[cfg(not(test))]
pub(crate) use awp_remote::sync_manifest;
use awp_remote::{is_manifest_path, load_cached_sources, load_manifest};
use awp_workspace::{LoadOptions, load_workspace};
use std::path::PathBuf;

#[cfg(test)]
pub(crate) fn sync_manifest(manifest: &awp_remote::WorkspaceManifest) -> Result<Vec<SyncedSource>> {
    let tools = awp_remote::ToolOverrides {
        sb: manifest.cache_dir.parent().unwrap().join("sb"),
        ..Default::default()
    };
    awp_remote::sync_manifest_with_tools(manifest, &tools)
}

pub(crate) struct Input {
    pub root: PathBuf,
    pub vault: Option<PathBuf>,
    pub sync: bool,
}

impl Input {
    pub fn load(self) -> Result<WorkspaceSnapshot> {
        Ok(self.load_with_manifest()?.0)
    }

    pub fn load_with_manifest(
        self,
    ) -> Result<(WorkspaceSnapshot, Option<awp_remote::WorkspaceManifest>)> {
        if is_manifest_path(&self.root) && !self.root.is_dir() {
            ensure!(
                self.vault.is_none(),
                "Add the vault as a source of {}",
                self.root.display()
            );
            let manifest = load_manifest(&self.root)?;
            return Ok((
                manifest.snapshot(&sources(&manifest, self.sync)?)?,
                Some(manifest),
            ));
        }
        ensure!(!self.sync, "--sync needs a .yaml manifest");
        Ok((
            load_workspace(&LoadOptions {
                root: self.root,
                vault: self.vault,
            })?,
            None,
        ))
    }
}

fn sources(manifest: &awp_remote::WorkspaceManifest, sync: bool) -> Result<Vec<SyncedSource>> {
    if !sync {
        let cached = load_cached_sources(manifest)?;
        if !cached.iter().any(is_empty_cache) {
            return Ok(cached);
        }
    }
    let synced = sync_manifest(manifest)?;
    let mut unusable = Vec::new();
    for source in &synced {
        let SyncState::Offline { detail } = &source.status.state else {
            continue;
        };
        match source.status.file_count {
            0 => unusable.push(format!("{} ({}): {detail}", source.label, source.id)),
            count => eprintln!(
                "warning: {} is offline. A stale cache is in use. Files: {count}. {detail}",
                source.label
            ),
        }
    }
    if !unusable.is_empty() {
        bail!("Offline with no usable cache: {}", unusable.join("; "));
    }
    Ok(synced)
}

fn is_empty_cache(source: &SyncedSource) -> bool {
    source.kind != RemoteKind::Local && source.status.state == SyncState::Idle
}
