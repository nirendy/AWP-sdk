use awp_core::{AnyEntityId, WorkspaceSnapshot};
use awp_ui::{
    IconKind, Retiring, Theme, UiEvent, adviser_card, card, labels, policy_card, project_card,
    section_header, software_patch_card, symbol_row,
};
use egui::Ui;

pub fn card_for(
    ui: &mut Ui,
    (snapshot, retiring): (&WorkspaceSnapshot, Retiring<'_>),
    id: &AnyEntityId,
    theme: &Theme,
) -> Option<UiEvent> {
    match id {
        AnyEntityId::SoftwarePatch(id) => {
            let patch = snapshot.software_patch(id)?;
            return software_patch_card(ui, snapshot, patch, retiring, theme);
        }
        AnyEntityId::Project(id) => {
            return project_card(ui, snapshot.project(id)?, snapshot, theme);
        }
        AnyEntityId::Adviser(id) => {
            return adviser_card(ui, snapshot.adviser(id)?, snapshot, theme);
        }
        AnyEntityId::Policy(id) => {
            return policy_card(ui, (snapshot, retiring.today), id, theme);
        }
        _ => {}
    }
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        match id {
            AnyEntityId::Module(_) => module(ui, snapshot, id, theme),
            _ => None,
        }
    })
}

fn module(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    id: &AnyEntityId,
    theme: &Theme,
) -> Option<UiEvent> {
    section_header(ui, IconKind::Module, id.as_str(), None, theme);
    let mut event = None;
    for symbol in &snapshot.symbols {
        let owned = symbol.module.as_str() == id.as_str() && symbol.id != *id;
        let kind = labels::symbol_kind(symbol.kind);
        if owned && symbol_row(ui, symbol, false, Some(kind), theme).clicked() {
            event = Some(UiEvent::Select(symbol.id.clone()));
        }
    }
    event
}
