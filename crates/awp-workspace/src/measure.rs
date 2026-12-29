use awp_core::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeasureReport {
    pub skills: Vec<SkillMeasure>,
    pub profiles: Vec<ProfileMeasure>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillMeasure {
    pub skill_id: SkillId,
    pub budget: TokenBudget,
    pub grade: RatingGrade,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileMeasure {
    pub profile_id: ProfileId,
    pub always_on_tokens: usize,
    pub limit_tokens: Option<usize>,
}

pub fn measure(snapshot: &WorkspaceSnapshot) -> MeasureReport {
    let skills: Vec<_> = snapshot
        .skills
        .iter()
        .filter_map(|skill| snapshot.compiled_skill(&skill.id))
        .map(|compiled| SkillMeasure {
            skill_id: compiled.skill_id.clone(),
            budget: compiled.budget,
            grade: compiled.rating.grade,
        })
        .collect();
    let triggers: BTreeMap<_, _> = skills
        .iter()
        .map(|skill| (&skill.skill_id, skill.budget.trigger_tokens))
        .collect();
    let profiles = snapshot
        .profiles
        .iter()
        .map(|profile| {
            let included: BTreeMap<_, _> = profile
                .loadouts
                .iter()
                .filter_map(|id| snapshot.loadout(id))
                .flat_map(|loadout| &loadout.skills)
                .filter_map(|id| triggers.get_key_value(id))
                .collect();
            ProfileMeasure {
                profile_id: profile.id.clone(),
                always_on_tokens: included.values().copied().sum(),
                limit_tokens: profile.always_on_budget,
            }
        })
        .collect();
    MeasureReport { skills, profiles }
}
