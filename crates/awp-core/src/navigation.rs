use crate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NavigationTarget {
    Entity(AnyEntityId),
    Document(FileId),
    Group(GroupTarget),
    DeliveryReceiver {
        receiver: String,
        harness: Option<String>,
    },
    WorkspaceSources,
    Search,
    Settings,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupTarget {
    AllProjects,
    AllAdvisers,
    AllLoadouts,
    AllSkills,
    AllSurfaces,
    AllSoftwarePatches,
    AllPolicies,
    Project(ProjectId),
    Loadout(LoadoutId),
    Scope(Scope),
}
