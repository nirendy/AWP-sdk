use crate::{RemoteSourceSpec, WorkspaceManifest, disk, load_cached_sources, validation};
use anyhow::{Context, Result, ensure};
use awp_core::*;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct WorkspaceInspection {
    pub manifest_path: PathBuf,
    pub manifest_text: String,
    pub cache_dir: PathBuf,
    pub sources: Vec<InspectedSource>,
    pub skipped: Vec<SkippedPath>,
    pub output_targets: Vec<OutputTarget>,
}

#[derive(Debug, Clone)]
pub struct InspectedSource {
    pub status: RemoteSourceStatus,
    pub root: PathBuf,
    pub layout: SourceLayout,
    pub read_only: Vec<String>,
}

pub use awp_workspace::{SkipReason, SkippedPath};

pub fn inspect_workspace(
    path: &Path,
    manifest: WorkspaceManifest,
    manifest_text: String,
) -> Result<WorkspaceInspection> {
    let sources = load_cached_sources(&manifest)?;
    let skipped =
        awp_workspace::inspect_sources(&sources, &manifest.harnesses, &manifest.surfaces)?;
    let mut resolved = Vec::new();
    for (source, spec) in sources.iter().zip(&manifest.sources) {
        resolved.push(InspectedSource {
            status: source.status.clone(),
            root: source.root.clone(),
            layout: source.layout.clone(),
            read_only: spec.read_only().to_vec(),
        });
    }
    Ok(WorkspaceInspection {
        manifest_path: path.canonicalize().unwrap_or_else(|_| path.to_owned()),
        manifest_text,
        cache_dir: manifest.cache_dir,
        sources: resolved,
        skipped,
        output_targets: manifest.output_targets,
    })
}

pub fn resolve_compile_target(
    snapshot: &WorkspaceSnapshot,
    manifest: Option<&WorkspaceManifest>,
    name: Option<&str>,
) -> Result<PathBuf> {
    let targets = manifest.map_or(&[][..], |m| m.output_targets.as_slice());
    let selected = match name {
        Some(id) => Some(
            targets
                .iter()
                .find(|t| t.id == id)
                .with_context(|| format!("Unknown output target {id}"))?,
        ),
        None => targets
            .iter()
            .find(|t| t.default)
            .or_else(|| targets.first()),
    };
    let Some(manifest) = manifest else {
        return Ok(Path::new(snapshot.root_path.as_ref().context("No local source")?).join("dist"));
    };
    let owner = selected.and_then(|t| t.source.as_ref());
    let source = manifest
        .sources
        .iter()
        .find(|s| s.kind() == RemoteKind::Local && owner.is_none_or(|id| id == s.id()))
        .context("Output needs a local source")?;
    let RemoteSourceSpec::Local { path: root, .. } = source else {
        unreachable!()
    };
    let directory = selected.map_or(Path::new("dist"), |t| t.path.as_path());
    validation::relative(directory.to_str().context("Invalid output path")?)?;
    let path = root.join(directory);
    disk::directory(root, &path)?;
    if source.read_only().is_empty() {
        return Ok(path);
    }
    let locks = validation::patterns(source.read_only())?;
    ensure!(!locks.is_match(directory), "Output directory is read-only");
    for output in awp_workspace::output_paths(snapshot)? {
        ensure!(
            !locks.is_match(directory.join(&output)),
            "Read-only output {}",
            output.display()
        );
    }
    Ok(path)
}
