use crate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalGroup {
    InForce,
    WaitingForRuling,
    NoStatus,
    Retired,
}

impl PremiseStatus {
    pub fn approval_group(self) -> ApprovalGroup {
        match self {
            Self::Accepted => ApprovalGroup::InForce,
            Self::Proposed | Self::Experimental => ApprovalGroup::WaitingForRuling,
            Self::Unspecified => ApprovalGroup::NoStatus,
            Self::Deprecated | Self::Superseded | Self::Falsified => ApprovalGroup::Retired,
        }
    }
}

impl DecisionStatus {
    pub fn approval_group(self) -> ApprovalGroup {
        match self {
            Self::Accepted => ApprovalGroup::InForce,
            Self::Proposed | Self::Experimental => ApprovalGroup::WaitingForRuling,
            Self::Unspecified => ApprovalGroup::NoStatus,
            Self::Deprecated | Self::Superseded => ApprovalGroup::Retired,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewReminder {
    pub id: AnyEntityId,
    pub review_by: String,
    pub group: ApprovalGroup,
}

fn days_in_month(year: u64, month: u64) -> u64 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    }
}

pub fn today_utc() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let mut days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86400;
    let mut year = 1970;
    let mut month = 1;
    while days >= days_in_month(year, month) {
        days -= days_in_month(year, month);
        month += 1;
        if month > 12 {
            year += 1;
            month = 1;
        }
    }
    format!("{year:04}-{month:02}-{:02}", days + 1)
}

pub fn valid_review_date(value: &str) -> bool {
    let digits = |s: &str, len| {
        (s.len() == len && s.bytes().all(|c| c.is_ascii_digit())).then(|| s.parse::<u64>().unwrap())
    };
    let mut fields = value.split('-');
    let Some(year) = fields.next().and_then(|v| digits(v, 4)) else {
        return false;
    };
    let Some(month) = fields.next().and_then(|v| digits(v, 2)) else {
        return false;
    };
    let Some(day) = fields.next().and_then(|v| digits(v, 2)) else {
        return false;
    };
    fields.next().is_none() && year > 0 && (1..=days_in_month(year, month)).contains(&day)
}

pub const MIN_STRONG_CONFIDENCE_PERCENT: u8 = 50;

pub fn valid_confidence(percent: u8) -> bool {
    percent <= 100
}

pub fn is_review_overdue(review_by: &str, today_iso: &str) -> bool {
    review_by < today_iso && valid_review_date(review_by) && valid_review_date(today_iso)
}

pub fn collect_review_reminders(
    snapshot: &WorkspaceSnapshot,
    today_iso: &str,
) -> Vec<ReviewReminder> {
    let mut reminders = Vec::new();
    macro_rules! collect {
        ($($items:ident),+) => {
            $(for item in &snapshot.$items {
                let group = item.status.approval_group();
                if group != ApprovalGroup::Retired && let Some(date) = &item.review_by && is_review_overdue(date, today_iso) {
                    reminders.push(ReviewReminder { id: item.id.clone().into(), review_by: date.clone(), group });
                }
            })+
        };
    }
    collect!(
        decisions,
        visions,
        premises,
        principles,
        guards,
        software_patches
    );
    reminders.sort_by(|a, b| (&a.review_by, &a.id).cmp(&(&b.review_by, &b.id)));
    reminders
}
