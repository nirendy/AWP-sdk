use crate::{AdviserId, LoadoutId, ProfileId, ProjectId, Span, WorkspaceSnapshot};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarnessRecord {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
    #[serde(skip_deserializing, skip_serializing_if = "BTreeMap::is_empty")]
    pub inherited: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instruction_files: Option<Vec<String>>,
    pub file_char_limit: Option<u64>,
    pub owned_token_budget: Option<u64>,
    pub trust_rule: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook_events: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supported_kinds: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub independent_roles: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeliveryObservation {
    pub receiver: Option<String>,
    pub harness: Option<String>,
    pub runtime_tokens: Option<u64>,
    #[serde(default)]
    pub items: BTreeMap<String, DeliveryEvidence>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeliveryEvidence {
    pub source_rev: Option<String>,
    pub installed_rev: Option<String>,
    #[serde(default)]
    pub missing: bool,
    #[serde(default)]
    pub loaded_state: LoadedState,
    pub owned_tokens: Option<u64>,
    pub on_demand_tokens: Option<u64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadedState {
    #[default]
    Unknown,
    Loaded,
    NotLoaded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryStatus {
    Current,
    Drifted,
    Missing,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryReceiver {
    Profile(ProfileId),
    Loadout(LoadoutId),
    Project(ProjectId),
    Adviser(AdviserId),
    Harness(String),
}

impl WorkspaceSnapshot {
    pub fn delivery_receivers(&self) -> Vec<DeliveryReceiver> {
        use DeliveryReceiver::*;
        self.profiles
            .iter()
            .map(|p| Profile(p.id.clone()))
            .chain(self.loadouts.iter().map(|l| Loadout(l.id.clone())))
            .chain(self.projects.iter().map(|p| Project(p.id.clone())))
            .chain(self.advisers.iter().map(|a| Adviser(a.id.clone())))
            .chain(self.harnesses.iter().map(|h| Harness(h.id.clone())))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveredTokens {
    Absent,
    Unresolved,
    Known(u64),
}

impl DeliveryReceiver {
    pub fn id(&self) -> &str {
        match self {
            Self::Profile(id) => id.as_str(),
            Self::Loadout(id) => id.as_str(),
            Self::Project(id) => id.as_str(),
            Self::Adviser(id) => id.as_str(),
            Self::Harness(id) => id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryKind {
    Instruction,
    AddOn,
    Skill,
    Overlay,
    Patch,
    Guard,
    Policy,
    IndependentRole,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryItem {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skill_patches: Vec<crate::OverlayId>,
    pub id: String,
    pub name: String,
    pub kind: DeliveryKind,
    pub span: Option<Span>,
    pub paths: Vec<Vec<String>>,
    pub source_rev: Option<String>,
    pub installed_rev: Option<String>,
    pub status: DeliveryStatus,
    pub loaded_state: LoadedState,
    pub owned_tokens: Option<u64>,
    pub on_demand_tokens: Option<u64>,
    pub file_chars: Option<u64>,
    pub exceeds_limit: bool,
}

impl DeliveryItem {
    pub fn counted_at(&self) -> Option<&[String]> {
        self.paths.first().map(Vec::as_slice)
    }

    pub fn has_difference(&self) -> bool {
        self.exceeds_limit
            || matches!(
                self.status,
                DeliveryStatus::Drifted | DeliveryStatus::Missing
            )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryOmission {
    pub id: String,
    pub reason: String,
    pub span: Option<Span>,
    pub paths: Vec<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryExclusion {
    pub id: String,
    pub excluded_by: String,
    pub span: Option<Span>,
    pub paths: Vec<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryReport {
    pub receiver: DeliveryReceiver,
    pub harness: Option<String>,
    pub owned_tokens: u64,
    pub owned_budget: Option<u64>,
    pub on_demand_tokens: u64,
    pub runtime_tokens: Option<u64>,
    pub has_unknown_sizes: bool,
    pub items: Vec<DeliveryItem>,
    pub left_out_not_approved: Vec<DeliveryOmission>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded: Vec<DeliveryExclusion>,
}

impl DeliveryReport {
    fn known(&self, size: fn(&DeliveryItem) -> Option<u64>, sum: u64) -> Option<u64> {
        let has_size = |item| size(item).is_some();
        (self.items.is_empty() || self.items.iter().any(has_size)).then_some(sum)
    }

    pub fn known_owned(&self) -> Option<u64> {
        self.known(|item| item.owned_tokens, self.owned_tokens)
    }

    pub fn known_on_demand(&self) -> Option<u64> {
        self.known(|item| item.on_demand_tokens, self.on_demand_tokens)
    }

    pub fn known_total(&self) -> Option<u64> {
        let known = self.known_owned().or(self.runtime_tokens.map(|_| 0))?;
        Some(known.saturating_add(self.runtime_tokens.unwrap_or_default()))
    }

    pub fn is_lower_bound(&self) -> bool {
        self.has_unknown_sizes || self.runtime_tokens.is_none()
    }
}
