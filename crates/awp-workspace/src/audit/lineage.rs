use super::*;
use std::collections::VecDeque;

pub(super) fn weak(premise: &Premise) -> bool {
    premise
        .confidence
        .is_some_and(|value| value < MIN_STRONG_CONFIDENCE_PERCENT)
        || premise.status == PremiseStatus::Experimental
}

impl Audit<'_> {
    pub(super) fn lineage(&mut self) {
        self.cycles();
        let s = self.snapshot;
        for v in &s.visions {
            if v.status == PremiseStatus::Accepted {
                self.support(&Subject::at(v.id.clone(), &v.span), &v.symbol);
            }
        }
        for p in &s.principles {
            if p.status == PremiseStatus::Accepted {
                let subject = Subject::at(p.id.clone(), &p.span);
                self.support(&subject, &p.symbol);
                if p.priority >= Some(4) {
                    self.confidence(&subject, &p.symbol, &[]);
                }
            }
        }
        for d in &s.decisions {
            if d.status.approval_group() == ApprovalGroup::Retired {
                continue;
            }
            let subject = Subject::at(d.id.clone(), &d.span);
            self.support(&subject, &d.symbol);
            for tenet in &d.tensions {
                if self.status(tenet) == Some(PremiseStatus::Accepted) {
                    self.trace(
                        subject.finding(
                            Conflict,
                            Info,
                            format!("{} records a tension with {tenet}", d.symbol),
                            "The decision lists a tension with a tenet still in force.",
                            "Revisit the tradeoff when the decision changes.",
                        ),
                        vec![d.id.clone().into(), tenet.clone()],
                    );
                }
            }
            for diag in s.diagnostics_for_file(&d.span.file) {
                if d.span.contains_byte(diag.span.start_byte)
                    && matches!(
                        diag.code,
                        DiagnosticCode::UnresolvedSymbol { .. }
                            | DiagnosticCode::WrongSymbolKind { .. }
                    )
                {
                    self.findings
                        .push(Subject::at(d.id.clone(), &diag.span).finding(
                            Lineage,
                            Error,
                            awp_lang::diagnostic_message(&diag.code),
                            "The decision cites a missing or withdrawn item.",
                            "Replace the citation with a current, approved reference.",
                        ));
                }
            }
            if d.status == DecisionStatus::Accepted && d.priority >= Some(4) {
                self.confidence(&subject, &d.symbol, &[]);
            }
        }
        for g in &s.guards {
            if g.status != PremiseStatus::Accepted {
                continue;
            }
            let subject = Subject::at(g.id.clone(), &g.span);
            self.support(&subject, &g.symbol);
            if g.priority >= Some(4) {
                self.confidence(&subject, &g.symbol, &[]);
            }
            let linked = |id: &AnyEntityId| matches!(id, AnyEntityId::Outcome(id) if s.outcome(id).is_some());
            if g.check
                .as_deref()
                .is_none_or(|check| check.trim().is_empty())
                && !g.serves_tenets.iter().any(linked)
                && !s.references.iter().any(|r| {
                    r.span.file == g.span.file
                        && g.span.contains_byte(r.span.start_byte)
                        && linked(&r.symbol_id)
                })
            {
                self.findings.push(subject.finding(
                    Policy,
                    Warning,
                    "Accepted guard has no check or linked outcome",
                    "There is no evidence that the guard prevents the stated failure.",
                    "Specify a check that demonstrates the guard works.",
                ));
            }
        }
    }

    fn support(&mut self, subject: &Subject, name: &str) {
        let Some(root) = &subject.id else { return };
        if self.approved.contains(root) {
            return;
        }
        let broken: Vec<_> = self
            .index
            .uses(root)
            .iter()
            .filter(|edge| {
                matches!(
                    edge.kind,
                    RelationKind::From
                        | RelationKind::FromPrinciple
                        | RelationKind::FromVision
                        | RelationKind::DecisionServes
                        | RelationKind::Serves
                )
            })
            .filter(|edge| {
                matches!(
                    edge.to,
                    AnyEntityId::Premise(_) | AnyEntityId::Principle(_) | AnyEntityId::Vision(_)
                )
            })
            .filter(|edge| self.status(&edge.to) != Some(PremiseStatus::Accepted))
            .map(|edge| edge.to.clone())
            .collect();
        for id in broken {
            self.citation(subject, Lineage, name, &id);
        }
    }

    pub(super) fn citation(
        &mut self,
        subject: &Subject,
        category: AuditCategory,
        name: &str,
        id: &AnyEntityId,
    ) {
        if self.approved.contains(id) {
            return;
        }
        let problems = self.support_problems(id, &[], &self.approved, |ancestor| {
            match self.status(ancestor) {
                Some(PremiseStatus::Accepted) => None,
                Some(status) => Some(format!(
                    "{ancestor} has status {}.",
                    format!("{status:?}").to_lowercase()
                )),
                None => Some(format!("{ancestor} cannot be resolved.")),
            }
        });
        let (path, reason) = problems.into_iter().next().unwrap_or_else(|| {
            (
                vec![id.clone()],
                "The tenet has no approved grounding.".into(),
            )
        });
        self.trace(
            subject.finding(
                category,
                Error,
                format!("{name} cites an unapproved tenet {id}"),
                reason,
                "Replace the citation or review and approve the tenet and its support.",
            ),
            subject.id.iter().cloned().chain(path).collect(),
        );
    }

    pub(super) fn confidence(&mut self, subject: &Subject, name: &str, tenets: &[AnyEntityId]) {
        let Some(root) = &subject.id else { return };
        let problems = self.support_problems(root, tenets, &self.strong, |id| {
            let AnyEntityId::Premise(key) = id else {
                return None;
            };
            let p = self.snapshot.premise(key).filter(|p| weak(p))?;
            if p.status == PremiseStatus::Experimental {
                Some(format!("{key} is experimental."))
            } else {
                Some(format!("{key} has a confidence of {}%.", p.confidence?))
            }
        });
        for (path, reason) in problems {
            self.trace(
                subject.finding(
                    Lineage,
                    Warning,
                    format!("{name} relies on weak evidence"),
                    reason,
                    "Verify the premise or provide independent, stronger support.",
                ),
                path,
            );
        }
    }

    fn support_problems(
        &self,
        root: &AnyEntityId,
        tenets: &[AnyEntityId],
        sufficient: &BTreeSet<AnyEntityId>,
        problem: impl Fn(&AnyEntityId) -> Option<String>,
    ) -> Vec<(Vec<AnyEntityId>, String)> {
        let mut problems = Vec::new();
        let mut queue = VecDeque::from([root]);
        let mut parents = BTreeMap::new();
        while let Some(id) = queue.pop_front() {
            if sufficient.contains(id) {
                continue;
            }
            if let Some(reason) = problem(id) {
                let mut path = vec![id.clone()];
                let mut current = id;
                while let Some(&parent) = parents.get(current) {
                    current = parent;
                    path.push(current.clone());
                }
                path.reverse();
                problems.push((path, reason));
                continue;
            }
            let links = self
                .index
                .uses(id)
                .iter()
                .filter(|edge| !matches!(edge.from, AnyEntityId::Policy(_)))
                .filter(|edge| {
                    matches!(
                        edge.kind,
                        RelationKind::From
                            | RelationKind::FromPrinciple
                            | RelationKind::FromVision
                            | RelationKind::DecisionServes
                            | RelationKind::DecisionUpstream
                            | RelationKind::Serves
                    )
                })
                .map(|edge| &edge.to);
            let citations = tenets.iter().filter(|_| id == root);
            for next in links.chain(citations) {
                if next != root && !parents.contains_key(next) {
                    parents.insert(next, id);
                    queue.push_back(next);
                }
            }
        }
        problems
    }

    fn cycles(&mut self) {
        let s = self.snapshot;
        let mut graph = BTreeMap::new();
        for p in &s.principles {
            if p.status.approval_group() != ApprovalGroup::Retired {
                let links: Vec<AnyEntityId> = p
                    .from_principles
                    .iter()
                    .cloned()
                    .map(Into::into)
                    .chain(p.from_visions.iter().cloned().map(Into::into))
                    .collect();
                graph.insert(AnyEntityId::from(p.id.clone()), (&p.span, links));
            }
        }
        for v in &s.visions {
            if v.status.approval_group() != ApprovalGroup::Retired {
                let links = s.vision_parents.get(&v.id).cloned().unwrap_or_default();
                graph.insert(v.id.clone().into(), (&v.span, links));
            }
        }
        let mut visited = BTreeSet::new();
        let mut active = BTreeMap::new();
        for root in graph.keys() {
            let mut pending = vec![(root, false)];
            let mut path = Vec::new();
            while let Some((id, leaving)) = pending.pop() {
                if leaving {
                    path.pop();
                    active.remove(id);
                    continue;
                }
                let Some((span, links)) = graph.get(id) else {
                    continue;
                };
                if let Some(&start) = active.get(id) {
                    let mut cycle: Vec<AnyEntityId> = path[start..].to_vec();
                    cycle.push(id.clone());
                    let grounded = cycle.iter().all(|member| self.approved.contains(member));
                    let (severity, why, action) = if grounded {
                        (
                            Info,
                            "Independent support grounds this cycle.",
                            "Keep the independent support current.",
                        )
                    } else {
                        (
                            Error,
                            "The cycle lacks approved independent support.",
                            "Break the cycle or provide independent evidence.",
                        )
                    };
                    self.trace(
                        Subject::at(id.clone(), span).finding(
                            Lineage,
                            severity,
                            "Circular tenet derivation",
                            why,
                            action,
                        ),
                        cycle,
                    );
                } else if visited.insert(id) {
                    active.insert(id, path.len());
                    path.push(id.clone());
                    pending.push((id, true));
                    pending.extend(links.iter().map(|parent| (parent, false)));
                }
            }
        }
    }
}
