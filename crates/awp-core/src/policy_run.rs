use crate::{PolicyEnforcement, PolicyId, PolicyOutcome};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PolicyCheck {
    AllowedFiles {
        #[serde(default)]
        required: Vec<String>,
        #[serde(default)]
        allowed: Vec<String>,
    },
    CrateDependencies {
        #[serde(default = "crates_table")]
        table: String,
        #[serde(default = "imports_column")]
        column: String,
        #[serde(default)]
        complete_table: bool,
        #[serde(default)]
        workspace_dependencies: bool,
        #[serde(default)]
        workspace_lints: bool,
    },
    GlossaryTerms {
        bindings: BTreeMap<String, Vec<String>>,
    },
    RustSourceStyle {
        forbid: Vec<RustStyleRule>,
    },
}

fn crates_table() -> String {
    "crates".into()
}

fn imports_column() -> String {
    "imports".into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RustStyleRule {
    Comments,
    LintOverrides,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyViolation {
    pub message: String,
    pub file: Option<String>,
    pub line: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum PolicyRunState {
    Pass { inspected: usize },
    Violation { violations: Vec<PolicyViolation> },
    NotRun { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyRuleResult {
    pub policy_id: PolicyId,
    pub rule_id: String,
    pub origin: Option<PolicyId>,
    pub description: String,
    pub enforcement: PolicyEnforcement,
    pub blocking: bool,
    #[serde(flatten)]
    pub result: PolicyRunState,
}

impl PolicyRuleResult {
    pub fn is_failure(&self) -> bool {
        self.blocking && matches!(self.result, PolicyRunState::Violation { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyFixtureResult {
    pub policy_id: PolicyId,
    pub rule_id: String,
    pub name: String,
    pub file: String,
    pub line: Option<usize>,
    pub expected: PolicyOutcome,
    pub verified: bool,
    #[serde(flatten)]
    pub result: PolicyRunState,
}

impl PolicyFixtureResult {
    pub fn is_failure(&self) -> bool {
        !self.verified && !matches!(self.result, PolicyRunState::NotRun { .. })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyRunReport {
    pub root: String,
    pub problems: Vec<PolicyViolation>,
    pub rules: Vec<PolicyRuleResult>,
    pub fixtures: Vec<PolicyFixtureResult>,
    pub replaced: BTreeMap<PolicyId, Vec<PolicyId>>,
}

impl PolicyRunReport {
    pub fn not_run(&self) -> usize {
        let rules = self.rules.iter().map(|item| &item.result);
        let states = rules.chain(self.fixtures.iter().map(|item| &item.result));
        states
            .filter(|state| matches!(state, PolicyRunState::NotRun { .. }))
            .count()
    }

    pub fn failures(&self) -> usize {
        let rules = self.rules.iter().filter(|item| item.is_failure()).count();
        let fixtures = self.fixtures.iter().filter(|item| item.is_failure());
        self.problems.len() + rules + fixtures.count()
    }
}
