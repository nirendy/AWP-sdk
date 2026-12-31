use crate::{BundleId, InheritedItem, ModuleId, OutcomeId, PrincipleId, SkillId, Span};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extends: Option<SkillId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inherited: Vec<InheritedItem>,
    pub id: SkillId,
    pub symbol: String,
    pub module: ModuleId,
    pub kind: SkillKind,
    pub title: String,
    pub trigger: String,
    pub description: Option<String>,
    pub goal: Option<String>,
    pub use_principles: Vec<PrincipleId>,
    pub use_bundles: Vec<BundleId>,
    pub drop_principles: Vec<PrincipleId>,
    pub outcomes: Vec<OutcomeId>,
    pub phases: Vec<Phase>,
    pub routes: Vec<Route>,
    pub escalations: Vec<String>,
    pub attachments: Vec<Attachment>,
    pub notes: Vec<SkillNote>,
    pub body: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillKind {
    Rule,
    Workflow,
    Prompt,
    Router,
    Reference,
    Template,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Phase {
    pub order: usize,
    pub symbol: String,
    pub instruction: String,
    pub exit_gate: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route {
    pub when: String,
    pub action: RouteAction,
    pub target: SkillId,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteAction {
    Invoke,
    Consult,
    TellUser,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillNote {
    pub title: String,
    pub lines: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    pub path: String,
    pub sha256: Option<String>,
    pub exists: bool,
    pub span: Span,
}
