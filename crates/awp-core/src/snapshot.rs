use crate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceSnapshot {
    pub root_path: Option<String>,
    pub files: Vec<SourceFile>,
    pub premises: Vec<Premise>,
    pub principles: Vec<Principle>,
    pub outcomes: Vec<Outcome>,
    pub bundles: Vec<Bundle>,
    pub terms: Vec<Term>,
    pub guards: Vec<Guard>,
    pub skills: Vec<Skill>,
    pub workflows: Vec<Workflow>,
    pub loadouts: Vec<Loadout>,
    pub profiles: Vec<Profile>,
    pub overlays: Vec<Overlay>,
    #[serde(default)]
    pub projects: Vec<Project>,
    #[serde(default)]
    pub advisers: Vec<Adviser>,
    #[serde(default)]
    pub documents: Vec<RuleDocument>,
    #[serde(default)]
    pub remote_sources: Vec<RemoteSourceStatus>,
    pub diagnostics: Vec<Diagnostic>,
    pub compiled_skills: Vec<CompiledSkill>,
    pub falsifications: Vec<FalsificationReport>,
    pub symbols: Vec<SymbolInfo>,
    pub references: Vec<SymbolReference>,
    pub stats: WorkspaceStats,
}

macro_rules! lookup {
    ($method:ident, $field:ident, $id:ty, $record:ty) => {
        pub fn $method(&self, id: &$id) -> Option<&$record> {
            self.$field.iter().find(|entry| &entry.id == id)
        }
    };
}

impl WorkspaceSnapshot {
    lookup!(file, files, FileId, SourceFile);
    lookup!(premise, premises, PremiseId, Premise);
    lookup!(principle, principles, PrincipleId, Principle);
    lookup!(outcome, outcomes, OutcomeId, Outcome);
    lookup!(bundle, bundles, BundleId, Bundle);
    lookup!(term, terms, TermId, Term);
    lookup!(guard, guards, GuardId, Guard);
    lookup!(skill, skills, SkillId, Skill);
    lookup!(workflow, workflows, WorkflowId, Workflow);
    lookup!(loadout, loadouts, LoadoutId, Loadout);
    lookup!(profile, profiles, ProfileId, Profile);
    lookup!(overlay, overlays, OverlayId, Overlay);
    lookup!(project, projects, ProjectId, Project);
    lookup!(adviser, advisers, AdviserId, Adviser);
    lookup!(document, documents, FileId, RuleDocument);
    lookup!(symbol, symbols, AnyEntityId, SymbolInfo);

    pub fn symbols_in_scope(&self, scope: &Scope) -> impl Iterator<Item = &SymbolInfo> {
        self.symbols.iter().filter(move |info| &info.scope == scope)
    }

    pub fn file_path(&self, id: &FileId) -> Option<&str> {
        self.file(id).map(|file| file.path.as_str())
    }

    pub fn compiled_skill(&self, id: &SkillId) -> Option<&CompiledSkill> {
        self.compiled_skills
            .iter()
            .filter(|skill| &skill.skill_id == id)
            .min_by_key(|skill| skill.loadout_id.is_some())
    }

    pub fn compiled_skill_in_loadout(
        &self,
        id: &SkillId,
        loadout: &LoadoutId,
    ) -> Option<&CompiledSkill> {
        self.compiled_skills
            .iter()
            .find(|skill| &skill.skill_id == id && skill.loadout_id.as_ref() == Some(loadout))
    }

    pub fn falsification_for(&self, id: &PremiseId) -> Option<&FalsificationReport> {
        self.falsifications
            .iter()
            .find(|report| &report.premise_id == id)
    }

    pub fn diagnostics_for_file(&self, id: &FileId) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics
            .iter()
            .filter(move |item| &item.span.file == id)
    }

    pub fn references_for(&self, id: &AnyEntityId) -> impl Iterator<Item = &SymbolReference> {
        self.references
            .iter()
            .filter(move |item| &item.symbol_id == id)
    }
}
