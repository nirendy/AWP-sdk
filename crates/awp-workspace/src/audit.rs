mod delivery;
mod lineage;
mod policy;
mod records;

use awp_core::*;
use std::collections::{BTreeMap, BTreeSet};

use AuditCategory::*;
use AuditSeverity::*;

pub fn audit_workspace(snapshot: &WorkspaceSnapshot, today_iso: &str) -> AuditReport {
    let mut audit = Audit {
        snapshot,
        today: today_iso,
        index: crate::relation_index(snapshot),
        approved: awp_lang::approved(snapshot),
        strong: awp_lang::approved_with(snapshot, |p| !lineage::weak(p)),
        policy_uses: BTreeSet::new(),
        findings: Vec::new(),
    };
    audit.workspace_errors();
    audit.lineage();
    audit.policies();
    let mounted = audit.delivery();
    audit.records(&mounted);
    audit.findings.sort_by_key(|f| (f.category, f.severity));
    audit.findings.dedup();
    AuditReport {
        schema_version: 1,
        filters: AuditFilters::default(),
        today_iso: today_iso.to_owned(),
        findings: audit.findings,
    }
}

struct Audit<'a> {
    snapshot: &'a WorkspaceSnapshot,
    today: &'a str,
    index: RelationIndex,
    approved: BTreeSet<AnyEntityId>,
    strong: BTreeSet<AnyEntityId>,
    policy_uses: BTreeSet<AnyEntityId>,
    findings: Vec<AuditFinding>,
}

#[derive(Default)]
struct Subject {
    rule_id: Option<String>,
    id: Option<AnyEntityId>,
    span: Option<Span>,
}

impl Subject {
    fn at(id: impl Into<AnyEntityId>, span: &Span) -> Self {
        Self {
            rule_id: None,
            id: Some(id.into()),
            span: Some(span.clone()),
        }
    }

    fn finding(
        &self,
        category: AuditCategory,
        severity: AuditSeverity,
        message: impl Into<String>,
        why: impl Into<String>,
        remediation: &str,
    ) -> AuditFinding {
        AuditFinding {
            category,
            severity,
            entity_id: self.id.clone(),
            rule_id: self.rule_id.clone(),
            receiver: None,
            harness: None,
            span: self.span.clone(),
            message: message.into(),
            why: why.into(),
            remediation: remediation.to_owned(),
            lineage: None,
        }
    }
}

impl Audit<'_> {
    fn workspace_errors(&mut self) {
        for diag in &self.snapshot.diagnostics {
            if diag.severity == DiagnosticSeverity::Error {
                self.findings.push(
                    Subject {
                        span: Some(diag.span.clone()),
                        ..Subject::default()
                    }
                    .finding(
                        Workspace,
                        Error,
                        awp_lang::diagnostic_message(&diag.code),
                        "Workspace errors can make the audit incomplete.",
                        "Fix the reported error and rerun the audit.",
                    ),
                );
            }
        }
        if self.snapshot.stats.error_count > 0 && self.findings.is_empty() {
            self.findings.push(Subject::default().finding(
                Workspace,
                Error,
                "Workspace has errors",
                "The workspace could not be fully analyzed.",
                "Run awp check and correct the errors.",
            ));
        }
    }

    fn trace(&mut self, mut finding: AuditFinding, path: Vec<AnyEntityId>) {
        finding.lineage = Some(LineageChain { path });
        self.findings.push(finding);
    }

    fn status(&self, id: &AnyEntityId) -> Option<PremiseStatus> {
        match id {
            AnyEntityId::Premise(id) => Some(self.snapshot.premise(id)?.status),
            AnyEntityId::Vision(id) => Some(self.snapshot.vision(id)?.status),
            AnyEntityId::Principle(id) => Some(self.snapshot.principle(id)?.status),
            _ => None,
        }
    }
}
