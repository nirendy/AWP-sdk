use crate::{
    Bundle, BundleId, Loadout, LoadoutId, LoadoutMatrixRow, PrincipleCoverage, PrincipleId, Skill,
    SkillId, WorkspaceSnapshot,
};
use std::collections::{HashMap, HashSet};

impl WorkspaceSnapshot {
    pub fn loadout_matrix(&self, loadout_id: &LoadoutId) -> Vec<LoadoutMatrixRow> {
        let Some(loadout) = self.loadout(loadout_id) else {
            return Vec::new();
        };
        let bundles = self.bundle_index();
        let defaults = Coverage::defaults(&bundles, loadout);
        let columns: Vec<_> = loadout
            .skills
            .iter()
            .filter_map(|id| self.skill(id))
            .map(|skill| (&skill.id, defaults.clone().with_skill(&bundles, skill)))
            .collect();

        self.principles
            .iter()
            .map(|principle| LoadoutMatrixRow {
                principle_id: principle.id.clone(),
                skill_states: columns
                    .iter()
                    .map(|&(id, ref coverage)| (id.clone(), coverage.state(&principle.id)))
                    .collect(),
            })
            .collect()
    }

    pub fn effective_principles_for_skill(&self, skill_id: &SkillId) -> Vec<PrincipleId> {
        self.effective_principles(skill_id, None)
    }

    pub fn effective_principles_in_loadout(
        &self,
        skill_id: &SkillId,
        loadout_id: &LoadoutId,
    ) -> Vec<PrincipleId> {
        let Some(loadout) = self
            .loadout(loadout_id)
            .filter(|item| item.skills.contains(skill_id))
        else {
            return Vec::new();
        };
        self.effective_principles(skill_id, Some(loadout))
    }

    fn effective_principles(
        &self,
        skill_id: &SkillId,
        loadout: Option<&Loadout>,
    ) -> Vec<PrincipleId> {
        let Some(skill) = self.skill(skill_id) else {
            return Vec::new();
        };
        let bundles = self.bundle_index();
        let coverage = loadout
            .map(|item| Coverage::defaults(&bundles, item))
            .unwrap_or_default()
            .with_skill(&bundles, skill);

        self.principles
            .iter()
            .filter(|principle| {
                matches!(
                    coverage.state(&principle.id),
                    PrincipleCoverage::Bundle | PrincipleCoverage::Direct
                )
            })
            .map(|principle| principle.id.clone())
            .collect()
    }

    fn bundle_index(&self) -> BundleIndex<'_> {
        self.bundles
            .iter()
            .map(|bundle| (&bundle.id, bundle))
            .collect()
    }
}

type BundleIndex<'a> = HashMap<&'a BundleId, &'a Bundle>;

#[derive(Clone, Default)]
struct Coverage<'a> {
    states: HashMap<&'a PrincipleId, PrincipleCoverage>,
}

impl<'a> Coverage<'a> {
    fn defaults(bundles: &BundleIndex<'a>, loadout: &'a Loadout) -> Self {
        let mut coverage = Self::default();
        coverage.include(
            bundles,
            &loadout.use_bundles,
            &loadout.use_principles,
            &loadout.exclude,
        );
        coverage
    }

    fn with_skill(mut self, bundles: &BundleIndex<'a>, skill: &'a Skill) -> Self {
        self.include(bundles, &skill.use_bundles, &skill.use_principles, &[]);
        self.states.extend(
            skill
                .drop_principles
                .iter()
                .map(|id| (id, PrincipleCoverage::Excluded)),
        );
        self
    }

    fn state(&self, id: &PrincipleId) -> PrincipleCoverage {
        self.states
            .get(id)
            .copied()
            .unwrap_or(PrincipleCoverage::None)
    }

    fn include(
        &mut self,
        bundles: &BundleIndex<'a>,
        roots: &'a [BundleId],
        direct: &'a [PrincipleId],
        exclude: &[String],
    ) {
        let is_kept = |id: &str| !exclude.iter().any(|excluded| excluded == id);
        let mut pending: Vec<_> = roots.iter().collect();
        let mut visited = HashSet::new();
        while let Some(id) = pending.pop() {
            if is_kept(id.as_str())
                && visited.insert(id)
                && let Some(bundle) = bundles.get(id)
            {
                pending.extend(&bundle.bundles);
                for principle in bundle.principles.iter().filter(|id| is_kept(id.as_str())) {
                    self.states
                        .entry(principle)
                        .or_insert(PrincipleCoverage::Bundle);
                }
            }
        }
        self.states
            .extend(direct.iter().map(|id| (id, PrincipleCoverage::Direct)));
    }
}
