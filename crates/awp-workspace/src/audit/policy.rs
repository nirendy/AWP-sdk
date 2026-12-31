use super::*;

pub(super) fn rule_subject(
    s: &WorkspaceSnapshot,
    policy: &PolicyProjection,
    rule: &PolicyRule,
) -> Subject {
    let span = crate::position::policy_rule_span(s, policy, rule);
    Subject {
        rule_id: Some(rule.id.clone()),
        id: Some(policy.id.clone().into()),
        span,
    }
}

fn tenet(
    s: &WorkspaceSnapshot,
    policy: &PolicyProjection,
    name: &str,
) -> Result<AnyEntityId, String> {
    let name = name.trim();
    let (module, local) = name
        .split_once('#')
        .or_else(|| name.rsplit_once('.'))
        .map_or((None, name), |(m, n)| (Some(m), n));
    let (kind, symbol) = local
        .split_once(':')
        .map_or((None, local), |(k, n)| (Some(k), n));
    let slug = kebab_slug(symbol);
    let mut candidates = BTreeSet::new();
    let mut consider = |id: AnyEntityId, label: &str| {
        let Some((source, key)) = id.as_str().split_once('#') else {
            return;
        };
        if module.is_none_or(|m| m == source)
            && kind.is_none_or(|k| k == id.kind().as_str())
            && (key.split_once(':').is_some_and(|(_, n)| n == slug) || kebab_slug(label) == slug)
        {
            candidates.insert(id);
        }
    };
    for info in &s.symbols {
        if matches!(
            info.kind,
            SymbolKind::Premise | SymbolKind::Principle | SymbolKind::Vision
        ) {
            consider(info.id.clone(), &info.symbol);
        }
    }
    if s.symbols.is_empty() {
        for p in &s.premises {
            consider(p.id.clone().into(), &p.symbol);
        }
        for p in &s.principles {
            consider(p.id.clone().into(), &p.symbol);
        }
        for v in &s.visions {
            consider(v.id.clone().into(), &v.symbol);
        }
    }
    if candidates.len() > 1 && module.is_none() {
        let source = |file| crate::ingest::source_module(&s.remote_sources, file);
        let owner = source(&policy.file);
        let local = |id: &AnyEntityId| {
            s.symbol(id)
                .and_then(|i| i.span.as_ref())
                .is_some_and(|span| source(&span.file) == owner)
        };
        if candidates.iter().any(local) {
            candidates.retain(local);
        }
        if let Some((module, _)) = policy.id.as_str().split_once('#') {
            let same_module = |id: &AnyEntityId| {
                id.as_str()
                    .split_once('#')
                    .is_some_and(|(m, _)| m == module)
            };
            if candidates.iter().any(same_module) {
                candidates.retain(same_module);
            }
        }
    }
    match candidates.len() {
        0 => Err("No matching premise, principle or vision was found.".into()),
        1 => Ok(candidates.pop_first().unwrap()),
        _ => {
            let names = candidates
                .iter()
                .map(AnyEntityId::as_str)
                .collect::<Vec<_>>();
            Err(format!(
                "Ambiguous citation. Candidates: {}",
                names.join(", ")
            ))
        }
    }
}

impl Audit<'_> {
    pub(super) fn policies(&mut self) {
        let s = self.snapshot;
        for diag in &s.diagnostics {
            if crate::policy_run::is_pack_problem(s, diag) {
                let detail = match &diag.code {
                    DiagnosticCode::SyntaxError { detail } => detail.clone(),
                    code => awp_lang::diagnostic_message(code),
                };
                let category = if detail == crate::ingest::INVALID_RULE_ID {
                    Conflict
                } else {
                    Policy
                };
                self.findings.push(
                    Subject {
                        rule_id: None,
                        id: None,
                        span: Some(diag.span.clone()),
                    }
                    .finding(
                        category,
                        Error,
                        detail,
                        "The policy cannot be fully verified.",
                        "Correct the policy file and give each rule a unique ID.",
                    ),
                );
            }
        }
        for policy in &s.policies {
            for rule in &policy.rules {
                let subject = rule_subject(s, policy, rule);
                let name = &rule.id;
                if rule.status.approval_group() == ApprovalGroup::Retired {
                    continue;
                }
                self.review(
                    &subject,
                    name,
                    rule.status.approval_group(),
                    rule.review_by.as_deref(),
                    None,
                );
                if rule.tenets.is_empty() {
                    self.findings.push(subject.finding(
                        Policy,
                        Warning,
                        format!("Rule {name} cites no tenets"),
                        "The rule has no stated justification.",
                        "Link the rule to the approved tenets it enforces.",
                    ));
                }
                let owner = crate::position::declaring_policy(s, policy, rule);
                let mut resolved = Vec::new();
                for citation in &rule.tenets {
                    match tenet(s, owner, citation) {
                        Ok(id) => {
                            self.citation(&subject, Policy, name, &id);
                            self.policy_uses.insert(id.clone());
                            resolved.push(id);
                        }
                        Err(reason) => self.findings.push(subject.finding(
                            Policy,
                            Error,
                            format!("Rule {name} cannot resolve tenet {citation:?}"),
                            reason,
                            "Use a canonical premise, principle or vision ID.",
                        )),
                    }
                }
                if rule.enforcement == PolicyEnforcement::Required {
                    let changed = rule.overrides.iter().map(|change| &change.by);
                    let sources: BTreeSet<_> = changed.chain([&policy.id, &owner.id]).collect();
                    let mut cases = s
                        .policies
                        .iter()
                        .filter(|known| sources.contains(&known.id))
                        .flat_map(|known| &known.test_cases)
                        .filter(|case| case.rule_id == *name)
                        .peekable();
                    let missing = if cases.peek().is_none() {
                        Some("no test cases")
                    } else if !cases.any(|case| case.expected_outcome == PolicyOutcome::Violation) {
                        Some("no violation test case")
                    } else {
                        None
                    };
                    if let Some(gap) = missing {
                        self.findings.push(subject.finding(
                            Policy,
                            Warning,
                            format!("Required rule {name} has {gap}"),
                            "The checker could pass without enforcing this rule.",
                            "Add a case for this rule that demonstrates a violation.",
                        ));
                    }
                    if rule.status == PremiseStatus::Accepted {
                        self.confidence(&subject, name, &resolved);
                    }
                }
            }
        }
    }
}
