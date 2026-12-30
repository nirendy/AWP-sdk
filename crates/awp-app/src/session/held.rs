use super::{Panes, Session};
use awp_core::{AnyEntityId, FileId, LoadoutId};
use awp_ui::{DeliveryState, LineageState};
use std::collections::BTreeMap;
use std::mem::{swap, take};

#[derive(Clone, Default)]
pub struct Held {
    selected: Option<AnyEntityId>,
    document: Option<FileId>,
    active_file: Option<FileId>,
    scroll_to_line: Option<usize>,
    harness: Option<String>,
    choices: BTreeMap<String, Option<String>>,
    compiled_loadout: Option<LoadoutId>,
    delivery: DeliveryState,
    lineage: LineageState,
    pub panes: Panes,
}

impl Session {
    pub fn copy_view(&mut self) -> Held {
        let upstream = take(&mut self.panes.upstream);
        let panes = self.panes.clone();
        self.panes.upstream = upstream;
        Held {
            selected: self.selected.clone(),
            document: self.document.clone(),
            active_file: self.active_file.clone(),
            scroll_to_line: self.scroll_to_line,
            harness: self.deliveries.opened_harness.clone(),
            choices: self.deliveries.choices.clone(),
            compiled_loadout: self.compiled_loadout.clone(),
            delivery: self.delivery.clone(),
            lineage: self.lineage.clone(),
            panes,
        }
    }

    pub fn exchange_view(&mut self, held: &mut Held) {
        swap(&mut self.selected, &mut held.selected);
        swap(&mut self.document, &mut held.document);
        swap(&mut self.active_file, &mut held.active_file);
        swap(&mut self.scroll_to_line, &mut held.scroll_to_line);
        swap(&mut self.deliveries.opened_harness, &mut held.harness);
        swap(&mut self.deliveries.choices, &mut held.choices);
        swap(&mut self.compiled_loadout, &mut held.compiled_loadout);
        swap(&mut self.delivery, &mut held.delivery);
        swap(&mut self.lineage, &mut held.lineage);
        swap(&mut self.panes, &mut held.panes);
        swap(&mut self.panes.upstream, &mut held.panes.upstream);
        let snapshot = &self.snapshot;
        let document = self.document.take();
        self.document = document.filter(|id| snapshot.document(id).is_some());
        let file = self.active_file.take();
        let file = file.filter(|id| snapshot.file(id).is_some());
        self.active_file = file.or_else(|| snapshot.files.first().map(|file| file.id.clone()));
    }

    pub fn harness_choices_of_view(&self) -> Vec<Option<String>> {
        let receiver = self.receiver();
        receiver.map_or_else(Vec::new, |receiver| {
            super::harness_choices(&self.snapshot, &receiver)
        })
    }
}
