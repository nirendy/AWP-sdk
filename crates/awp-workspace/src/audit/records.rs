use super::*;

impl Audit<'_> {
    pub(super) fn review(
        &mut self,
        subject: &Subject,
        name: &str,
        group: ApprovalGroup,
        date: Option<&str>,
        trigger: Option<&str>,
    ) {
        if group == ApprovalGroup::Retired {
            return;
        }
        if let Some(date) = date {
            if !valid_review_date(date) {
                self.findings.push(subject.finding(
                    Staleness,
                    Warning,
                    format!("{name} has an invalid review_by date {date:?}"),
                    "The review deadline cannot be checked.",
                    "Set review_by to a valid date in YYYY-MM-DD format.",
                ));
            } else if is_review_overdue(date, self.today) {
                self.findings.push(subject.finding(
                    Staleness,
                    Warning,
                    format!("{name} was due for review on {date}"),
                    "The review date has passed.",
                    "Review the evidence and update the status or review date.",
                ));
            }
        } else if group == ApprovalGroup::WaitingForRuling
            && trigger.is_none_or(|s| s.trim().is_empty())
        {
            self.findings.push(subject.finding(
                Staleness,
                Warning,
                format!("{name} has no review date or trigger"),
                "A pending item could remain undecided indefinitely.",
                "Set review_by or define when to revisit this item.",
            ));
        }
    }

    fn used(&self, id: &AnyEntityId) -> bool {
        let s = self.snapshot;
        self.policy_uses.contains(id)
            || self.index.used_by(id).iter().any(|edge| {
                if matches!(
                    edge.kind,
                    RelationKind::Drops | RelationKind::Tensions | RelationKind::DecisionTensions
                ) || matches!(edge.from, AnyEntityId::Policy(_))
                {
                    return false;
                }
                let group = match &edge.from {
                    AnyEntityId::Decision(id) => s.decision(id).map(|d| d.status.approval_group()),
                    AnyEntityId::Guard(id) => s.guard(id).map(|g| g.status.approval_group()),
                    AnyEntityId::SoftwarePatch(id) => {
                        s.software_patch(id).map(|p| p.status.approval_group())
                    }
                    id => self.status(id).map(PremiseStatus::approval_group),
                };
                group != Some(ApprovalGroup::Retired)
            })
    }

    pub(super) fn records(&mut self, mounted: &BTreeSet<String>) {
        let s = self.snapshot;
        macro_rules! review {
            ($items:ident, $trigger:ident) => {
                for item in &s.$items {
                    self.review(
                        &Subject::at(item.id.clone(), &item.span),
                        &item.symbol,
                        item.status.approval_group(),
                        item.review_by.as_deref(),
                        item.$trigger.as_deref(),
                    );
                }
            };
        }
        review!(premises, review_when);
        review!(visions, review_when);
        review!(principles, review_when);
        review!(guards, review_when);
        review!(decisions, review_trigger);
        for patch in &s.software_patches {
            let subject = Subject {
                id: Some(patch.id.clone().into()),
                span: patch.span.clone(),
                ..Subject::default()
            };
            let group = patch.status.approval_group();
            self.review(
                &subject,
                &patch.name,
                group,
                patch.review_by.as_deref(),
                patch.until.as_deref(),
            );
            if group != ApprovalGroup::Retired
                && let Some(bug) = patch.bug_premise.as_ref().and_then(|id| s.premise(id))
                && bug.status.approval_group() == ApprovalGroup::Retired
            {
                self.trace(subject.finding(
                    Staleness, Warning, "Software patch is ready for retirement review",
                    format!("The linked bug premise {} has status {:?}.", bug.id, bug.status),
                    "Verify the original failure without the patch and retire it if the fix holds.",
                ), vec![patch.id.clone().into(), bug.id.clone().into()]);
            }
        }
        for p in &s.premises {
            let id = p.id.clone().into();
            if p.status == PremiseStatus::Accepted && !self.used(&id) {
                self.findings.push(Subject::at(id, &p.span).finding(
                    Orphan,
                    Warning,
                    "Accepted premise has no downstream references",
                    "No active item relies on this premise.",
                    "Link the premise to its dependents or review whether it is still needed.",
                ));
            }
        }
        for p in &s.principles {
            let id = p.id.clone().into();
            if p.status == PremiseStatus::Accepted && !self.used(&id) {
                self.findings.push(Subject::at(id, &p.span).finding(
                    Orphan,
                    Warning,
                    "Accepted principle has no direct consumers",
                    "No active item uses this principle.",
                    "Connect it to a consumer or review whether it is still needed.",
                ));
            }
        }
        for term in &s.terms {
            if self
                .index
                .glossary_usages(&term.id)
                .is_none_or(|uses| *uses == GlossaryUsages::default())
            {
                self.findings
                    .push(Subject::at(term.id.clone(), &term.span).finding(
                        Orphan,
                        Info,
                        "Glossary term has no usages",
                        "No workspace text or reference uses this term.",
                        "Use the term where relevant or remove the unused entry.",
                    ));
            }
        }
        for overlay in &s.overlays {
            let id = overlay.target.clone().into();
            let asset = s.catalog_add_ons.iter().find(|a| a.span == overlay.span);
            let missing = s.skill(&overlay.target).is_none() && asset.is_none();
            let available = mounted.contains(overlay.target.as_str())
                || mounted.contains(overlay.id.as_str())
                || asset.is_some_and(|a| mounted.contains(&a.id));
            if missing || !available {
                let issue = if missing { "a missing" } else { "an unmounted" };
                self.trace(
                    Subject::at(overlay.id.clone(), &overlay.span).finding(
                        Orphan,
                        Warning,
                        format!("Overlay targets {issue} skill"),
                        format!("The target {} is unavailable to receivers.", overlay.target),
                        "Mount the target skill or update the overlay target.",
                    ),
                    vec![overlay.id.clone().into(), id],
                );
            }
        }
        for symbol in &s.symbols {
            if let AnyEntityId::Overlay(id) = &symbol.id
                && s.overlay(id).is_none()
            {
                self.findings.push(
                    Subject {
                        id: Some(symbol.id.clone()),
                        span: symbol.span.clone(),
                        ..Subject::default()
                    }
                    .finding(
                        Orphan,
                        Error,
                        "Overlay target could not be resolved",
                        "The overlay cannot compile to a skill.",
                        "Set compiles_to to an existing skill.",
                    ),
                );
            }
        }
    }
}
