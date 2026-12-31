use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet, VecDeque};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceSnapshot {
    #[serde(default)]
    pub policies: Vec<PolicyProjection>,
    #[serde(default)]
    pub output_targets: Vec<OutputTarget>,
    #[serde(default)]
    pub surfaces: Vec<InstructionSurface>,
    #[serde(default)]
    pub overlap_rulings: Vec<OverlapRuling>,
    #[serde(default)]
    pub software_patches: Vec<SoftwarePatch>,
    #[serde(default)]
    pub harnesses: Vec<HarnessRecord>,
    #[serde(default)]
    pub delivery_observations: Vec<DeliveryObservation>,
    #[serde(default)]
    pub direct_premises: std::collections::BTreeMap<PrincipleId, Vec<PremiseId>>,
    #[serde(default)]
    pub vision_parents: std::collections::BTreeMap<VisionId, Vec<AnyEntityId>>,
    #[serde(default)]
    pub visions: Vec<Vision>,
    #[serde(default)]
    pub decisions: Vec<Decision>,
    #[serde(default)]
    pub catalog_add_ons: Vec<CatalogAddOn>,
    #[serde(default)]
    pub patch_series: Vec<PatchSeriesRecord>,
    #[serde(default)]
    pub add_on_contracts: Vec<AddOnContract>,
    #[serde(default)]
    pub add_on_interactions: Vec<AddOnInteraction>,
    #[serde(default)]
    pub skill_coverage: Vec<SkillCoverageRecord>,
    #[serde(default)]
    pub budgets: Vec<BudgetRegistry>,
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
    lookup!(
        software_patch,
        software_patches,
        SoftwarePatchId,
        SoftwarePatch
    );
    lookup!(policy, policies, PolicyId, PolicyProjection);
    lookup!(harness, harnesses, str, HarnessRecord);
    lookup!(vision, visions, VisionId, Vision);
    lookup!(decision, decisions, DecisionId, Decision);
    lookup!(catalog_add_on, catalog_add_ons, str, CatalogAddOn);
    lookup!(add_on_contract, add_on_contracts, str, AddOnContract);
    lookup!(
        add_on_interaction,
        add_on_interactions,
        str,
        AddOnInteraction
    );
    pub fn decision_named(&self, module: &ModuleId, name: &str) -> Option<&Decision> {
        let mut matches = self
            .decisions
            .iter()
            .filter(|item| item.id.as_str() == name || item.symbol == name);
        let first = matches.next()?;
        if matches.next().is_none() {
            return Some(first);
        }
        self.decisions
            .iter()
            .find(|item| &item.module == module && item.symbol == name)
    }
    pub fn budget_for_file(&self, file: &FileId) -> Option<&BudgetRegistry> {
        self.budgets.iter().find(|item| &item.file == file)
    }
    pub fn patch_series_for_file(&self, file: &FileId) -> Option<&PatchSeriesRecord> {
        self.patch_series
            .iter()
            .find(|item| &item.index_file == file)
    }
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

    pub fn loadout_skills<'a>(
        &'a self,
        roots: impl IntoIterator<Item = &'a Loadout>,
    ) -> Vec<(&'a Loadout, &'a SkillId)> {
        self.composed_skills(roots, &[])
    }

    fn composed_skills<'a>(
        &'a self,
        roots: impl IntoIterator<Item = &'a Loadout>,
        exclude: &'a [String],
    ) -> Vec<(&'a Loadout, &'a SkillId)> {
        let outer: BTreeSet<&str> = exclude.iter().map(String::as_str).collect();
        let mut pending: VecDeque<_> = roots
            .into_iter()
            .map(|loadout| (loadout, outer.clone()))
            .collect();
        let mut visited = HashSet::new();
        let mut seen = HashSet::new();
        let mut skills = Vec::new();
        while let Some((loadout, mut excluded)) = pending.pop_front() {
            if excluded.contains(loadout.id.as_str()) {
                continue;
            }
            excluded.extend(loadout.exclude.iter().map(String::as_str));
            if !visited.insert((&loadout.id, excluded.clone())) {
                continue;
            }
            for id in &loadout.skills {
                if !excluded.contains(id.as_str()) && seen.insert(id) {
                    skills.push((loadout, id));
                }
            }
            let nested = loadout.nested_loadouts.iter();
            pending.extend(
                nested
                    .filter_map(|id| self.loadout(id))
                    .map(|nested| (nested, excluded.clone())),
            );
        }
        skills
    }

    pub fn profile_tokens(&self, profile: &Profile) -> usize {
        let roots = profile.loadouts.iter().filter_map(|id| self.loadout(id));
        self.composed_skills(roots, &profile.exclude)
            .into_iter()
            .filter_map(|(_, id)| self.compiled_skill(id))
            .map(|skill| skill.budget.trigger_tokens)
            .sum()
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
