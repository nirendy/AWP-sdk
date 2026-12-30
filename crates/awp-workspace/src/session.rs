use awp_core::{NavigationTarget, ProjectId};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SessionPage {
    Section { section: String },
    Target(NavigationTarget),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceSession {
    pub open_tabs: Vec<SessionPage>,
    pub preview_tabs: BTreeSet<usize>,
    pub active_tab: Option<usize>,
    pub split_tab: Option<usize>,
    pub split_ratio: f32,
    pub folded_keys: BTreeSet<String>,
    pub pinned_projects: Vec<ProjectId>,
    pub collections: BTreeMap<String, Vec<ProjectId>>,
    pub saved_views: BTreeMap<String, NavigationTarget>,
}

impl Default for WorkspaceSession {
    fn default() -> Self {
        Self {
            open_tabs: Vec::new(),
            preview_tabs: BTreeSet::new(),
            active_tab: None,
            split_tab: None,
            split_ratio: 0.5,
            folded_keys: BTreeSet::new(),
            pinned_projects: Vec::new(),
            collections: BTreeMap::new(),
            saved_views: BTreeMap::new(),
        }
    }
}

impl WorkspaceSession {
    pub fn key(workspace: &Path) -> std::io::Result<String> {
        let path = workspace
            .canonicalize()
            .or_else(|_| std::path::absolute(workspace))?;
        Ok(crate::load::digest(path.as_os_str().as_encoded_bytes()))
    }

    pub fn decode(bytes: &[u8]) -> serde_json::Result<Self> {
        let mut session: Self = serde_json::from_slice(bytes)?;
        let valid = |index: &usize| *index < session.open_tabs.len();
        session.active_tab = session
            .active_tab
            .filter(valid)
            .or_else(|| (!session.open_tabs.is_empty()).then_some(0));
        session.split_tab = session
            .split_tab
            .filter(valid)
            .filter(|&i| Some(i) != session.active_tab);
        session.split_ratio = session.split_ratio.clamp(0.1, 0.9);
        Ok(session)
    }
    pub fn encode(&self) -> serde_json::Result<Vec<u8>> {
        serde_json::to_vec(self)
    }
}
