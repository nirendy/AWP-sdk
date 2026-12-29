use super::{explorer::empty_workspace, visual::visual};
use crate::session::Session;
use crate::state::{Action, CenterTab, Studio};
use awp_core::AnyEntityId;
use awp_ui::{
    IconKind, Theme, UiEvent, awp_editor, badge, empty_state, icon_button, labels, pill_button,
    skill_preview, tr,
};
use egui::{Align, Label, Layout, RichText, ScrollArea, Ui};

pub fn center(ui: &mut Ui, studio: &mut Studio, theme: &Theme, actions: &mut Vec<Action>) {
    ui.spacing_mut().interact_size.y = 26.0;
    ui.horizontal(|ui| {
        for tab in CenterTab::ALL {
            let active = studio.tab == tab;
            if pill_button(ui, Some(tab.icon()), tab.title(), active, theme).clicked() {
                studio.tab = tab;
            }
        }
        if let Some(session) = &studio.session {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                selection(ui, session, theme, actions);
            });
        }
    });
    let Some(session) = &mut studio.session else {
        return;
    };
    if session.snapshot.files.is_empty() {
        empty_workspace(ui, theme);
        return;
    }
    match studio.tab {
        CenterTab::Visual => visual(ui, session, studio.section, theme, actions),
        CenterTab::Source => source(ui, session, theme, actions),
        CenterTab::Compiled => compiled(ui, session, theme),
        CenterTab::Split => {
            let width = ui.available_width();
            egui::Panel::right("awp_split")
                .resizable(true)
                .default_size(width * 0.54)
                .size_range(260.0..=(width - 260.0).max(260.0))
                .frame(egui::Frame::new().inner_margin(egui::Margin {
                    left: 8,
                    ..egui::Margin::ZERO
                }))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (compiled, tab) in
                            [(false, CenterTab::Visual), (true, CenterTab::Compiled)]
                        {
                            let active = studio.split_compiled == compiled;
                            if pill_button(ui, None, tab.title(), active, theme).clicked() {
                                studio.split_compiled = compiled;
                            }
                        }
                    });
                    if studio.split_compiled {
                        compiled(ui, session, theme);
                    } else {
                        visual(ui, session, studio.section, theme, actions);
                    }
                });
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| source(ui, session, theme, actions));
        }
    }
}

fn selection(ui: &mut Ui, session: &Session, theme: &Theme, actions: &mut Vec<Action>) {
    if session.selected().is_none() {
        return;
    }
    if icon_button(ui, IconKind::Close, 26.0, false, tr!(show_workspace), theme).clicked() {
        actions.push(Action::ClearSelection);
    }
    let Some(symbol) = session.selected_symbol() else {
        return;
    };
    let icon = IconKind::for_symbol(symbol.kind);
    if pill_button(ui, Some(icon), &symbol.symbol, false, theme)
        .on_hover_text(tr!(mode_source))
        .clicked()
    {
        actions.push(Action::Ui(UiEvent::Reveal(symbol.span.clone())));
    }
    badge(ui, labels::symbol_kind(symbol.kind), theme.accent, theme);
}

fn source(ui: &mut Ui, session: &mut Session, theme: &Theme, actions: &mut Vec<Action>) {
    let Some(file) = session.active_source() else {
        empty_workspace(ui, theme);
        return;
    };
    let id = file.id.clone();
    let salt = session.editor_salt(&id);
    let mut text = file.content.clone();
    let diagnostics: Vec<_> = session
        .snapshot
        .diagnostics_for_file(&id)
        .cloned()
        .collect();
    ui.horizontal(|ui| {
        let path = RichText::new(id.as_str()).monospace().color(theme.text_dim);
        if session.dirty().contains(&id) {
            badge(ui, tr!(unsaved), theme.warn, theme);
        }
        ui.add(Label::new(path).truncate());
    });
    let layer = ui.layer_id();
    let focusable = ui.memory(|memory| memory.allows_interaction(layer))
        && !ui.input(|input| input.pointer.any_click());
    let line = if focusable {
        session.scroll_to_line.take()
    } else {
        ui.ctx().request_repaint();
        None
    };
    let shared = egui::UiBuilder::new().scope_id(egui::Id::unique("awp-source"));
    let output = ui
        .scope_builder(shared, |ui| {
            awp_editor(ui, &salt, &mut text, &diagnostics, line, theme)
        })
        .inner;
    if output.changed {
        session.edit(&id, text);
    }
    actions.extend(output.event.map(Action::Ui));
}

fn compiled(ui: &mut Ui, session: &mut Session, theme: &Theme) {
    let Some(AnyEntityId::Skill(id)) = session.selected() else {
        empty_state(
            ui,
            IconKind::Skill,
            tr!(select_skill),
            tr!(select_skill_hint),
            theme,
        );
        return;
    };
    let variants: Vec<_> = session
        .snapshot
        .compiled_skills
        .iter()
        .filter(|variant| &variant.skill_id == id)
        .collect();
    let Some(mut skill) = variants
        .iter()
        .copied()
        .find(|variant| variant.loadout_id == session.compiled_loadout)
        .or_else(|| session.snapshot.compiled_skill(id))
    else {
        empty_state(
            ui,
            IconKind::Document,
            tr!(missing_scope),
            tr!(missing_scope_hint),
            theme,
        );
        return;
    };
    if variants.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            for variant in variants {
                let loadout = variant.loadout_id.as_ref();
                let label = loadout.map_or(tr!(standalone), |id| {
                    session
                        .snapshot
                        .loadout(id)
                        .map_or(id.as_str(), |loadout| &loadout.symbol)
                });
                let active = variant.relative_path == skill.relative_path;
                if pill_button(ui, None, label, active, theme)
                    .on_hover_text(&variant.relative_path)
                    .clicked()
                {
                    skill = variant;
                    session.compiled_loadout = variant.loadout_id.clone();
                }
            }
        });
    }
    ScrollArea::vertical()
        .id_salt(("compiled", &skill.relative_path))
        .auto_shrink(false)
        .show(ui, |ui| skill_preview(ui, skill, theme));
}
