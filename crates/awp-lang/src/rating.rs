use crate::compile_skill;
use awp_core::*;

pub fn rate_skill(snapshot: &WorkspaceSnapshot, skill: &SkillId) -> Option<SkillRating> {
    compile_skill(snapshot, skill, None).map(|compiled| compiled.rating)
}

pub(crate) fn assess(
    snapshot: &WorkspaceSnapshot,
    skill: &Skill,
    principles: &[&Principle],
    outcomes: usize,
    budget: TokenBudget,
) -> SkillRating {
    use RatingReason::*;
    let mut score = 100u8;
    let mut reasons = Vec::new();
    if skill.trigger.trim().is_empty() {
        score -= 35;
        reasons.push(MissingTrigger);
    } else if budget.trigger_tokens > 128 {
        score -= 15;
        reasons.push(ExcessiveCeremony);
    } else {
        reasons.push(HasClearTrigger);
    }
    if matches!(skill.kind, SkillKind::Rule | SkillKind::Workflow) {
        if outcomes == 0 {
            score -= 25;
            reasons.push(MissingOutcomeGates);
        } else {
            reasons.push(HasOutcomeGates { count: outcomes });
        }
    }
    if matches!(
        skill.kind,
        SkillKind::Prompt | SkillKind::Reference | SkillKind::Template
    ) {
        if skill
            .body
            .as_deref()
            .is_none_or(|body| body.trim().is_empty())
        {
            score -= 45;
            reasons.push(MissingVerbatimBody);
        } else {
            reasons.push(HasVerbatimBody);
        }
    }
    let limit = match skill.kind {
        SkillKind::Prompt => {
            if budget.body_tokens > 0 && budget.body_tokens <= 256 {
                reasons.push(ConcisePrompt);
            }
            256
        }
        SkillKind::Rule => {
            let grounded = principles
                .iter()
                .filter(|p| {
                    let known = |id: &PremiseId| snapshot.premise(id).is_some();
                    !p.from.is_empty()
                        && match p.grounding {
                            GroundingMode::All => p.from.iter().all(known),
                            GroundingMode::Any => p.from.iter().any(known),
                        }
                })
                .count();
            if grounded > 0 {
                reasons.push(GroundedPrinciples { count: grounded });
            }
            if grounded == 0 || grounded < principles.len() {
                score -= if grounded == 0 { 35 } else { 15 };
                reasons.push(UngroundedPrincipleCount {
                    count: principles.len() - grounded,
                });
            }
            512
        }
        SkillKind::Workflow => {
            let total = skill.phases.len();
            if total == 0 {
                score -= 40;
                reasons.push(MissingPhases);
            } else {
                if skill.phases.windows(2).all(|w| w[0].order < w[1].order) {
                    reasons.push(OrderedPhases { count: total });
                } else {
                    score -= 15;
                }
                let covered = skill
                    .phases
                    .iter()
                    .filter(|phase| {
                        phase
                            .exit_gate
                            .as_ref()
                            .is_some_and(|gate| !gate.trim().is_empty())
                    })
                    .count();
                if covered < total {
                    score -= 20;
                }
                reasons.push(PhasesWithExitGates { covered, total });
            }
            2048
        }
        SkillKind::Router => {
            if skill.routes.is_empty() {
                score -= 45;
                reasons.push(MissingRoutes);
            } else {
                reasons.push(TypedRoutes {
                    count: skill.routes.len(),
                });
            }
            512
        }
        SkillKind::Reference | SkillKind::Template => {
            let total = skill.attachments.len();
            let verified = skill
                .attachments
                .iter()
                .filter(|a| a.exists && a.sha256.is_some())
                .count();
            if verified > 0 {
                reasons.push(VerifiedAttachments { verified, total });
            }
            if verified < total {
                score = score.saturating_sub(30);
                reasons.push(MissingAttachments {
                    count: total - verified,
                });
            }
            usize::MAX
        }
    };
    if budget.body_tokens > limit {
        score = score.saturating_sub(20);
        reasons.push(HighBodyTokens {
            tokens: budget.body_tokens,
        });
    }
    let grade = match score {
        90.. => RatingGrade::A,
        75.. => RatingGrade::B,
        60.. => RatingGrade::C,
        _ => RatingGrade::D,
    };
    SkillRating {
        skill_id: skill.id.clone(),
        grade,
        score,
        reasons,
    }
}
