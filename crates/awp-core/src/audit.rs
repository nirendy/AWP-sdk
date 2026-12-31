use crate::{AnyEntityId, Span};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditCategory {
    Workspace,
    Lineage,
    Policy,
    Orphan,
    Conflict,
    Staleness,
    Harness,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LineageChain {
    pub path: Vec<AnyEntityId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditFinding {
    pub category: AuditCategory,
    pub severity: AuditSeverity,
    pub entity_id: Option<AnyEntityId>,
    pub span: Option<Span>,
    pub rule_id: Option<String>,
    pub harness: Option<String>,
    pub receiver: Option<String>,
    pub message: String,
    pub why: String,
    pub remediation: String,
    pub lineage: Option<LineageChain>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditReport {
    pub schema_version: u32,
    pub filters: AuditFilters,
    pub today_iso: String,
    pub findings: Vec<AuditFinding>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditFilters {
    pub categories: Vec<AuditCategory>,
    pub scopes: Vec<String>,
    pub strict: bool,
}

impl AuditReport {
    pub fn fails(&self, strict: bool) -> bool {
        self.findings.iter().any(|finding| match finding.severity {
            AuditSeverity::Error => true,
            AuditSeverity::Warning => strict,
            AuditSeverity::Info => false,
        })
    }
}
