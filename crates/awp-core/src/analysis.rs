use crate::{AnyEntityId, Attachment, LoadoutId, PremiseId, PrincipleId, SkillId, SymbolKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FalsificationReport {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ready_to_retire: Vec<crate::SoftwarePatchId>,
    pub premise_id: PremiseId,
    pub falls_count: usize,
    pub weakened_count: usize,
    pub items: Vec<ImpactedItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImpactedItem {
    pub kind: SymbolKind,
    pub id: AnyEntityId,
    pub label: String,
    pub severity: ImpactSeverity,
    pub path: Vec<AnyEntityId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImpactSeverity {
    Falls,
    Weakened,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledSkill {
    pub skill_id: SkillId,
    pub loadout_id: Option<LoadoutId>,
    pub relative_path: String,
    pub markdown: String,
    #[serde(default)]
    pub omitted_not_approved: Vec<PrincipleId>,
    pub budget: TokenBudget,
    pub rating: SkillRating,
    pub attachments: Vec<Attachment>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenBudget {
    pub trigger_tokens: usize,
    pub body_tokens: usize,
    pub total_tokens: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillRating {
    pub skill_id: SkillId,
    pub grade: RatingGrade,
    pub score: u8,
    pub reasons: Vec<RatingReason>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RatingGrade {
    A,
    B,
    C,
    D,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RatingReason {
    ConcisePrompt,
    HasClearTrigger,
    MissingTrigger,
    GroundedPrinciples { count: usize },
    UngroundedPrincipleCount { count: usize },
    HasOutcomeGates { count: usize },
    MissingOutcomeGates,
    OrderedPhases { count: usize },
    PhasesWithExitGates { covered: usize, total: usize },
    MissingPhases,
    TypedRoutes { count: usize },
    MissingRoutes,
    VerifiedAttachments { verified: usize, total: usize },
    MissingAttachments { count: usize },
    HasVerbatimBody,
    MissingVerbatimBody,
    ExcessiveCeremony,
    HighBodyTokens { tokens: usize },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadoutMatrixRow {
    pub principle_id: PrincipleId,
    pub skill_states: Vec<(SkillId, PrincipleCoverage)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrincipleCoverage {
    Bundle,
    Direct,
    Excluded,
    None,
}
