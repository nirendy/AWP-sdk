use crate::{diagnostics::error, estimate_tokens, rating};
use awp_core::*;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn all(
    snapshot: &mut WorkspaceSnapshot,
    references: &BTreeMap<PrincipleId, Attachment>,
    approved: &BTreeSet<AnyEntityId>,
) {
    let mut paths = BTreeSet::new();
    let mut compiled = Vec::new();
    let mut diagnostics = Vec::new();
    for skill in &snapshot.skills {
        let selected = snapshot
            .loadouts
            .iter()
            .filter(|l| l.skills.contains(&skill.id));
        for loadout in std::iter::once(None).chain(selected.map(|l| Some(&l.id))) {
            let Some(artifact) = variant(snapshot, skill, loadout, approved, |p| {
                references.get(&p.id)
            }) else {
                continue;
            };
            if !paths.insert(artifact.relative_path.clone()) {
                diagnostics.push(error(
                    &skill.span,
                    DiagnosticCode::DuplicateSymbol {
                        symbol: artifact.relative_path.clone(),
                    },
                ));
            }
            compiled.push(artifact);
        }
    }
    snapshot.compiled_skills = compiled;
    snapshot.diagnostics.extend(diagnostics);
}

pub fn compile_skill(
    snapshot: &WorkspaceSnapshot,
    skill: &SkillId,
    loadout: Option<&LoadoutId>,
) -> Option<CompiledSkill> {
    let skill = snapshot.skill(skill)?;
    let verified = snapshot
        .compiled_skills
        .iter()
        .find(|artifact| artifact.skill_id == skill.id && artifact.loadout_id.as_ref() == loadout);
    let approved = crate::check::approved(snapshot);
    variant(snapshot, skill, loadout, &approved, |principle| {
        let path = principle.reference.as_ref()?;
        let file = verified?
            .attachments
            .iter()
            .find(|file| file.span == principle.span && &file.path == path)
            .or_else(|| verified?.attachments.iter().find(|file| &file.path == path))?;
        if file.span != principle.span
            && snapshot
                .diagnostics_for_file(&principle.span.file)
                .any(|d| {
                    d.span == principle.span
                        && matches!(d.code, DiagnosticCode::MissingAttachment { .. })
                })
        {
            return None;
        }
        Some(file)
    })
}

fn variant<'a>(
    snapshot: &WorkspaceSnapshot,
    skill: &Skill,
    loadout: Option<&LoadoutId>,
    approved: &BTreeSet<AnyEntityId>,
    reference: impl Fn(&Principle) -> Option<&'a Attachment>,
) -> Option<CompiledSkill> {
    if snapshot.diagnostics.iter().any(|d| {
        matches!(d.code, DiagnosticCode::InvalidSkillKindField { .. }) && d.span == skill.span
    }) {
        return None;
    }
    let (prefix, principles, defaults, exclude) = if let Some(id) = loadout {
        let selection = snapshot
            .loadout(id)
            .filter(|l| l.skills.contains(&skill.id))?;
        (
            format!("{}/", kebab_slug(&selection.symbol)),
            snapshot.effective_principles_in_loadout(&skill.id, id),
            selection.use_bundles.as_slice(),
            selection.exclude.as_slice(),
        )
    } else {
        (
            String::new(),
            snapshot.effective_principles_for_skill(&skill.id),
            &[][..],
            &[][..],
        )
    };
    let mut omitted_not_approved = Vec::new();
    let mut included = Vec::new();
    let outcomes = outcomes(snapshot, skill, defaults, exclude);
    let name = kebab_slug(&skill.symbol);
    let description = match skill.description.as_deref() {
        Some(extra) if !extra.trim().is_empty() && extra != skill.trigger => {
            format!("{} {extra}", skill.trigger)
        }
        _ => skill.trigger.clone(),
    };
    let mut seen = BTreeSet::new();
    let mut attachments: Vec<_> = skill
        .attachments
        .iter()
        .filter(|file| {
            file.exists
                && file.sha256.is_some()
                && seen.insert((file.path.as_str(), file.sha256.as_deref()))
        })
        .collect();
    let direct = attachments.len();
    let mut rules = Vec::new();
    if matches!(
        skill.kind,
        SkillKind::Rule | SkillKind::Workflow | SkillKind::Router
    ) {
        for id in principles {
            if !approved.contains(&id.clone().into()) {
                omitted_not_approved.push(id);
                continue;
            }
            let principle = snapshot.principle(&id)?;
            included.push(principle);
            let file = reference(principle);
            if let Some(file) = file
                && seen.insert((file.path.as_str(), file.sha256.as_deref()))
            {
                attachments.push(file);
            }
            rules.push(rule(principle, file));
        }
    }
    let body = render(snapshot, skill, &rules, &outcomes, &attachments[..direct]);
    let body = body.trim_end_matches(['\r', '\n']);
    let trigger_tokens = estimate_tokens(&description);
    let body_tokens = estimate_tokens(body);
    let budget = TokenBudget {
        trigger_tokens,
        body_tokens,
        total_tokens: trigger_tokens + body_tokens,
    };
    let markdown = format!(
        "---\nname: {}\ndescription: {}\n---\n\n{body}\n",
        serde_json::json!(name),
        serde_json::json!(description),
    );
    Some(CompiledSkill {
        skill_id: skill.id.clone(),
        loadout_id: loadout.cloned(),
        relative_path: format!("{prefix}{name}/SKILL.md"),
        markdown,
        omitted_not_approved,
        budget,
        rating: rating::assess(snapshot, skill, &included, outcomes.len(), budget),
        attachments: attachments.into_iter().cloned().collect(),
    })
}

fn outcomes<'a>(
    snapshot: &'a WorkspaceSnapshot,
    skill: &'a Skill,
    defaults: &'a [BundleId],
    exclude: &[String],
) -> Vec<&'a Outcome> {
    let mut ids: BTreeSet<_> = skill.outcomes.iter().collect();
    for (roots, exclude) in [(defaults, exclude), (skill.use_bundles.as_slice(), &[])] {
        let mut pending: Vec<_> = roots.iter().collect();
        let mut visited = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if !exclude.iter().any(|excluded| excluded == id.as_str())
                && visited.insert(id)
                && let Some(bundle) = snapshot.bundle(id)
            {
                ids.extend(&bundle.outcomes);
                pending.extend(&bundle.bundles);
            }
        }
    }
    ids.into_iter()
        .filter_map(|id| snapshot.outcome(id))
        .collect()
}

fn render(
    snapshot: &WorkspaceSnapshot,
    skill: &Skill,
    rules: &[String],
    outcomes: &[&Outcome],
    attachments: &[&Attachment],
) -> String {
    let mut parts = Vec::new();
    if skill.kind == SkillKind::Prompt {
        return skill.body.clone().unwrap_or_default();
    }
    if !matches!(skill.kind, SkillKind::Reference | SkillKind::Template) {
        parts.push(format!("# {}", skill.title));
        if let Some(goal) = &skill.goal {
            parts.push(format!("**Goal:** {goal}"));
        }
    }
    if let Some(body) = &skill.body {
        parts.push(body.clone());
    }
    if !rules.is_empty() {
        parts.push(format!("## Principles\n\n{}", rules.join("\n")));
    }
    if skill.kind == SkillKind::Workflow && !skill.phases.is_empty() {
        parts.push("## Phases".into());
        let mut phases: Vec<_> = skill.phases.iter().collect();
        phases.sort_by_key(|phase| phase.order);
        for phase in phases {
            parts.push(format!(
                "### {}. {}\n\n{}",
                phase.order, phase.symbol, phase.instruction
            ));
            if let Some(exit) = &phase.exit_gate {
                parts.push(format!("**Exit:** {exit}"));
            }
        }
    }
    if skill.kind == SkillKind::Router && !skill.routes.is_empty() {
        let routes: Vec<_> = skill
            .routes
            .iter()
            .map(|route| {
                let verb = match route.action {
                    RouteAction::Invoke => "Invoke",
                    RouteAction::Consult => "Consult",
                    RouteAction::TellUser => "Tell user",
                };
                let target = snapshot
                    .skill(&route.target)
                    .map(|s| kebab_slug(&s.symbol))
                    .unwrap_or_else(|| route.target.to_string());
                format!("- {} → {verb} {target}", route.when)
            })
            .collect();
        parts.push(format!("## Routes\n\n{}", routes.join("\n")));
    }
    if !outcomes.is_empty() && !matches!(skill.kind, SkillKind::Reference | SkillKind::Template) {
        let checks: Vec<_> = outcomes
            .iter()
            .map(|outcome| {
                let evidence = match outcome.evidence {
                    EvidenceKind::CommandOutput => "command output",
                    EvidenceKind::Artifact => "artifact",
                    EvidenceKind::Diff => "diff",
                    EvidenceKind::Verdict => "verdict",
                    EvidenceKind::Measurement => "measurement",
                };
                format!("- {} ({evidence})", outcome.check)
            })
            .collect();
        parts.push(format!("## Outcome verification\n\n{}", checks.join("\n")));
    }
    if !skill.escalations.is_empty() {
        parts.push(format!(
            "## Escalation\n\n- {}",
            skill.escalations.join("\n- ")
        ));
    }
    if !skill.notes.is_empty() {
        parts.push("## Notes".into());
        for note in &skill.notes {
            parts.push(format!("### {}\n\n{}", note.title, note.lines.join("\n")));
        }
    }
    let files: Vec<_> = attachments
        .iter()
        .map(|file| format!("- {}", link(&file.path)))
        .collect();
    if !files.is_empty() {
        parts.push(format!("## Attachments\n\n{}", files.join("\n")));
    }
    parts.join("\n\n")
}

fn rule(principle: &Principle, file: Option<&Attachment>) -> String {
    let mut line = format!("- {}", principle.rule);
    if let Some(preferred) = &principle.prefers {
        line.push_str(&format!(" Prefer {preferred}"));
        if principle.frame == FramingMode::Balanced
            && let Some(other) = &principle.over
        {
            line.push_str(&format!(" over {other}"));
        }
        line.push('.');
    } else if principle.frame == FramingMode::Balanced
        && let Some(other) = &principle.over
    {
        line.push_str(&format!(" Avoid {other}."));
    }
    if let Some(file) = file {
        line.push(' ');
        line.push_str(&link(&file.path));
    }
    line
}

fn link(path: &str) -> String {
    let label = path.replace('[', "\\[").replace(']', "\\]");
    let href = path
        .replace(' ', "%20")
        .replace('(', "%28")
        .replace(')', "%29");
    format!("[{label}]({href})")
}
