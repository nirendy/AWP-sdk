use crate::{
    AdviserId, BundleId, FileId, GuardId, LoadoutId, ModuleId, OutcomeId, OverlayId, PremiseId,
    PrincipleId, ProfileId, ProjectId, Scope, SkillId, Span, TermId, WorkflowId,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Premise {
    pub id: PremiseId,
    pub symbol: String,
    pub module: ModuleId,
    pub statement: String,
    pub when_false: Option<String>,
    pub status: PremiseStatus,
    pub owner: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PremiseStatus {
    Accepted,
    Proposed,
    Deprecated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Principle {
    pub id: PrincipleId,
    pub symbol: String,
    pub module: ModuleId,
    pub rule: String,
    pub grounding: GroundingMode,
    pub from: Vec<PremiseId>,
    pub prefers: Option<String>,
    pub over: Option<String>,
    pub frame: FramingMode,
    pub reference: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroundingMode {
    All,
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FramingMode {
    Balanced,
    PositiveOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    pub id: OutcomeId,
    pub symbol: String,
    pub module: ModuleId,
    pub check: String,
    pub evidence: EvidenceKind,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceKind {
    CommandOutput,
    Artifact,
    Diff,
    Verdict,
    Measurement,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bundle {
    pub id: BundleId,
    pub symbol: String,
    pub module: ModuleId,
    pub principles: Vec<PrincipleId>,
    pub bundles: Vec<BundleId>,
    pub outcomes: Vec<OutcomeId>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Term {
    pub id: TermId,
    pub symbol: String,
    pub module: ModuleId,
    pub label: String,
    pub definition: String,
    pub avoid: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guard {
    pub id: GuardId,
    pub symbol: String,
    pub module: ModuleId,
    pub prevents: String,
    pub mode: GuardMode,
    pub runs_at: String,
    pub check: Option<String>,
    pub serves: Vec<PrincipleId>,
    pub tensions: Vec<PrincipleId>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardMode {
    Block,
    Warn,
    Audit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workflow {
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
    pub order: usize,
    pub symbol: String,
    pub title: String,
    pub skill: Option<SkillId>,
    pub manual_gate: bool,
    pub next: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loadout {
    pub id: LoadoutId,
    pub symbol: String,
    pub module: ModuleId,
    pub use_principles: Vec<PrincipleId>,
    pub use_bundles: Vec<BundleId>,
    pub skills: Vec<SkillId>,
    #[serde(default)]
    pub nested_loadouts: Vec<LoadoutId>,
    #[serde(default)]
    pub add_ons: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub id: ProfileId,
    pub symbol: String,
    pub module: ModuleId,
    pub harnesses: Vec<String>,
    pub always_on_budget: Option<usize>,
    pub loadouts: Vec<LoadoutId>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Overlay {
    pub id: OverlayId,
    pub symbol: String,
    pub module: ModuleId,
    pub upstream: String,
    pub pin: String,
    pub path: String,
    pub mode: OverlayMode,
    pub drops: Vec<IntentionalDrop>,
    pub target: SkillId,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayMode {
    AsIs,
    Patched,
    TenetOverlay,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentionalDrop {
    pub item: String,
    pub reason: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: ProjectId,
    pub slug: String,
    pub name: String,
    pub scope: Scope,
    pub dispatcher: Option<String>,
    pub bound_profiles: Vec<String>,
    pub bound_loadouts: Vec<LoadoutId>,
    pub workflow_files: Vec<FileId>,
    pub has_tenets: bool,
    pub has_glossary: bool,
    pub has_guards: bool,
    pub has_budgets: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Adviser {
    pub id: AdviserId,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub remit: String,
    pub scope: Scope,
    pub soul_file: Option<FileId>,
    pub loadouts: Vec<LoadoutId>,
    pub skills: Vec<SkillId>,
    pub workflows: Vec<String>,
    pub watches: Vec<String>,
    pub adapters: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentKind {
    StandingRule,
    WorkflowDoc,
    Rubric,
    Soul,
    SkillMarkdown,
    PatchSeries,
    Budget,
    CatalogManifest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleDocument {
    pub id: FileId,
    pub title: String,
    pub scope: Scope,
    pub kind: DocumentKind,
    pub relative_path: String,
    pub token_count: usize,
}
