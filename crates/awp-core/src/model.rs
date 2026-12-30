use crate::{
    AdviserId, AnyEntityId, BundleId, DecisionId, FileId, GuardId, LoadoutId, ModuleId, OutcomeId,
    OverlayId, PolicyId, PremiseId, PrincipleId, ProfileId, ProjectId, Scope, SkillId, Span,
    TermId, VisionId, WorkflowId,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Premise {
    #[serde(default)]
    pub priority: Option<u8>,
    #[serde(default)]
    pub confidence: Option<u8>,
    pub id: PremiseId,
    pub symbol: String,
    pub module: ModuleId,
    pub statement: String,
    pub when_false: Option<String>,
    #[serde(default)]
    pub review_by: Option<String>,
    pub review_when: Option<String>,
    #[serde(default)]
    pub status: PremiseStatus,
    pub owner: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PremiseStatus {
    #[default]
    Unspecified,
    Accepted,
    Proposed,
    Experimental,
    Deprecated,
    Superseded,
    Falsified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Principle {
    #[serde(default)]
    pub from_visions: Vec<VisionId>,
    #[serde(default)]
    pub from_principles: Vec<PrincipleId>,
    #[serde(default)]
    pub status: PremiseStatus,
    #[serde(default)]
    pub priority: Option<u8>,
    #[serde(default)]
    pub confidence: Option<u8>,
    #[serde(default)]
    pub standalone: bool,
    #[serde(default)]
    pub review_by: Option<String>,
    pub review_when: Option<String>,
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
    #[serde(default)]
    pub related: Vec<String>,
    #[serde(default)]
    pub imports: Vec<String>,
    #[serde(default)]
    pub status: Option<String>,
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
    pub priority: Option<u8>,
    #[serde(default)]
    pub status: PremiseStatus,
    pub baseline: Option<String>,
    pub review_by: Option<String>,
    pub review_when: Option<String>,
    pub confidence: Option<u8>,
    #[serde(default)]
    pub serves_tenets: Vec<AnyEntityId>,
    #[serde(default)]
    pub tensions_tenets: Vec<AnyEntityId>,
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

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(from = "String", rename_all = "snake_case")]
pub enum GuardMode {
    Block,
    Warn,
    Audit,
    Ratchet,
    Unspecified,
    #[serde(untagged)]
    Custom(String),
}

impl From<String> for GuardMode {
    fn from(value: String) -> Self {
        match value.as_str() {
            "block" => Self::Block,
            "warn" => Self::Warn,
            "audit" => Self::Audit,
            "ratchet" => Self::Ratchet,
            "" | "unspecified" => Self::Unspecified,
            _ => Self::Custom(value),
        }
    }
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
pub struct Loadout {
    #[serde(default)]
    pub policies: Vec<PolicyId>,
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
    #[serde(default)]
    pub add_ons: Vec<String>,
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
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub related_to: Vec<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub repositories: Vec<String>,
    #[serde(default)]
    pub bound_add_ons: Vec<String>,
    #[serde(default)]
    pub entity_file: Option<FileId>,
    #[serde(default)]
    pub overview_file: Option<FileId>,
    #[serde(default)]
    pub adapter: Option<ProjectAdapterSummary>,
    #[serde(default)]
    pub has_decisions: bool,
    #[serde(default)]
    pub has_specs: bool,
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
    #[serde(default)]
    pub presence: Option<String>,
    #[serde(default)]
    pub council_seat: Option<bool>,
    #[serde(default)]
    pub runtime_name: Option<String>,
    #[serde(default)]
    pub bot_id: Option<String>,
    #[serde(default)]
    pub marketplace_only: bool,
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
    Decision,
    DecisionSpec,
    ProjectSpec,
    ProjectEntity,
    Overview,
    PatchDiff,
    PatchReadme,
    AddOnContract,
    AddOnInteractions,
    SkillCoverage,
    WorkflowGraphSource,
    Verification,
    RetiredSkills,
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionStatus {
    #[default]
    Unspecified,
    Experimental,
    Accepted,
    Proposed,
    Deprecated,
    Superseded,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vision {
    pub id: VisionId,
    pub symbol: String,
    pub module: ModuleId,
    pub statement: String,
    #[serde(default)]
    pub review_by: Option<String>,
    pub review_when: Option<String>,
    #[serde(default)]
    pub status: PremiseStatus,
    pub priority: Option<u8>,
    pub confidence: Option<u8>,
    pub owner: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    pub review_by: Option<String>,
    pub priority: Option<u8>,
    pub confidence: Option<u8>,
    pub id: DecisionId,
    pub symbol: String,
    pub module: ModuleId,
    pub title: String,
    pub area: String,
    #[serde(default)]
    pub status: DecisionStatus,
    pub summary: String,
    pub review_trigger: Option<String>,
    pub serves: Vec<AnyEntityId>,
    pub tensions: Vec<AnyEntityId>,
    pub upstream: Vec<String>,
    pub spec_file: Option<FileId>,
    pub body_lines: usize,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterModuleSummary {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub enabled: bool,
    pub resource_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectAdapterSummary {
    pub entrypoint: Option<String>,
    pub dispatcher: Option<String>,
    pub markers: Vec<String>,
    pub modules: Vec<AdapterModuleSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowEdge {
    pub from: String,
    pub to: String,
    pub kind: String,
    pub label: Option<String>,
}
