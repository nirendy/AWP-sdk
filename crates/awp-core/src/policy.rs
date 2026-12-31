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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extends: Vec<PolicyId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude_rules: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub override_rules: Vec<PolicyRuleOverride>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inherited: Vec<InheritedItem>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyRuleOverride {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enforcement: Option<PolicyEnforcement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<PremiseStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope_paths: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppliedOverride {
    pub by: PolicyId,
    pub before: PolicyRuleOverride,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resolved_tenets: Vec<AnyEntityId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<PolicyCheck>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<PolicyId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_owner: Option<PolicyId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<AppliedOverride>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub case: Option<usize>,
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

pub fn resolve_tenet<'a>(
    candidates: impl Iterator<Item = &'a AnyEntityId>,
    module: &ModuleId,
    name: &str,
) -> Result<AnyEntityId, DiagnosticCode> {
    let (wanted, symbol) = match name.split_once(':') {
        Some((kind, symbol)) if !name.contains('#') => (Some(kind), symbol),
        _ => (None, name),
    };
    let candidates = candidates.filter(|id| {
        matches!(
            id.kind(),
            SymbolKind::Premise | SymbolKind::Vision | SymbolKind::Principle
        ) && wanted.is_none_or(|kind| kind == id.kind().as_str())
    });
    crate::ids::resolve_named(candidates, AnyEntityId::as_str, module.as_str(), symbol)
        .cloned()
        .map_err(|code| {
            let symbol = name.into();
            match code {
                DiagnosticCode::DuplicateSymbol { .. } => {
                    DiagnosticCode::DuplicateSymbol { symbol }
                }
                _ => DiagnosticCode::UnresolvedSymbol { symbol },
            }
        })
}
