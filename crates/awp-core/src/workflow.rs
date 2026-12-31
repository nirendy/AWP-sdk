use crate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workflow {
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub backing_doc: Option<FileId>,
    #[serde(default)]
    pub triggers: Vec<String>,
    #[serde(default)]
    pub loadout: Option<LoadoutId>,
    #[serde(default)]
    pub edges: Vec<WorkflowEdge>,
    pub id: WorkflowId,
    pub symbol: String,
    pub module: ModuleId,
    pub title: String,
    pub goal: Option<String>,
    pub steps: Vec<WorkflowStep>,
    pub principles: Vec<PrincipleId>,
    pub premises: Vec<PremiseId>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowStep {
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub tenets: Vec<AnyEntityId>,
    #[serde(default)]
    pub entry: bool,
    #[serde(default)]
    pub loadout: Option<LoadoutId>,
    #[serde(default)]
    pub triggers: Vec<String>,
    #[serde(default)]
    pub skill_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlay: Option<OverlayId>,
    pub order: usize,
    pub symbol: String,
    pub title: String,
    pub skill: Option<SkillId>,
    pub manual_gate: bool,
    pub next: Vec<String>,
    pub span: Span,
}

impl WorkflowStep {
    pub fn invocation(&self) -> Option<AnyEntityId> {
        self.skill
            .clone()
            .map(Into::into)
            .or_else(|| self.overlay.clone().map(Into::into))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowEdge {
    pub from: String,
    pub to: String,
    pub kind: String,
    pub label: Option<String>,
}
