use super::*;
use crate::resolve_delivery;

fn receiver_id(receiver: &DeliveryReceiver) -> Option<AnyEntityId> {
    Some(match receiver {
        DeliveryReceiver::Profile(id) => id.clone().into(),
        DeliveryReceiver::Project(id) => id.clone().into(),
        DeliveryReceiver::Adviser(id) => id.clone().into(),
        DeliveryReceiver::Loadout(id) => id.clone().into(),
        DeliveryReceiver::Harness(_) => return None,
    })
}

fn kind(s: &WorkspaceSnapshot, item: &DeliveryItem) -> &'static str {
    match item.kind {
        DeliveryKind::Instruction => "instruction",
        DeliveryKind::Skill => "skill",
        DeliveryKind::Guard => "guard",
        DeliveryKind::Policy => "policy",
        DeliveryKind::Overlay => "overlay",
        DeliveryKind::Patch => "patch",
        DeliveryKind::IndependentRole => "independent_role",
        DeliveryKind::AddOn => match s.catalog_add_on(&item.id).map(|a| a.kind) {
            Some(AddOnKind::Hook) => "hook",
            Some(AddOnKind::Mcp) => "mcp",
            Some(AddOnKind::Subagent) => "subagent",
            Some(AddOnKind::Skill) => "skill",
            _ => "add_on",
        },
    }
}

fn supports(h: &HarnessRecord, kind: &str) -> bool {
    let mut declared = h.supported_kinds.iter().flatten();
    declared.any(|k| k == kind || kind == "guard" && k == "hook")
}

fn received(mut finding: AuditFinding, report: &DeliveryReport) -> AuditFinding {
    finding.receiver = Some(report.receiver.id().to_owned());
    finding.harness = report.harness.clone();
    finding
}

fn as_declared(rule: &PolicyRule) -> PolicyRule {
    PolicyRule {
        origin: None,
        overrides: Vec::new(),
        resolved_tenets: Vec::new(),
        ..rule.clone()
    }
}

struct Comparison<'a> {
    snapshot: &'a WorkspaceSnapshot,
    rules: BTreeMap<String, (&'a PolicyProjection, &'a PolicyRule)>,
    guards: BTreeMap<&'a str, &'a Guard>,
}

impl Audit<'_> {
    pub(super) fn delivery(&mut self) -> BTreeSet<String> {
        let mut mounted = BTreeSet::new();
        let s = self.snapshot;
        let comparison = Comparison {
            snapshot: s,
            rules: s
                .policies
                .iter()
                .flat_map(|p| {
                    p.rules
                        .iter()
                        .map(move |r| (format!("{}/{}", p.id, r.id), (p, r)))
                })
                .collect(),
            guards: s.guards.iter().map(|g| (g.id.as_str(), g)).collect(),
        };
        for diag in &s.diagnostics {
            if let DiagnosticCode::DuplicateSymbol { symbol } = &diag.code
                && let Some(file) = s.file(&diag.span.file)
                && (!file.path.ends_with(".awp")
                    || file
                        .content
                        .get(..diag.span.start_byte)
                        .and_then(|before| before.split_whitespace().next_back())
                        == Some("guard"))
                && let Some(guard) = s.guards.iter().find(|g| g.symbol == *symbol)
            {
                self.findings
                    .push(Subject::at(guard.id.clone(), &diag.span).finding(
                        Conflict,
                        Error,
                        format!("Duplicate guard {symbol}"),
                        "The second definition cannot be selected unambiguously.",
                        "Remove the duplicate or give it a distinct name.",
                    ));
            }
        }
        let mut standalone = Vec::new();
        for receiver in s.delivery_receivers() {
            let id = receiver_id(&receiver);
            let subject = Subject {
                span: id.as_ref().and_then(|id| s.symbol(id)?.span.clone()),
                id,
                ..Subject::default()
            };
            let harnesses: Vec<_> = s
                .harnesses
                .iter()
                .filter(|h| match &receiver {
                    DeliveryReceiver::Profile(id) => s
                        .profile(id)
                        .is_some_and(|p| p.harnesses.is_empty() || p.harnesses.contains(&h.id)),
                    DeliveryReceiver::Harness(id) => *id == h.id,
                    _ => true,
                })
                .collect();
            let mut reports = Vec::new();
            let mut resolve = |h: Option<&HarnessRecord>| match resolve_delivery(
                s,
                &receiver,
                h.map(|h| h.id.as_str()),
            ) {
                Ok(report) => Some(report),
                Err(err) => {
                    let mut finding = subject.finding(
                        Harness,
                        Error,
                        format!("Cannot resolve delivery for {}", receiver.id()),
                        err.to_string(),
                        "Correct the receiver bindings or conflicting delivery observations.",
                    );
                    finding.receiver = Some(receiver.id().to_owned());
                    finding.harness = h.map(|h| h.id.clone());
                    self.findings.push(finding);
                    None
                }
            };
            let fallback = if harnesses.is_empty() {
                resolve(None)
            } else {
                None
            };
            for h in harnesses {
                if let Some(report) = resolve(Some(h)) {
                    reports.push((h, report));
                }
            }
            for report in reports.iter().map(|(_, r)| r).chain(&fallback) {
                mounted.extend(
                    report
                        .items
                        .iter()
                        .filter(|item| {
                            matches!(
                                item.kind,
                                DeliveryKind::Skill | DeliveryKind::Overlay | DeliveryKind::AddOn
                            )
                        })
                        .map(|item| item.id.clone()),
                );
                comparison.receipts(report, &mut self.findings);
                comparison.conflicts(report, &mut self.findings);
            }
            if matches!(receiver, DeliveryReceiver::Harness(_)) {
                standalone.extend(reports);
            } else {
                comparison.harnesses(&reports, &mut self.findings);
            }
        }
        comparison.harnesses(&standalone, &mut self.findings);
        mounted
    }
}

impl Comparison<'_> {
    fn conflicts(&self, report: &DeliveryReport, findings: &mut Vec<AuditFinding>) {
        let mut rules = BTreeMap::new();
        let mut guards = BTreeMap::new();
        for item in &report.items {
            let (subject, other, same) = match item.kind {
                DeliveryKind::Policy => {
                    let Some(&(policy, rule)) = self.rules.get(&item.id) else {
                        continue;
                    };
                    let Some((previous, original)) = rules.insert(&rule.id, (policy, rule)) else {
                        continue;
                    };
                    let same = as_declared(rule) == as_declared(original);
                    let origin = |policy, rule| {
                        &crate::position::declaring_policy(self.snapshot, policy, rule).id
                    };
                    if same && origin(policy, rule) == origin(previous, original) {
                        continue;
                    }
                    (
                        policy::rule_subject(self.snapshot, policy, rule),
                        format!("{}/{}", previous.id, original.id),
                        same,
                    )
                }
                DeliveryKind::Guard => {
                    let Some(&guard) = self.guards.get(item.id.as_str()) else {
                        continue;
                    };
                    let Some(previous) = guards.insert(kebab_slug(&guard.symbol), guard) else {
                        continue;
                    };
                    let same = guard.mode == previous.mode
                        && guard.serves == previous.serves
                        && guard.tensions == previous.tensions
                        && guard.tensions_tenets == previous.tensions_tenets
                        && guard.check == previous.check
                        && guard.runs_at == previous.runs_at
                        && guard.prevents == previous.prevents
                        && guard.serves_tenets == previous.serves_tenets
                        && guard.baseline == previous.baseline;
                    (
                        Subject::at(guard.id.clone(), &guard.span),
                        previous.id.to_string(),
                        same,
                    )
                }
                _ => continue,
            };
            let (issue, severity) = if same {
                ("Duplicate", Warning)
            } else {
                ("Conflicting", Error)
            };
            findings.push(received(
                subject.finding(
                    Conflict,
                    severity,
                    format!("{issue} definitions in {other} and {}", item.id),
                    format!(
                        "Both definitions reach {} under the same local ID.",
                        report.receiver.id()
                    ),
                    "Share one definition or give these checks distinct IDs.",
                ),
                report,
            ));
        }
    }

    fn subject(&self, item: &DeliveryItem) -> Subject {
        if let Some((policy, rule)) = self.rules.get(&item.id) {
            return policy::rule_subject(self.snapshot, policy, rule);
        }
        Subject {
            id: self
                .snapshot
                .symbols
                .iter()
                .find(|i| i.id.as_str() == item.id)
                .map(|i| i.id.clone()),
            span: item.span.clone(),
            ..Subject::default()
        }
    }

    fn receipts(&self, report: &DeliveryReport, findings: &mut Vec<AuditFinding>) {
        let harness = report
            .harness
            .as_deref()
            .and_then(|id| self.snapshot.harness(id));
        let mut emit = |finding| findings.push(received(finding, report));
        if let Some(limit) = report.owned_budget
            && report.owned_tokens > limit
        {
            let id = receiver_id(&report.receiver);
            let span = id
                .as_ref()
                .and_then(|id| self.snapshot.symbol(id)?.span.clone());
            emit(
                Subject {
                    id,
                    span,
                    ..Subject::default()
                }
                .finding(
                    Harness,
                    Warning,
                    "Delivery exceeds the owned token budget",
                    format!(
                        "At least {} owned tokens exceed the limit of {limit}.",
                        report.owned_tokens
                    ),
                    "Move optional context to on-demand content or reduce the loadout.",
                ),
            );
        }
        for item in &report.items {
            if !item.has_difference() && item.loaded_state != LoadedState::NotLoaded {
                continue;
            }
            let subject = self.subject(item);
            let key = &item.id;
            if item.exceeds_limit
                && let (Some(chars), Some(limit)) =
                    (item.file_chars, harness.and_then(|h| h.file_char_limit))
            {
                emit(subject.finding(
                    Harness,
                    Warning,
                    format!("{key} exceeds the file limit"),
                    format!("The file has {chars} characters. The limit is {limit}."),
                    "Split the content or shorten the delivered file.",
                ));
            }
            let issue = match item.status {
                DeliveryStatus::Missing => Some((
                    "missing",
                    "The installation receipt reports the item as absent.",
                )),
                DeliveryStatus::Drifted => {
                    Some(("drifted", "The installed revision differs from the source."))
                }
                _ => None,
            };
            if let Some((state, why)) = issue {
                emit(subject.finding(
                    Harness,
                    Warning,
                    format!("{key} is {state}"),
                    why,
                    "Check the installation receipt and reinstall the current item.",
                ));
            }
            if item.loaded_state == LoadedState::NotLoaded {
                emit(subject.finding(
                    Harness,
                    Warning,
                    format!("{key} is not loaded"),
                    "The receiver did not load this item.",
                    "Check the harness configuration and loading instructions.",
                ));
            }
        }
    }

    fn harnesses(
        &self,
        reports: &[(&HarnessRecord, DeliveryReport)],
        findings: &mut Vec<AuditFinding>,
    ) {
        if reports.len() < 2 {
            return;
        }
        let mut items = BTreeMap::new();
        for (h, report) in reports {
            for item in &report.items {
                if item.kind == DeliveryKind::IndependentRole
                    || (item.kind == DeliveryKind::Instruction
                        && h.instruction_files
                            .iter()
                            .flatten()
                            .any(|file| *file == item.id))
                {
                    continue;
                }
                items.entry(&item.id).or_insert(item);
            }
        }
        for (h, report) in reports {
            let present: BTreeSet<_> = report.items.iter().map(|i| &i.id).collect();
            let mut gaps = BTreeMap::<_, Vec<_>>::new();
            let mut emit = |finding| findings.push(received(finding, report));
            for (&key, &item) in &items {
                let label = kind(self.snapshot, item);
                if h.supported_kinds.iter().flatten().next().is_some()
                    && !supports(h, label)
                    && reports.iter().any(|(other, _)| supports(other, label))
                {
                    gaps.entry(label).or_default().push(key.as_str());
                }
                if !present.contains(key) {
                    emit(self.subject(item).finding(
                        Harness,
                        Warning,
                        format!("{key} is absent"),
                        "Another harness delivers this item.",
                        "Check the harness configuration and receiver bindings.",
                    ));
                }
                let Some(guard) = self.guards.get(key.as_str()) else {
                    continue;
                };
                for event in guard
                    .runs_at
                    .split(',')
                    .map(str::trim)
                    .filter(|event| !event.is_empty())
                {
                    let handles =
                        |h: &HarnessRecord| h.hook_events.iter().flatten().any(|e| e == event);
                    if !handles(h)
                        && let Some((other, _)) = reports.iter().find(|(h, _)| handles(h))
                    {
                        emit(self.subject(item).finding(
                            Harness,
                            Warning,
                            format!("{} lacks hook event {event} for {key}", h.id),
                            format!(
                                "The guard can run on {} but may never run on {}.",
                                other.id, h.id
                            ),
                            "Choose a common hook event or provide another check.",
                        ));
                    }
                }
            }
            for (label, keys) in gaps {
                let id = receiver_id(&report.receiver);
                emit(
                    Subject {
                        id,
                        ..Subject::default()
                    }
                    .finding(
                        Harness,
                        Warning,
                        format!("{} does not declare {label} support", h.id),
                        format!(
                            "Another harness supports this kind. Affected items: {}.",
                            keys.join(", ")
                        ),
                        "Verify support or provide a supported delivery format.",
                    ),
                );
            }
        }
    }
}
