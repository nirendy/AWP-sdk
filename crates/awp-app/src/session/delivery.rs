use super::Session;
use crate::task::{Stopped, Task};
use awp_core::{AnyEntityId, DeliveryReceiver, DeliveryReport, HarnessRecord, Span};
use awp_core::{DeliveryItem, WorkspaceSnapshot};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FindingKind {
    Unresolved,
    Missing,
    Drifted,
    OverLimit,
    LeftOut,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub kind: FindingKind,
    pub item: String,
    pub name: Option<String>,
    pub detail: Option<String>,
    pub harness: Option<String>,
    pub receivers: Vec<DeliveryReceiver>,
    pub span: Option<Span>,
}

#[derive(Debug, PartialEq, Eq)]
struct Asked {
    receiver: DeliveryReceiver,
    harness: Option<String>,
    revision: u64,
}

#[derive(Default)]
pub(super) struct Deliveries {
    opened_harness: Option<String>,
    choices: BTreeMap<String, Option<String>>,
    current: Option<(Asked, Result<DeliveryReport, String>)>,
    findings: Option<(u64, Vec<Finding>)>,
    finding: Option<(u64, Task<Vec<Finding>>)>,
}

pub fn harness_choices(
    snapshot: &WorkspaceSnapshot,
    receiver: &DeliveryReceiver,
) -> Vec<Option<String>> {
    let known = |id: &String| snapshot.harness(id).is_some();
    let declared: Vec<_> = match receiver {
        DeliveryReceiver::Harness(id) => return vec![Some(id.clone())],
        DeliveryReceiver::Profile(id) => snapshot
            .profile(id)
            .map(|profile| profile.harnesses.iter().filter(|id| known(id)).cloned())
            .into_iter()
            .flatten()
            .map(Some)
            .collect(),
        _ => Vec::new(),
    };
    if !declared.is_empty() {
        return declared;
    }
    let every = snapshot.harnesses.iter().map(|item| Some(item.id.clone()));
    [None].into_iter().chain(every).collect()
}

fn asked_about(snapshot: &WorkspaceSnapshot) -> Vec<(DeliveryReceiver, Option<String>)> {
    let mut asked = Vec::new();
    for receiver in snapshot.delivery_receivers() {
        let choices = harness_choices(snapshot, &receiver);
        let is_declared = matches!(receiver, DeliveryReceiver::Profile(_));
        let seen = snapshot.delivery_observations.iter();
        let seen: BTreeSet<_> = seen
            .filter(|item| {
                let named = item.receiver.as_deref();
                let named = named.map(|id| awp_workspace::delivery_receiver(snapshot, id));
                matches!(named, Some(Ok(named)) if named == receiver)
            })
            .filter_map(|item| item.harness.clone())
            .collect();
        for harness in choices {
            let is_seen = harness.as_ref().is_none_or(|id| seen.contains(id));
            let is_own = matches!(receiver, DeliveryReceiver::Harness(_));
            if is_declared || is_seen || is_own {
                asked.push((receiver.clone(), harness));
            }
        }
    }
    asked
}

fn differences(item: &DeliveryItem) -> impl Iterator<Item = FindingKind> {
    let status = match item.status {
        awp_core::DeliveryStatus::Drifted => Some(FindingKind::Drifted),
        awp_core::DeliveryStatus::Missing => Some(FindingKind::Missing),
        _ => None,
    };
    let limit = item.exceeds_limit.then_some(FindingKind::OverLimit);
    status.into_iter().chain(limit)
}

pub fn delivery_findings(snapshot: &WorkspaceSnapshot) -> Vec<Finding> {
    type Key = (FindingKind, String, Option<String>);
    let mut found: BTreeMap<Key, Finding> = BTreeMap::new();
    for (receiver, harness) in asked_about(snapshot) {
        let report = awp_workspace::resolve_delivery(snapshot, &receiver, harness.as_deref());
        let report = match report {
            Ok(report) => report,
            Err(error) => {
                let item = receiver.id().to_owned();
                let key = (FindingKind::Unresolved, item.clone(), harness.clone());
                let finding = Finding {
                    kind: FindingKind::Unresolved,
                    item,
                    name: None,
                    detail: Some(format!("{error:#}")),
                    harness,
                    receivers: vec![receiver],
                    span: None,
                };
                found.insert(key, finding);
                continue;
            }
        };
        let items = report.items.iter().flat_map(|item| {
            differences(item).map(|kind| {
                let key = (kind, item.id.clone(), report.harness.clone());
                (key, Some(item.name.clone()), &item.span)
            })
        });
        let left_out = report.left_out_not_approved.iter();
        let left_out = left_out.map(|item| {
            let key = (FindingKind::LeftOut, item.id.clone(), None);
            (key, None, &item.span)
        });
        for (key, name, span) in items.chain(left_out) {
            let finding = found.entry(key.clone()).or_insert_with(|| Finding {
                kind: key.0,
                item: key.1,
                name,
                detail: None,
                harness: key.2,
                receivers: Vec::new(),
                span: span.clone(),
            });
            if !finding.receivers.contains(&receiver) {
                finding.receivers.push(receiver.clone());
            }
        }
    }
    found.into_values().collect()
}

impl Session {
    pub fn opened_harness(&self) -> Option<&HarnessRecord> {
        self.snapshot
            .harness(self.deliveries.opened_harness.as_ref()?)
    }

    pub fn open_harness(&mut self, id: Option<String>) {
        self.clear_selection();
        self.deliveries.opened_harness = id;
        self.delivery.restart();
    }

    pub(super) fn close_harness(&mut self) {
        self.deliveries.opened_harness = None;
    }

    pub fn receiver(&self) -> Option<DeliveryReceiver> {
        if let Some(harness) = self.opened_harness() {
            return Some(DeliveryReceiver::Harness(harness.id.clone()));
        }
        Some(match self.selected()? {
            AnyEntityId::Profile(id) => DeliveryReceiver::Profile(id.clone()),
            AnyEntityId::Loadout(id) => DeliveryReceiver::Loadout(id.clone()),
            AnyEntityId::Adviser(id) => DeliveryReceiver::Adviser(id.clone()),
            AnyEntityId::Project(id) => DeliveryReceiver::Project(id.clone()),
            _ => return None,
        })
    }

    pub fn chosen_harness(&self) -> Option<String> {
        let receiver = self.receiver()?;
        let choices = harness_choices(&self.snapshot, &receiver);
        let chosen = self.deliveries.choices.get(receiver.id());
        let chosen = chosen.filter(|chosen| choices.contains(chosen)).cloned();
        chosen.unwrap_or_else(|| choices.into_iter().next().flatten())
    }

    pub fn choose_harness(&mut self, harness: Option<String>) {
        if let Some(receiver) = self.receiver() {
            let id = receiver.id().to_owned();
            self.deliveries.choices.insert(id, harness);
        }
    }

    pub fn resolve_deliveries(&mut self) {
        if let Some(receiver) = self.receiver() {
            let asked = Asked {
                harness: self.chosen_harness(),
                revision: self.revision,
                receiver,
            };
            let current = self.deliveries.current.as_ref();
            if current.is_none_or(|(known, _)| *known != asked) {
                let harness = asked.harness.as_deref();
                let report =
                    awp_workspace::resolve_delivery(&self.snapshot, &asked.receiver, harness);
                let report = report.map_err(|error| format!("{error:#}"));
                self.deliveries.current = Some((asked, report));
            }
        }
    }

    pub(super) fn poll_findings(&mut self, ctx: &egui::Context) {
        let known = self.deliveries.findings.as_ref().map(|(known, _)| *known);
        if known == Some(self.revision) {
            self.deliveries.finding = None;
            return;
        }
        let running = self.deliveries.finding.take();
        let running = running.filter(|(revision, _)| *revision == self.revision);
        match running.as_ref().map(|(_, task)| task.poll()) {
            Some(Some(Ok(findings))) => self.keep_findings(findings),
            Some(None) => self.deliveries.finding = running,
            Some(Some(Err(Stopped))) => {
                let findings = self.findings().to_vec();
                self.keep_findings(findings);
            }
            None => {
                let snapshot = self.snapshot.clone();
                let task = Task::spawn(ctx, move || delivery_findings(&snapshot));
                self.deliveries.finding = Some((self.revision, task));
            }
        }
    }

    pub(super) fn keep_findings(&mut self, findings: Vec<Finding>) {
        self.deliveries.findings = Some((self.revision, findings));
    }

    pub fn delivered(&self) -> Option<&Result<DeliveryReport, String>> {
        let receiver = self.receiver()?;
        let (asked, report) = self.deliveries.current.as_ref()?;
        (asked.receiver == receiver).then_some(report)
    }

    pub fn findings(&self) -> &[Finding] {
        let findings = self.deliveries.findings.as_ref();
        findings.map_or(&[], |(_, findings)| findings)
    }

    pub fn jump_to_difference(&mut self, is_forward: bool) -> bool {
        self.resolve_deliveries();
        let receiver = self.receiver();
        let current = self.deliveries.current.as_ref();
        let current = current.filter(|(asked, _)| Some(&asked.receiver) == receiver.as_ref());
        match current {
            Some((_, Ok(report))) => self.delivery.jump(report, is_forward),
            _ => false,
        }
    }
}
