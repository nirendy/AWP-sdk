use crate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyProjection {
    pub id: PolicyId,
    pub title: String,
    pub scope: Scope,
    pub file: FileId,
    pub rules_file: FileId,
    pub tests_file: Option<FileId>,
    pub native_checker: String,
    pub shared_in_loadouts: Vec<LoadoutId>,
    pub rules: Vec<PolicyRule>,
    pub test_cases: Vec<PolicyTestCase>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyRule {
    pub id: String,
    pub description: String,
    #[serde(default)]
    pub enforcement: PolicyEnforcement,
    #[serde(default)]
    pub status: PremiseStatus,
    #[serde(default)]
    pub scope_paths: Vec<String>,
    #[serde(default)]
    pub tenets: Vec<String>,
    pub review_by: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyEnforcement {
    #[default]
    Required,
    Advisory,
    Ratchet,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyTestCase {
    pub name: String,
    pub rule_id: String,
    pub expected_outcome: PolicyOutcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyOutcome {
    Pass,
    Violation,
}

pub fn resolve_policy(
    policies: &[PolicyProjection],
    module: &ModuleId,
    name: &str,
) -> Result<PolicyId, DiagnosticCode> {
    crate::ids::resolve_named(
        policies.iter().map(|p| &p.id),
        PolicyId::as_str,
        module.as_str(),
        name,
    )
    .cloned()
}
