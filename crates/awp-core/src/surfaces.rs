use crate::FileId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceOrigin {
    #[default]
    Authored,
    Built,
    Runtime,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadTrigger {
    AlwaysOn,
    OnDemand,
    Hook,
    #[default]
    Manual,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionSurface {
    pub id: String,
    pub name: String,
    pub owner: String,
    pub file: Option<FileId>,
    pub source_path: Option<String>,
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub origin: SurfaceOrigin,
    #[serde(default)]
    pub load_trigger: LoadTrigger,
    #[serde(default)]
    pub receivers: Vec<String>,
    #[serde(default)]
    pub order: usize,
    pub tokens: Option<u64>,
    #[serde(default)]
    pub defines: Vec<String>,
    #[serde(default)]
    pub uses: Vec<String>,
    #[serde(default)]
    pub adapts: Vec<String>,
    pub built_from: Option<String>,
}

impl InstructionSurface {
    pub fn path(&self) -> Option<&str> {
        self.source_path
            .as_deref()
            .or_else(|| self.file.as_ref().map(FileId::as_str))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Responsibility {
    Defines,
    Uses,
    Adapts,
}

pub type ResponsibilityMatrix = BTreeMap<String, BTreeMap<String, BTreeSet<Responsibility>>>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "ruling", rename_all = "snake_case")]
pub enum OverlapDecision {
    KeepOneOwner { owner: String },
    IntendedCopy,
    NotTheSame,
    Later,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverlapRuling {
    pub left: String,
    pub right: String,
    pub topic: Option<String>,
    pub reason: Option<String>,
    #[serde(flatten)]
    pub decision: OverlapDecision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceFindingKind {
    MultiWriterCollision,
    ExactCopyWithoutSharedOrigin,
    BuiltVsSourceDrift,
    UnreachedSurface,
    OverlapCandidate,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SurfaceFinding {
    pub kind: SurfaceFindingKind,
    pub left: String,
    pub right: Option<String>,
    pub topic: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceReport {
    pub surfaces: Vec<InstructionSurface>,
    pub load_orders: BTreeMap<String, Vec<String>>,
    pub matrix: ResponsibilityMatrix,
    pub findings: Vec<SurfaceFinding>,
    pub rulings: Vec<OverlapRuling>,
}
