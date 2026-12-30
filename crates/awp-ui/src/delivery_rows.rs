use crate::cursor::{Cursor, Stop};
use crate::icons::IconKind;
use crate::view_filter::slug;
use crate::{labels, tr_delivery};
use awp_core::{
    DeliveryItem, DeliveryKind, DeliveryOmission, DeliveryReceiver, DeliveryReport,
    WorkspaceSnapshot,
};
use std::collections::BTreeMap;

const LEFT_OUT: &str = "left-out";

#[derive(Debug, Clone, Default)]
pub struct DeliveryState {
    pub cursor: Cursor,
    pub on_harness: bool,
    folds: BTreeMap<String, bool>,
}

pub(crate) enum RowKind<'a> {
    Item(&'a DeliveryItem),
    Path(&'a DeliveryItem, &'a [String]),
    LeftOut(usize),
    Omission(&'a DeliveryOmission),
}

pub(crate) struct DeliveryRow<'a> {
    pub stop: Stop,
    pub kind: RowKind<'a>,
}

impl DeliveryState {
    pub fn fold(&mut self, key: String, is_open: bool) {
        self.folds.insert(key, is_open);
    }

    pub fn restart(&mut self) {
        self.cursor = Cursor::default();
        self.on_harness = false;
    }

    fn is_open(&self, key: &str) -> bool {
        self.folds.get(key).copied().unwrap_or(true)
    }

    pub(crate) fn rows<'a>(&self, report: &'a DeliveryReport) -> Vec<DeliveryRow<'a>> {
        let row = |key: String, depth, is_open, kind| DeliveryRow {
            stop: Stop {
                key,
                depth,
                is_open,
            },
            kind,
        };
        let mut rows = Vec::new();
        for item in &report.items {
            let is_open = (item.paths.len() > 1).then(|| self.is_open(&item.id));
            rows.push(row(item.id.clone(), 0, is_open, RowKind::Item(item)));
            if is_open == Some(true) {
                let others = item.paths.iter().enumerate().skip(1);
                rows.extend(others.map(|(place, path)| {
                    let key = format!("{}|{place}", item.id);
                    row(key, 1, None, RowKind::Path(item, path))
                }));
            }
        }
        let omitted = &report.left_out_not_approved;
        if !omitted.is_empty() {
            let is_open = self.is_open(LEFT_OUT);
            let kind = RowKind::LeftOut(omitted.len());
            rows.push(row(LEFT_OUT.into(), 0, Some(is_open), kind));
            if is_open {
                rows.extend(omitted.iter().map(|omission| {
                    let key = format!("{LEFT_OUT}|{}", omission.id);
                    row(key, 1, None, RowKind::Omission(omission))
                }));
            }
        }
        rows
    }

    pub fn jump(&mut self, report: &DeliveryReport, is_forward: bool) -> bool {
        let count = report.items.len();
        let here = self.cursor.key().and_then(|key| {
            let id = key.split_once('|').map_or(key, |(id, _)| id);
            report.items.iter().position(|item| item.id == id)
        });
        let next = (1..=count).find_map(|step| {
            let place = match (here, is_forward) {
                (Some(here), true) => (here + step) % count,
                (Some(here), false) => (here + count - step) % count,
                (None, true) => step - 1,
                (None, false) => count - step,
            };
            let item = &report.items[place];
            item.has_difference().then_some(item)
        });
        if let Some(item) = next {
            self.cursor.put(item.id.clone());
            self.on_harness = false;
        }
        next.is_some()
    }
}

pub fn kind_name(kind: DeliveryKind) -> &'static str {
    match kind {
        DeliveryKind::Instruction => tr_delivery!(kind_instruction),
        DeliveryKind::AddOn => tr_delivery!(kind_add_on),
        DeliveryKind::Skill => tr_delivery!(kind_skill),
        DeliveryKind::Overlay => tr_delivery!(kind_overlay),
        DeliveryKind::Patch => tr_delivery!(kind_patch),
        DeliveryKind::Policy => crate::tr_relations!(policy),
        DeliveryKind::Guard => tr_delivery!(kind_guard),
        DeliveryKind::IndependentRole => tr_delivery!(kind_role),
    }
}

pub fn kind_icon(kind: DeliveryKind) -> IconKind {
    match kind {
        DeliveryKind::Instruction => IconKind::Document,
        DeliveryKind::AddOn => IconKind::Module,
        DeliveryKind::Skill => IconKind::Skill,
        DeliveryKind::Overlay => IconKind::Overlay,
        DeliveryKind::Patch => IconKind::Fix,
        DeliveryKind::Guard | DeliveryKind::Policy => IconKind::Guard,
        DeliveryKind::IndependentRole => IconKind::Profile,
    }
}

pub fn part_name(snapshot: &WorkspaceSnapshot, id: &str) -> String {
    if let Some(harness) = snapshot.harness(id) {
        return harness.name.clone();
    }
    let mut symbols = snapshot.symbols.iter();
    if let Some(symbol) = symbols.find(|symbol| symbol.id.as_str() == id) {
        return symbol.label().to_owned();
    }
    let add_on = snapshot.catalog_add_on(id);
    add_on.map_or_else(|| slug(id).to_owned(), |item| item.name.clone())
}

pub fn place_name(snapshot: &WorkspaceSnapshot, path: &[String]) -> String {
    let names: Vec<_> = path.iter().map(|id| part_name(snapshot, id)).collect();
    names.join(" › ")
}

pub fn owner_of(path: &[String]) -> &[String] {
    path.split_last().map_or(path, |(_, owner)| owner)
}

pub fn receiver_name(snapshot: &WorkspaceSnapshot, receiver: &DeliveryReceiver) -> String {
    part_name(snapshot, receiver.id())
}

pub fn receiver_icon(receiver: &DeliveryReceiver) -> IconKind {
    match receiver {
        DeliveryReceiver::Profile(_) | DeliveryReceiver::Adviser(_) => IconKind::Profile,
        DeliveryReceiver::Loadout(_) => IconKind::Loadout,
        DeliveryReceiver::Project(_) => IconKind::Folder,
        DeliveryReceiver::Harness(_) => IconKind::Bolt,
    }
}

pub(crate) fn guard_summary(snapshot: &WorkspaceSnapshot, id: &str) -> Option<String> {
    let guard = snapshot.guards.iter().find(|item| item.id.as_str() == id)?;
    let mut parts = vec![
        labels::tenet_status(guard.status).to_owned(),
        labels::guard_mode(&guard.mode).to_owned(),
    ];
    parts.extend(guard.baseline.clone());
    Some(parts.join(" · "))
}
