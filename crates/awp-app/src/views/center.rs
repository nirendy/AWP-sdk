use super::{explorer::empty_workspace, proposals::file_proposals, visual::visual};
use crate::session::Session;
use crate::state::{Action, CenterTab, Section, Studio};
use awp_core::{AnyEntityId, Scope};
use awp_ui::{
    EditorOptions, IconKind, Theme, UiEvent, awp_editor_for, badge, empty_state,
    highlight_kind_for_path, icon_button, labels, lock_badge, pill_button, scope_badge,
    skill_preview, tr, tr_remote, tr_views,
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
    let is_syncing = studio.is_syncing();
    let scope = (studio.section, &studio.filter);
    let Some(session) = &mut studio.session else {
        return;
    };
    if session.snapshot.files.is_empty() {
        empty_workspace(ui, session, is_syncing, theme);
        return;
    }
    match studio.tab {
        CenterTab::Visual => visual(ui, session, scope, theme, actions),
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
                        visual(ui, session, scope, theme, actions);
                    }
                });
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| source(ui, session, theme, actions));
        }
    }
}

fn selection(ui: &mut Ui, session: &Session, theme: &Theme, actions: &mut Vec<Action>) {
    if session.selected().is_none() && session.document().is_none() {
        return;
    }
    if icon_button(ui, IconKind::Close, 26.0, false, tr!(show_workspace), theme).clicked() {
        actions.push(Action::ClearSelection);
    }
    if session
        .active_source()
        .is_some_and(|file| !awp_workspace::is_editable(file))
    {
        lock_badge(ui, theme);
    }
    if let Some(document) = session.document() {
        badge(
            ui,
            labels::document_kind(document.kind),
            theme.accent,
            theme,
        );
        let opened = scope_badge(ui, &document.scope, &session.snapshot, theme);
        actions.extend(opened.map(Action::Ui));
        return;
    }
    let Some(symbol) = session.selected_symbol() else {
        return;
    };
    let icon = IconKind::for_symbol(symbol.kind);
    if pill_button(ui, Some(icon), symbol.label(), false, theme)
        .on_hover_text(
            [&symbol.symbol, tr!(mode_source)]
                .map(|text: &str| text)
                .join("\n"),
        )
        .clicked()
    {
        actions.push(Action::Ui(UiEvent::Reveal(symbol.span.clone())));
    }
    if Section::owning(&symbol.scope) != Section::holding(symbol.kind) {
        badge(ui, labels::symbol_kind(symbol.kind), theme.accent, theme);
    }
    if symbol.scope != Scope::Workspace {
        let opened = scope_badge(ui, &symbol.scope, &session.snapshot, theme);
        actions.extend(opened.map(Action::Ui));
    }
}

fn source(ui: &mut Ui, session: &mut Session, theme: &Theme, actions: &mut Vec<Action>) {
    let Some(file) = session.active_source() else {
        empty_workspace(ui, session, false, theme);
        return;
    };
    let id = file.id.clone();
    let options = EditorOptions {
        kind: highlight_kind_for_path(id.as_str()),
        read_only: !awp_workspace::is_editable(file),
    };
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
        for (shown, text, hint) in [
            (
                session.is_diverged(&id),
                tr_remote!(changed_at_source),
                tr_remote!(changed_at_source_hint),
            ),
            (
                session.is_detached(&id),
                tr_remote!(draft_detached),
                tr_remote!(publish_detached_hint),
            ),
        ] {
            if shown {
                ui.scope(|ui| badge(ui, text, theme.accent2, theme))
                    .response
                    .on_hover_text(hint);
            }
        }
        if (session.is_diverged(&id) || session.is_detached(&id))
            && pill_button(ui, None, tr_remote!(discard_draft), false, theme).clicked()
        {
            actions.push(Action::AskDiscard(id.clone()));
        }
        file_proposals(ui, session, &id, theme, actions);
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
            awp_editor_for(ui, &salt, &mut text, &diagnostics, line, options, theme)
        })
        .inner;
    if output.changed {
        session.type_text(&id, text, ui.ctx());
    }
    actions.extend(output.event.map(Action::Ui));
}

fn compiled(ui: &mut Ui, session: &mut Session, theme: &Theme) {
    if session.selected().is_none() && session.document().is_none() {
        empty_state(
            ui,
            IconKind::Skill,
            tr!(select_skill),
            tr!(select_skill_hint),
            theme,
        );
        return;
    }
    let variants: Vec<_> = session
        .snapshot
        .compiled_skills
        .iter()
        .filter(|variant| {
            matches!(session.selected(), Some(AnyEntityId::Skill(id)) if &variant.skill_id == id)
                && awp_workspace::is_compiled(&session.snapshot, variant)
        })
        .collect();
    let Some(mut skill) = variants
        .iter()
        .copied()
        .find(|variant| variant.loadout_id == session.compiled_loadout)
        .or_else(|| variants.first().copied())
    else {
        empty_state(
            ui,
            IconKind::Document,
            tr_views!(no_artifact),
            tr_views!(no_artifact_hint),
            theme,
        );
        return;
    };
    if variants.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            for variant in variants {
                let loadout = variant.loadout_id.as_ref();
                let label = loadout.map_or(tr!(standalone), |id| {
                    let loadout = AnyEntityId::from(id.clone());
                    let loadout = session.snapshot.symbol(&loadout);
                    loadout.map_or(id.as_str(), |loadout| loadout.label())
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
