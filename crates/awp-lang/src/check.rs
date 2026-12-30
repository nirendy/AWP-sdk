use crate::{
    AttachmentResolver,
    diagnostics::{error, syntax},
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
        {
            snapshot.diagnostics.push(error(
                &info.span,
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
        skill_fields(
            skill.kind,
            &skill.span,
            |field| match field {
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
            },
            &mut snapshot.diagnostics,
        );
    }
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
    let mut verify = |path: &str, span: &Span| {
        let digest = files
            .get(&span.file)
            .filter(|_| safe_path(path))
            .and_then(|owner| resolver.resolve(owner, path));
        if digest.is_none() {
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

pub(crate) fn validate(snapshot: &mut WorkspaceSnapshot) {
    let diagnostics = &mut snapshot.diagnostics;
    for premise in &snapshot.premises {
        if premise
            .when_false
            .as_ref()
            .is_none_or(|s| s.trim().is_empty())
        {
            let mut diagnostic = error(
                &premise.span,
                DiagnosticCode::MissingFalsifier {
                    symbol: premise.symbol.clone(),
                },
            );
            diagnostic.severity = DiagnosticSeverity::Warning;
            diagnostics.push(diagnostic);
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
    for skill in &mut snapshot.skills {
        skill.phases.sort_by_key(|phase| phase.order);
        check_order(
            skill.phases.iter().map(|p| (p.order, &p.symbol, &p.span)),
            diagnostics,
        );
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

pub(crate) fn budgets(snapshot: &mut WorkspaceSnapshot) {
    for profile in &snapshot.profiles {
        let Some(limit_tokens) = profile.always_on_budget else {
            continue;
        };
        let mut included = BTreeSet::new();
        let actual_tokens = snapshot
            .compiled_skills
            .iter()
            .filter(|compiled| {
                compiled
                    .loadout_id
                    .as_ref()
                    .is_some_and(|id| profile.loadouts.contains(id))
                    && included.insert(&compiled.skill_id)
            })
            .map(|compiled| compiled.budget.trigger_tokens)
            .sum();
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
