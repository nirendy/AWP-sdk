use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type GlossaryTermId = TermId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelationKind {
    CompilesTo,
    DecisionServes,
    DecisionTensions,
    DecisionUpstream,
    Drops,
    From,
    FromPrinciple,
    FromVision,
    Includes,
    Proves,
    Routes,
    Serves,
    Tensions,
    Uses,
    BugPremise,
    Binds,
    Related,
    Imports,
    Glossary,
    BelongsTo,
    Extends,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RelationEdge {
    pub from: AnyEntityId,
    pub kind: RelationKind,
    pub to: AnyEntityId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlossaryUsage {
    pub source: Option<AnyEntityId>,
    pub span: Span,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlossaryUsages {
    pub explicit_links: Vec<GlossaryUsage>,
    pub preferred_mentions: Vec<GlossaryUsage>,
    pub avoided_hits: Vec<GlossaryUsage>,
    pub unclear_matches: Vec<GlossaryUsage>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RelationIndex {
    pub uses: BTreeMap<AnyEntityId, Vec<RelationEdge>>,
    pub used_by: BTreeMap<AnyEntityId, Vec<RelationEdge>>,
    pub glossary: BTreeMap<GlossaryTermId, GlossaryUsages>,
}

impl RelationIndex {
    pub fn uses(&self, id: &AnyEntityId) -> &[RelationEdge] {
        self.uses.get(id).map_or(&[], Vec::as_slice)
    }
    pub fn used_by(&self, id: &AnyEntityId) -> &[RelationEdge] {
        self.used_by.get(id).map_or(&[], Vec::as_slice)
    }
    pub fn glossary_usages(&self, id: &GlossaryTermId) -> Option<&GlossaryUsages> {
        self.glossary.get(id)
    }
}
