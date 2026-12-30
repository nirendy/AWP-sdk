use crate::{load::rebuild, resolve_delivery};
use awp_core::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiverTokenImpact {
    pub receiver: DeliveryReceiver,
    pub harness: Option<String>,
    pub before: DeliveredTokens,
    pub after: DeliveredTokens,
    pub budget: Option<u64>,
    pub over_budget: bool,
    pub has_unknown_sizes: bool,
}

pub fn preview_publish_impact(
    snapshot: &WorkspaceSnapshot,
    drafts: &BTreeMap<FileId, String>,
) -> Vec<ReceiverTokenImpact> {
    let mut files = snapshot.files.clone();
    for (id, content) in drafts {
        if let Some(file) = files.iter_mut().find(|f| &f.id == id) {
            file.content.clone_from(content);
        } else if let Some(file) = crate::edit::new_file(snapshot, id, content.clone()) {
            files.push(file);
        }
    }
    let next = rebuild(snapshot, files);
    compare_delivery(snapshot, &next)
}

type Key = (String, Option<String>);

struct Delivery {
    receiver: DeliveryReceiver,
    report: Option<DeliveryReport>,
}

struct Side<'a> {
    snapshot: &'a WorkspaceSnapshot,
    deliveries: BTreeMap<Key, Delivery>,
    unreadable: BTreeSet<&'a FileId>,
}

impl<'a> Side<'a> {
    fn new(snapshot: &'a WorkspaceSnapshot) -> Self {
        let mut deliveries = BTreeMap::new();
        for receiver in snapshot.delivery_receivers() {
            for harness in harness_choices(snapshot, &receiver) {
                let report = resolve_delivery(snapshot, &receiver, harness.as_deref()).ok();
                let key = (receiver.id().to_owned(), harness);
                let receiver = receiver.clone();
                deliveries.insert(key, Delivery { receiver, report });
            }
        }
        let broken = snapshot
            .diagnostics
            .iter()
            .filter(|item| matches!(item.code, DiagnosticCode::SyntaxError { .. }));
        Self {
            snapshot,
            deliveries,
            unreadable: broken.map(|item| &item.span.file).collect(),
        }
    }

    fn report(&self, key: &Key) -> Option<&DeliveryReport> {
        self.deliveries.get(key)?.report.as_ref()
    }

    fn uses_any(&self, key: &Key, files: &BTreeSet<&FileId>) -> bool {
        let mut symbols = self.snapshot.symbols.iter();
        let declared = symbols.find(|symbol| symbol.id.as_str() == key.0);
        let declared = declared.and_then(|symbol| symbol.span.as_ref());
        let items = self
            .report(key)
            .into_iter()
            .flat_map(|report| &report.items);
        let mut spans = items.filter_map(|item| item.span.as_ref()).chain(declared);
        spans.any(|span| files.contains(&span.file))
    }

    fn tokens(&self, key: &Key, other: &Self) -> DeliveredTokens {
        let is_unreadable = !self.unreadable.is_empty()
            && [self, other]
                .iter()
                .any(|side| side.uses_any(key, &self.unreadable));
        match self.deliveries.get(key) {
            _ if is_unreadable => DeliveredTokens::Unresolved,
            None => DeliveredTokens::Absent,
            Some(delivery) => delivery
                .report
                .as_ref()
                .map_or(DeliveredTokens::Unresolved, |report| {
                    DeliveredTokens::Known(report.owned_tokens)
                }),
        }
    }
}

pub fn compare_delivery(
    before: &WorkspaceSnapshot,
    after: &WorkspaceSnapshot,
) -> Vec<ReceiverTokenImpact> {
    let before = Side::new(before);
    let after = Side::new(after);
    let every = before.deliveries.iter().chain(&after.deliveries);
    let every: BTreeMap<_, _> = every.collect();
    every
        .into_iter()
        .map(|(key, delivery)| {
            let (old, new) = (before.report(key), after.report(key));
            let budget = new.or(old).and_then(|report| report.owned_budget);
            let after_tokens = after.tokens(key, &before);
            ReceiverTokenImpact {
                receiver: delivery.receiver.clone(),
                harness: key.1.clone(),
                before: before.tokens(key, &after),
                after: after_tokens,
                budget,
                over_budget: matches!(
                    (after_tokens, budget),
                    (DeliveredTokens::Known(tokens), Some(budget)) if tokens > budget
                ),
                has_unknown_sizes: old.into_iter().chain(new).any(|r| r.has_unknown_sizes),
            }
        })
        .collect()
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
