use crate::{FileId, LoadoutId, Scope, Span};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AddOnKind {
    Skill,
    Hook,
    Instruction,
    Mcp,
    Subagent,
    Patch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AddOnSource {
    Local {
        path: String,
    },
    Repository {
        url: String,
        path: String,
        revision: Option<String>,
        #[serde(alias = "patches")]
        patches_index: Option<String>,
    },
    Npx {
        spec: String,
    },
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogAddOn {
    pub id: String,
    pub kind: AddOnKind,
    pub name: String,
    pub install_name: String,
    pub description: String,
    pub reason: String,
    pub ownership: String,
    pub status: String,
    pub triage: Option<String>,
    pub compatibility: Vec<String>,
    pub source: AddOnSource,
    pub requires: Vec<String>,
    pub loadouts: Vec<LoadoutId>,
    pub patch_series: Option<FileId>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchEntry {
    pub id: String,
    pub add_on_id: Option<String>,
    pub readme_file: Option<FileId>,
    pub patch_files: Vec<FileId>,
    pub behavior_checks: Vec<String>,
    pub requires: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchSeriesRecord {
    #[serde(default)]
    pub upstream_url: Option<String>,
    #[serde(default)]
    pub upstream_pin: Option<String>,
    pub id: String,
    pub product_id: String,
    pub artifact: String,
    pub index_file: FileId,
    pub loadout: Option<LoadoutId>,
    pub checks_file: Option<FileId>,
    pub patches: Vec<PatchEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddOnContract {
    pub id: String,
    pub title: String,
    pub file: FileId,
    pub summary: String,
    pub providers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddOnInteraction {
    pub id: String,
    pub kind: String,
    pub severity: String,
    pub summary: String,
    pub guidance: String,
    pub contract_ids: Vec<String>,
    pub file: FileId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackedUpstream {
    pub loadout: String,
    pub url: String,
    pub pin: String,
    pub root: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IgnoredUpstream {
    pub url: String,
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillCoverageRecord {
    #[serde(default)]
    pub file: Option<FileId>,
    pub tracked: Vec<TrackedUpstream>,
    pub ignored: Vec<IgnoredUpstream>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetClass {
    pub name: String,
    pub min: Option<usize>,
    pub max: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetRule {
    pub pattern: String,
    pub ceiling: Option<usize>,
    pub class_name: Option<String>,
    pub exempt_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetRegistry {
    pub file: FileId,
    pub scope: Scope,
    pub classes: Vec<BudgetClass>,
    pub rules: Vec<BudgetRule>,
}
