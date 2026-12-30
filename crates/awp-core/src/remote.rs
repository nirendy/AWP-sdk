use crate::{AdviserId, FileId, LoadoutId, ProjectId, SourceId};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    #[default]
    Workspace,
    Global,
    Project(ProjectId),
    Adviser(AdviserId),
    Loadout(LoadoutId),
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceOrigin {
    #[default]
    Local,
    LocalManaged {
        source_id: SourceId,
        relative_path: String,
        read_only: bool,
    },
    SilverBullet {
        source_id: SourceId,
        space: String,
        remote_path: String,
        revision: Option<String>,
        read_only: bool,
    },
    GitRemote {
        source_id: SourceId,
        repo_url: String,
        relative_path: String,
        branch: String,
        read_only: bool,
    },
}

impl SourceOrigin {
    pub fn is_local(&self) -> bool {
        matches!(self, Self::Local | Self::LocalManaged { .. })
    }

    pub fn same_target(&self, other: &Self) -> bool {
        if self.source_id() != other.source_id() {
            return false;
        }
        match (self, other) {
            (Self::Local, Self::Local) => true,
            (
                Self::LocalManaged {
                    relative_path: a, ..
                },
                Self::LocalManaged {
                    relative_path: b, ..
                },
            ) => a == b,
            (
                Self::SilverBullet {
                    space, remote_path, ..
                },
                Self::SilverBullet {
                    space: other_space,
                    remote_path: other_path,
                    ..
                },
            ) => space == other_space && remote_path == other_path,
            (
                Self::GitRemote {
                    repo_url,
                    branch,
                    relative_path,
                    ..
                },
                Self::GitRemote {
                    repo_url: other_url,
                    branch: other_branch,
                    relative_path: other_path,
                    ..
                },
            ) => repo_url == other_url && branch == other_branch && relative_path == other_path,
            _ => false,
        }
    }

    pub fn is_read_only(&self) -> bool {
        match self {
            Self::Local => false,
            Self::LocalManaged { read_only, .. }
            | Self::SilverBullet { read_only, .. }
            | Self::GitRemote { read_only, .. } => *read_only,
        }
    }

    pub fn source_id(&self) -> Option<&SourceId> {
        match self {
            Self::Local => None,
            Self::LocalManaged { source_id, .. }
            | Self::SilverBullet { source_id, .. }
            | Self::GitRemote { source_id, .. } => Some(source_id),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteKind {
    Local,
    SilverBullet,
    GitRepo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncState {
    Idle,
    Syncing,
    Connected,
    Offline { detail: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteSourceStatus {
    pub id: SourceId,
    pub label: String,
    pub kind: RemoteKind,
    pub state: SyncState,
    pub revision: Option<String>,
    pub file_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SourceLayout {
    pub global_tenets_dirs: Vec<String>,
    pub global_workflows_dirs: Vec<String>,
    pub standing_dirs: Vec<String>,
    pub rubric_paths: Vec<String>,
    #[serde(default)]
    pub project_entities_dir: Option<String>,
    #[serde(default)]
    pub workflows_graph_dirs: Vec<String>,
    pub projects_dir: Option<String>,
    pub advisers_dir: Option<String>,
    pub marketplace_root: Option<String>,
    pub workflow_names_dir: Option<String>,
    pub awp_roots: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncedSource {
    pub id: SourceId,
    pub label: String,
    pub kind: RemoteKind,
    pub root: PathBuf,
    pub status: RemoteSourceStatus,
    pub file_origins: BTreeMap<String, SourceOrigin>,
    pub layout: SourceLayout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublishMode {
    LocalWrite,
    VaultCommit,
    GitPullRequest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffLineKind {
    Context,
    Added,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDiff {
    pub file: FileId,
    pub display_path: String,
    pub lines: Vec<DiffLine>,
    pub added: usize,
    pub removed: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublishWarning {
    MissingRevision { file: FileId },
    StaleCache { source_id: SourceId },
    DetachedDraft { file: FileId },
    CheckSkipped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublishBlockReason {
    ReadOnlyPath { file: FileId },
    InvalidPath { file: FileId },
    MissingRevision { file: FileId },
    DetachedDraft { file: FileId },
    NoChanges,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishPreview {
    pub source_id: SourceId,
    pub target_label: String,
    pub mode: PublishMode,
    pub changes: Vec<FileDiff>,
    pub warnings: Vec<PublishWarning>,
    pub blocked_reason: Option<PublishBlockReason>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishResult {
    pub mode: PublishMode,
    pub commit: Option<String>,
    pub pr_url: Option<String>,
    pub branch: Option<String>,
    pub files: Vec<String>,
}
