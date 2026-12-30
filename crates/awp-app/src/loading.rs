use crate::session::{Finding, delivery_findings};
use awp_core::{
    FileDiff, FileId, PublishBlockReason, PublishMode, PublishPreview, PublishResult,
    PublishWarning, SourceId, SourceOrigin, SyncedSource, WorkspaceSnapshot,
};
use awp_remote::{ToolOverrides, WorkspaceManifest, is_manifest_path};
use awp_ui::tr;
use awp_workspace::LoadOptions;
use parking_lot::Mutex;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Arc,
};

type Writer = Arc<Mutex<()>>;

static CACHE_WRITERS: Mutex<BTreeMap<PathBuf, Writer>> = Mutex::new(BTreeMap::new());

fn writer(manifest: &WorkspaceManifest) -> Writer {
    let mut writers = CACHE_WRITERS.lock();
    writers
        .entry(manifest.cache_dir.clone())
        .or_default()
        .clone()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Missing(PathBuf),
    NotDirectory(PathBuf),
    Unreadable(PathBuf),
    Failed(String),
}

impl Problem {
    pub fn text(&self) -> String {
        match self {
            Self::Missing(path) => format!(tr!(workspace_missing_fmt), path = path.display()),
            Self::NotDirectory(path) => format!(tr!(workspace_not_dir_fmt), path = path.display()),
            Self::Unreadable(path) => format!(tr!(workspace_io_fmt), path = path.display()),
            Self::Failed(detail) => format!(tr!(workspace_load_failed_fmt), detail = detail),
        }
    }
}

impl From<anyhow::Error> for Problem {
    fn from(error: anyhow::Error) -> Self {
        Self::Failed(format!("{error:#}"))
    }
}

#[derive(Debug, Clone)]
pub struct Loaded {
    pub location: PathBuf,
    pub manifest: Option<WorkspaceManifest>,
    pub snapshot: WorkspaceSnapshot,
    pub findings: Vec<Finding>,
}

fn names_manifest(path: &Path) -> bool {
    is_manifest_path(path) && !path.is_dir()
}

pub fn is_workspace(path: &Path) -> bool {
    path.is_dir() || (is_manifest_path(path) && path.is_file())
}

pub fn load(path: &Path) -> Result<Loaded, Problem> {
    let metadata = fs::metadata(path).map_err(|error| match error.kind() {
        ErrorKind::NotFound => Problem::Missing(path.to_owned()),
        ErrorKind::NotADirectory => Problem::NotDirectory(path.to_owned()),
        _ => Problem::Unreadable(path.to_owned()),
    })?;
    if names_manifest(path) {
        let manifest = awp_remote::load_manifest(path)?;
        return federated(path, manifest, awp_remote::load_cached_sources);
    }
    if !metadata.is_dir() {
        return Err(Problem::NotDirectory(path.to_owned()));
    }
    let snapshot = awp_workspace::load_workspace(&LoadOptions {
        root: path.to_owned(),
        vault: None,
    })?;
    Ok(Loaded {
        location: snapshot.root_path.clone().unwrap_or_default().into(),
        manifest: None,
        findings: delivery_findings(&snapshot),
        snapshot,
    })
}

#[cfg(not(test))]
fn tools(_: &WorkspaceManifest) -> ToolOverrides {
    ToolOverrides::default()
}

#[cfg(test)]
fn tools(manifest: &WorkspaceManifest) -> ToolOverrides {
    let root = manifest.cache_dir.parent().unwrap();
    ToolOverrides {
        sb: root.join("sb"),
        vault_commit: root.join("sb"),
        gh: root.join("pr"),
        ..Default::default()
    }
}

pub fn sync(path: &Path) -> Result<Loaded, Problem> {
    let manifest = awp_remote::load_manifest(path)?;
    let writer = writer(&manifest);
    let _writing = writer.lock();
    federated(path, manifest, |manifest| {
        awp_remote::sync_manifest_with_tools(manifest, &tools(manifest))
    })
}

fn federated(
    path: &Path,
    manifest: WorkspaceManifest,
    read: fn(&WorkspaceManifest) -> anyhow::Result<Vec<SyncedSource>>,
) -> Result<Loaded, Problem> {
    let snapshot = awp_workspace::load_federated_with_delivery(
        &read(&manifest)?,
        &manifest.harnesses,
        &manifest.delivery_observations,
    )?;
    let location = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    Ok(Loaded {
        location,
        manifest: Some(manifest),
        findings: delivery_findings(&snapshot),
        snapshot,
    })
}

pub struct Preparation {
    pub manifest: WorkspaceManifest,
    pub snapshot: WorkspaceSnapshot,
    pub files: Vec<FileId>,
    pub diverged: BTreeSet<FileId>,
    pub detached: Vec<DetachedDraft>,
}

pub struct DetachedDraft {
    pub file: FileId,
    pub origin: SourceOrigin,
    pub before: String,
    pub after: String,
}

impl DetachedDraft {
    fn preview(self) -> PublishPreview {
        let (lines, added, removed) = awp_remote::diff_lines(&self.before, &self.after);
        let source_id = self.origin.source_id().cloned();
        let source_id = source_id.unwrap_or_else(|| SourceId::canonical("local"));
        let file = self.file;
        PublishPreview {
            target_label: source_id.to_string(),
            source_id,
            mode: match self.origin {
                SourceOrigin::SilverBullet { .. } => PublishMode::VaultCommit,
                SourceOrigin::GitRemote { .. } => PublishMode::GitPullRequest,
                SourceOrigin::Local | SourceOrigin::LocalManaged { .. } => PublishMode::LocalWrite,
            },
            changes: vec![FileDiff {
                file: file.clone(),
                display_path: file.to_string(),
                lines,
                added,
                removed,
            }],
            warnings: vec![PublishWarning::DetachedDraft { file: file.clone() }],
            blocked_reason: Some(PublishBlockReason::DetachedDraft { file }),
        }
    }
}

impl Preparation {
    pub fn run(self) -> Result<Vec<PublishPreview>, String> {
        let mut previews = Vec::new();
        if !self.files.is_empty() {
            let writer = writer(&self.manifest);
            let _writing = writer.lock();
            previews = awp_remote::preview_publish(&self.manifest, &self.snapshot, &self.files)
                .map_err(|error| format!("{error:#}"))?;
        }
        for preview in &mut previews {
            for change in &preview.changes {
                if self.diverged.contains(&change.file) {
                    preview.warnings.push(PublishWarning::DetachedDraft {
                        file: change.file.clone(),
                    });
                }
            }
        }
        previews.extend(self.detached.into_iter().map(DetachedDraft::preview));
        Ok(previews)
    }
}

pub struct Publication {
    pub manifest: WorkspaceManifest,
    pub snapshot: WorkspaceSnapshot,
    pub source: SourceId,
    pub files: Vec<FileId>,
    pub message: String,
}

impl Publication {
    pub fn send(self) -> Result<PublishResult, String> {
        let writer = writer(&self.manifest);
        let _writing = writer.lock();
        awp_remote::publish_changes_with_tools(
            &self.manifest,
            &self.snapshot,
            &self.source,
            &self.files,
            &self.message,
            &tools(&self.manifest),
        )
        .map_err(|error| format!("{error:#}"))
    }
}
