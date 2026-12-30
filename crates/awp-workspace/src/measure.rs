use awp_core::*;
use serde::{Deserialize, Serialize};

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
    #[serde(default)]
    pub add_ons: Vec<String>,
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
    let profiles = snapshot
        .profiles
        .iter()
        .map(|profile| ProfileMeasure {
            profile_id: profile.id.clone(),
            add_ons: profile.add_ons.clone(),
            always_on_tokens: snapshot.profile_tokens(profile),
            limit_tokens: profile.always_on_budget,
        })
        .collect();
    MeasureReport { skills, profiles }
}
