use crate::labels;
use crate::theme::Theme;
use crate::tr_relations;
use crate::widgets::badge;
use awp_core::{
    AnyEntityId, ApprovalGroup, Decision, Guard, Premise, Principle, SoftwarePatch, Term, Vision,
    WorkspaceSnapshot, is_review_overdue,
};
use egui::{Color32, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing<'a> {
    pub status: &'a str,
    pub group: ApprovalGroup,
    pub priority: Option<u8>,
    pub confidence: Option<u8>,
    pub review_by: Option<&'a str>,
    pub review_when: Option<&'a str>,
}

macro_rules! tenets {
    ($($record:ident),+) => {
        $(impl<'a> From<&'a $record> for Standing<'a> {
            fn from(item: &'a $record) -> Self {
                Self {
                    status: labels::tenet_status(item.status),
                    group: item.status.approval_group(),
                    priority: item.priority,
                    confidence: item.confidence,
                    review_by: item.review_by.as_deref(),
                    review_when: item.review_when.as_deref(),
                }
            }
        })+
    };
}

tenets!(Vision, Premise, Principle, Guard);

impl<'a> From<&'a Decision> for Standing<'a> {
    fn from(item: &'a Decision) -> Self {
        Self {
            status: labels::decision_status(item.status),
            group: item.status.approval_group(),
            priority: item.priority,
            confidence: item.confidence,
            review_by: item.review_by.as_deref(),
            review_when: item.review_trigger.as_deref(),
        }
    }
}

impl<'a> From<&'a SoftwarePatch> for Standing<'a> {
    fn from(item: &'a SoftwarePatch) -> Self {
        Self {
            status: labels::tenet_status(item.status),
            group: item.status.approval_group(),
            priority: item.priority,
            confidence: item.confidence,
            review_by: item.review_by.as_deref(),
            review_when: item.until.as_deref(),
        }
    }
}

impl<'a> From<&'a Term> for Standing<'a> {
    fn from(item: &'a Term) -> Self {
        let status = item.status.as_deref().unwrap_or_default();
        let group = match status.to_lowercase().as_str() {
            "accepted" | "approved" | "active" => ApprovalGroup::InForce,
            "proposed" | "draft" | "candidate" | "experimental" => ApprovalGroup::WaitingForRuling,
            "deprecated" | "superseded" | "retired" => ApprovalGroup::Retired,
            _ => ApprovalGroup::NoStatus,
        };
        Self {
            status,
            group,
            priority: None,
            confidence: None,
            review_by: None,
            review_when: None,
        }
    }
}

impl<'a> Standing<'a> {
    pub fn of(snapshot: &'a WorkspaceSnapshot, id: &AnyEntityId) -> Option<Self> {
        Some(match id {
            AnyEntityId::Vision(id) => snapshot.vision(id)?.into(),
            AnyEntityId::Premise(id) => snapshot.premise(id)?.into(),
            AnyEntityId::Principle(id) => snapshot.principle(id)?.into(),
            AnyEntityId::Guard(id) => snapshot.guard(id)?.into(),
            AnyEntityId::Decision(id) => snapshot.decision(id)?.into(),
            AnyEntityId::SoftwarePatch(id) => snapshot.software_patch(id)?.into(),
            AnyEntityId::Term(id) => snapshot.term(id)?.into(),
            _ => return None,
        })
    }

    pub fn is_overdue(&self, today: &str) -> bool {
        self.group != ApprovalGroup::Retired
            && self
                .review_by
                .is_some_and(|date| is_review_overdue(date, today))
    }
}

pub(crate) fn group_color(group: ApprovalGroup, theme: &Theme) -> Color32 {
    match group {
        ApprovalGroup::InForce => theme.ok,
        ApprovalGroup::WaitingForRuling => theme.warn,
        ApprovalGroup::NoStatus => theme.accent2,
        ApprovalGroup::Retired => theme.neutral,
    }
}

pub(crate) fn standing_badges(ui: &mut Ui, standing: &Standing<'_>, today: &str, theme: &Theme) {
    let color = group_color(standing.group, theme);
    let group = labels::approval_group(standing.group);
    badge(ui, group, color, theme);
    let is_said = standing.group == ApprovalGroup::NoStatus || standing.status.is_empty();
    if !is_said {
        badge(ui, standing.status, theme.neutral, theme);
    }
    if standing.is_overdue(today) {
        badge(ui, tr_relations!(review_overdue), theme.danger, theme);
    }
}
