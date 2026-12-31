use crate::{
    AttachmentResolver,
    diagnostics::{error, syntax, warning},
    graph::dependencies,
};
use awp_core::*;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn imports(
    snapshot: &mut WorkspaceSnapshot,
    symbols: &BTreeMap<AnyEntityId, SymbolInfo>,
) {
    for (owner, target) in dependencies(snapshot) {
        if !symbols.contains_key(&target)
            && let Some(info) = symbols.get(&owner)
            && let Some(span) = &info.span
        {
            snapshot.diagnostics.push(error(
                span,
                DiagnosticCode::UnresolvedSymbol {
                    symbol: target.to_string(),
                },
            ));
        }
    }
    let imported: BTreeSet<_> = snapshot
        .files
        .iter()
        .filter(|file| !file.path.ends_with(".awp"))
        .map(|file| &file.id)
        .collect();
    for skill in &snapshot.skills {
        if imported.contains(&skill.span.file) {
            continue;
        }
        resolved_fields(skill, &mut snapshot.diagnostics);
    }
}

pub(crate) fn inherited_fields(snapshot: &mut WorkspaceSnapshot) {
    for skill in snapshot.skills.iter().filter(|item| item.extends.is_some()) {
        resolved_fields(skill, &mut snapshot.diagnostics);
    }
}

fn resolved_fields(skill: &Skill, diagnostics: &mut Vec<Diagnostic>) {
    let present = |field: &str| match field {
        "trigger" => !skill.trigger.trim().is_empty(),
        "body" => skill.body.as_ref().is_some_and(|s| !s.trim().is_empty()),
        "phase" => !skill.phases.is_empty(),
        "route" => !skill.routes.is_empty(),
        "goal" => skill.goal.is_some(),
        "use" => !skill.use_principles.is_empty() || !skill.use_bundles.is_empty(),
        "drop" => !skill.drop_principles.is_empty(),
        "prove" => !skill.outcomes.is_empty(),
        "attach" => !skill.attachments.is_empty(),
        "escalate" => !skill.escalations.is_empty(),
        "note" => !skill.notes.is_empty(),
        _ => unreachable!(),
    };
    skill_fields(skill.kind, &skill.span, present, diagnostics);
}

pub(crate) fn skill_fields(
    kind: SkillKind,
    span: &Span,
    present: impl Fn(&str) -> bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut invalid = |field: &str| {
        diagnostics.push(error(
            span,
            DiagnosticCode::InvalidSkillKindField {
                kind,
                field: field.into(),
            },
        ));
    };
    if !present("trigger") {
        invalid("trigger");
    }
    if matches!(
        kind,
        SkillKind::Prompt | SkillKind::Reference | SkillKind::Template
    ) && !present("body")
    {
        invalid("body");
    }
    if present("phase") != (kind == SkillKind::Workflow) {
        invalid("phase");
    }
    if present("route") != (kind == SkillKind::Router) {
        invalid("route");
    }
    if kind == SkillKind::Prompt {
        for field in ["goal", "use", "drop", "prove", "attach", "escalate", "note"] {
            if present(field) {
                invalid(field);
            }
        }
    }
}

fn safe_path(path: &str) -> bool {
    !path.trim().is_empty()
        && !path.contains(['\\', ':', '\0'])
        && path.split('/').all(|part| {
            !matches!(part, "" | "." | "..")
                && !["SKILL.md", "graph.json", ".awp-manifest.json"]
                    .iter()
                    .any(|name| part.eq_ignore_ascii_case(name))
        })
}

pub(crate) fn companions(
    snapshot: &mut WorkspaceSnapshot,
    resolver: &dyn AttachmentResolver,
) -> BTreeMap<PrincipleId, Attachment> {
    let diagnostics = &mut snapshot.diagnostics;
    let files: BTreeMap<_, _> = snapshot.files.iter().map(|file| (&file.id, file)).collect();
    let mut missing = BTreeSet::new();
    let mut verify = |path: &str, span: &Span| {
        let digest = files
            .get(&span.file)
            .filter(|_| safe_path(path))
            .and_then(|owner| resolver.resolve(owner, path));
        if digest.is_none() && missing.insert((path.to_owned(), span.start_byte, span.file.clone()))
        {
            diagnostics.push(error(
                span,
                DiagnosticCode::MissingAttachment { path: path.into() },
            ));
        }
        digest
    };
    let mut references = BTreeMap::new();
    for principle in &snapshot.principles {
        if let Some(path) = &principle.reference
            && let Some(digest) = verify(path, &principle.span)
        {
            references.insert(
                principle.id.clone(),
                Attachment {
                    path: path.clone(),
                    sha256: Some(digest),
                    exists: true,
                    span: principle.span.clone(),
                },
            );
        }
    }
    for skill in &mut snapshot.skills {
        for attachment in &mut skill.attachments {
            attachment.sha256 = verify(&attachment.path, &attachment.span);
            attachment.exists = attachment.sha256.is_some();
        }
    }
    references
}

fn parents(snapshot: &WorkspaceSnapshot, p: &Principle) -> Vec<AnyEntityId> {
    let premises = snapshot.direct_premises.get(&p.id).unwrap_or(&p.from);
    premises
        .iter()
        .cloned()
        .map(AnyEntityId::from)
        .chain(p.from_visions.iter().cloned().map(Into::into))
        .chain(p.from_principles.iter().cloned().map(Into::into))
        .collect()
}

pub fn approved(snapshot: &WorkspaceSnapshot) -> BTreeSet<AnyEntityId> {
    approved_with(snapshot, |_| true)
}

pub fn approved_with(
    snapshot: &WorkspaceSnapshot,
    include: impl Fn(&Premise) -> bool,
) -> BTreeSet<AnyEntityId> {
    let mut approved: BTreeSet<AnyEntityId> = snapshot
        .premises
        .iter()
        .filter(|p| p.status.approval_group() == ApprovalGroup::InForce && include(p))
        .map(|p| p.id.clone().into())
        .collect();
    let unresolved = |span: &Span| {
        snapshot.diagnostics_for_file(&span.file).any(|d| {
            span.contains_byte(d.span.start_byte)
                && matches!(
                    d.code,
                    DiagnosticCode::UnresolvedSymbol { .. }
                        | DiagnosticCode::WrongSymbolKind { .. }
                )
        })
    };
    let mut pending = Vec::new();
    for v in &snapshot.visions {
        if v.status.approval_group() == ApprovalGroup::InForce && !unresolved(&v.span) {
            let parents = snapshot
                .vision_parents
                .get(&v.id)
                .cloned()
                .unwrap_or_default();
            pending.push((AnyEntityId::from(v.id.clone()), GroundingMode::All, parents));
        }
    }
    for p in &snapshot.principles {
        if p.status.approval_group() != ApprovalGroup::InForce {
            continue;
        }
        let parents = parents(snapshot, p);
        if parents.is_empty() {
            if p.standalone && !unresolved(&p.span) {
                approved.insert(p.id.clone().into());
            }
        } else if p.grounding == GroundingMode::Any || !unresolved(&p.span) {
            pending.push((p.id.clone().into(), p.grounding, parents));
        }
    }
    loop {
        let before = approved.len();
        pending.retain(|(id, mode, parents)| {
            let supported = match mode {
                GroundingMode::All => parents.iter().all(|parent| approved.contains(parent)),
                GroundingMode::Any => parents.iter().any(|parent| approved.contains(parent)),
            };
            if supported {
                approved.insert(id.clone());
            }
            !supported
        });
        if approved.len() == before {
            return approved;
        }
    }
}

pub(crate) fn validate(snapshot: &mut WorkspaceSnapshot, approved: &BTreeSet<AnyEntityId>) {
    let mut diagnostics = Vec::new();
    let mut review = |span: &Span, date: &Option<String>| {
        if let Some(date) = date
            && !valid_review_date(date)
        {
            diagnostics.push(warning(
                span,
                DiagnosticCode::SyntaxError {
                    detail: format!(
                        "Invalid review_by {date:?}. Expected a date in YYYY-MM-DD format."
                    ),
                },
            ));
        }
    };
    for item in &snapshot.decisions {
        review(&item.span, &item.review_by);
    }
    for item in &snapshot.premises {
        review(&item.span, &item.review_by);
    }
    for item in &snapshot.visions {
        review(&item.span, &item.review_by);
    }
    for item in &snapshot.principles {
        review(&item.span, &item.review_by);
    }
    for item in &snapshot.guards {
        review(&item.span, &item.review_by);
    }
    for item in &snapshot.software_patches {
        if let Some(span) = &item.span {
            review(span, &item.review_by);
        }
    }
    let mut status = |span: &Span, symbol: &str, status| {
        if status == PremiseStatus::Unspecified {
            diagnostics.push(warning(
                span,
                DiagnosticCode::UnspecifiedStatus {
                    symbol: symbol.into(),
                },
            ));
        }
    };
    for v in &snapshot.visions {
        status(&v.span, &v.symbol, v.status);
    }
    for p in &snapshot.principles {
        status(&p.span, &p.symbol, p.status);
    }
    for p in &snapshot.premises {
        status(&p.span, &p.symbol, p.status);
    }
    let mut support = |span: &Span, symbol: &str, parents: &[AnyEntityId]| {
        let missing: Vec<_> = parents
            .iter()
            .filter(|id| !approved.contains(*id))
            .map(ToString::to_string)
            .collect();
        if !missing.is_empty() {
            diagnostics.push(warning(
                span,
                DiagnosticCode::UnapprovedGrounding {
                    symbol: symbol.into(),
                    parents: missing,
                },
            ));
        }
    };
    for v in &snapshot.visions {
        if v.status.approval_group() == ApprovalGroup::InForce
            && let Some(parents) = snapshot.vision_parents.get(&v.id)
        {
            support(&v.span, &v.symbol, parents);
        }
    }
    for p in &snapshot.principles {
        if p.status.approval_group() == ApprovalGroup::InForce
            && !approved.contains(&p.id.clone().into())
        {
            support(&p.span, &p.symbol, &parents(snapshot, p));
        }
    }
    snapshot.diagnostics.extend(diagnostics);
    let diagnostics = &mut snapshot.diagnostics;
    for premise in &snapshot.premises {
        if premise
            .when_false
            .as_ref()
            .is_none_or(|s| s.trim().is_empty())
        {
            diagnostics.push(warning(
                &premise.span,
                DiagnosticCode::MissingFalsifier {
                    symbol: premise.symbol.clone(),
                },
            ));
        }
    }
    let known: BTreeSet<_> = snapshot.premises.iter().map(|p| &p.id).collect();
    let mut grounded = BTreeSet::new();
    loop {
        let before = grounded.len();
        for p in &snapshot.principles {
            if p.standalone
                || p.from.iter().any(|id| known.contains(id))
                || p.from_visions
                    .iter()
                    .any(|id| snapshot.visions.iter().any(|v| &v.id == id))
                || p.from_principles.iter().any(|id| grounded.contains(id))
            {
                grounded.insert(&p.id);
            }
        }
        if grounded.len() == before {
            break;
        }
    }
    for principle in &snapshot.principles {
        if !grounded.contains(&principle.id) {
            diagnostics.push(error(
                &principle.span,
                DiagnosticCode::UngroundedPrinciple {
                    symbol: principle.symbol.clone(),
                },
            ));
        }
    }
    let bundles = snapshot
        .bundles
        .iter()
        .map(|b| (&b.id, (b.symbol.as_str(), &b.span, b.bundles.as_slice())))
        .collect();
    diagnostics.extend(cycles(bundles));
    let mut repeated = Vec::new();
    for skill in &mut snapshot.skills {
        skill.phases.sort_by_key(|phase| phase.order);
        check_order(
            skill.phases.iter().map(|p| (p.order, &p.symbol, &p.span)),
            &mut repeated,
        );
    }
    for diagnostic in repeated {
        if !diagnostics.contains(&diagnostic) {
            diagnostics.push(diagnostic);
        }
    }
    for flow in &mut snapshot.workflows {
        flow.steps.sort_by_key(|step| step.order);
        check_order(
            flow.steps.iter().map(|s| (s.order, &s.symbol, &s.span)),
            diagnostics,
        );
        let steps = flow
            .steps
            .iter()
            .map(|s| (&s.symbol, (s.symbol.as_str(), &s.span, s.next.as_slice())))
            .collect();
        diagnostics.extend(cycles(steps));
    }
}

fn check_order<'a>(
    ordered: impl Iterator<Item = (usize, &'a String, &'a Span)>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut symbols = BTreeSet::new();
    let mut previous = None;
    for (order, symbol, span) in ordered {
        if !symbols.insert(symbol) {
            diagnostics.push(error(
                span,
                DiagnosticCode::DuplicateSymbol {
                    symbol: symbol.clone(),
                },
            ));
        }
        if previous == Some(order) {
            diagnostics.push(syntax(span, format!("Repeated order {order}")));
        }
        previous = Some(order);
    }
}

type Adjacency<'a, K> = BTreeMap<&'a K, (&'a str, &'a Span, &'a [K])>;

fn cycles<K: Ord>(graph: Adjacency<'_, K>) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut complete = BTreeSet::new();
    let mut active = BTreeMap::new();
    let mut path = Vec::new();
    for &root in graph.keys() {
        let mut pending = vec![(root, false)];
        while let Some((node, exiting)) = pending.pop() {
            if exiting {
                active.remove(node);
                path.pop();
                complete.insert(node);
                continue;
            }
            if complete.contains(node) {
                continue;
            }
            let Some(&(symbol, span, next)) = graph.get(node) else {
                continue;
            };
            if let Some(&start) = active.get(node) {
                let mut symbols: Vec<String> = path[start..].to_vec();
                symbols.push(symbol.to_string());
                diagnostics.push(error(span, DiagnosticCode::CycleDetected { symbols }));
                continue;
            }
            active.insert(node, path.len());
            path.push(symbol.to_string());
            pending.push((node, true));
            pending.extend(next.iter().rev().map(|id| (id, false)));
        }
    }
    diagnostics
}

pub(crate) fn outputs(snapshot: &mut WorkspaceSnapshot) {
    for output in &snapshot.compiled_skills {
        if output.loadout_id.is_none()
            && !output.omitted_not_approved.is_empty()
            && output.omitted_not_approved.len()
                == snapshot
                    .effective_principles_for_skill(&output.skill_id)
                    .len()
            && let Some(skill) = snapshot.skill(&output.skill_id)
        {
            snapshot.diagnostics.push(warning(
                &skill.span,
                DiagnosticCode::NoApprovedRules {
                    symbol: skill.symbol.clone(),
                },
            ));
        }
    }
    for profile in &snapshot.profiles {
        let Some(limit_tokens) = profile.always_on_budget else {
            continue;
        };
        let actual_tokens = snapshot.profile_tokens(profile);
        if actual_tokens > limit_tokens {
            snapshot.diagnostics.push(error(
                &profile.span,
                DiagnosticCode::BudgetExceeded {
                    profile_id: profile.id.clone(),
                    actual_tokens,
                    limit_tokens,
                },
            ));
        }
    }
}
