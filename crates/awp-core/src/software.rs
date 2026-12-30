use crate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatchKind {
    Skill,
    Software,
}

impl Overlay {
    pub fn patch_kind(&self) -> Option<PatchKind> {
        (self.mode != OverlayMode::AsIs).then_some(PatchKind::Skill)
    }
}

impl PatchSeriesRecord {
    pub fn patch_kind(&self) -> PatchKind {
        if self.artifact == "runtime" {
            PatchKind::Software
        } else {
            PatchKind::Skill
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum SoftwarePatchScope {
    #[default]
    Global,
    #[serde(untagged)]
    Project { project: ProjectId },
    #[serde(untagged)]
    Repo { repo: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoftwarePatch {
    pub id: SoftwarePatchId,
    pub name: String,
    #[serde(default)]
    pub scope: SoftwarePatchScope,
    pub target_software: String,
    pub why: String,
    pub until: Option<String>,
    pub bug_premise: Option<PremiseId>,
    pub review_by: Option<String>,
    pub priority: Option<u8>,
    pub confidence: Option<u8>,
    #[serde(default)]
    pub status: PremiseStatus,
    pub span: Option<Span>,
    pub file: Option<FileId>,
}

impl WorkspaceSnapshot {
    pub fn patch_owner(&self, patch: &SoftwarePatch) -> Scope {
        let repo = match &patch.scope {
            SoftwarePatchScope::Global => return Scope::Global,
            SoftwarePatchScope::Project { project } => return Scope::Project(project.clone()),
            SoftwarePatchScope::Repo { repo } => repo,
        };
        let mut projects = self.projects.iter();
        let owner = projects.find(|project| project.repositories.contains(repo));
        let file = patch.file.as_ref().and_then(|id| self.file(id));
        match (owner, file) {
            (Some(project), _) => Scope::Project(project.id.clone()),
            (None, Some(file)) => file.scope.clone(),
            (None, None) => Scope::Workspace,
        }
    }
}

impl SoftwarePatch {
    pub fn patch_kind(&self) -> PatchKind {
        PatchKind::Software
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetirementReason {
    BugFalsified,
    BugRetired,
    ReviewOverdue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoftwarePatchFinding {
    pub id: SoftwarePatchId,
    pub ready_to_retire: bool,
    pub reason: RetirementReason,
}

pub fn software_patch_findings(
    snapshot: &WorkspaceSnapshot,
    today_iso: &str,
    what_if_false: Option<&PremiseId>,
) -> Vec<SoftwarePatchFinding> {
    let mut findings = Vec::new();
    for patch in &snapshot.software_patches {
        if patch.status.approval_group() == ApprovalGroup::Retired {
            continue;
        }
        let premise = patch.bug_premise.as_ref();
        let status = premise
            .and_then(|id| snapshot.premise(id))
            .map(|p| p.status);
        let reason = if premise.is_some() && premise == what_if_false
            || status == Some(PremiseStatus::Falsified)
        {
            RetirementReason::BugFalsified
        } else if matches!(
            status,
            Some(PremiseStatus::Deprecated | PremiseStatus::Superseded)
        ) {
            RetirementReason::BugRetired
        } else if patch
            .review_by
            .as_deref()
            .is_some_and(|date| is_review_overdue(date, today_iso))
        {
            RetirementReason::ReviewOverdue
        } else {
            continue;
        };
        findings.push(SoftwarePatchFinding {
            id: patch.id.clone(),
            ready_to_retire: true,
            reason,
        });
    }
    findings.sort_by(|a, b| a.id.cmp(&b.id));
    findings
}
