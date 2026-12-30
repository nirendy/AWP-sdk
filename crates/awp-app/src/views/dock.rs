use crate::session::Session;
use crate::state::{Action, DockTab, Studio};
use awp_core::{Diagnostic, FileId, Scope};
use awp_ui::{
    IconKind, NavItem, Theme, UiEvent, ViewFilter, diagnostic_row, empty_state, icon_button,
    pill_button, sidebar_nav_row, tr, what_if_panel,
};
use egui::{Align, Layout, ScrollArea, Ui};
use std::collections::HashMap;

const DIAGNOSTIC_HEIGHT: f32 = 30.0;

pub fn dock(ui: &mut Ui, studio: &mut Studio, theme: &Theme, actions: &mut Vec<Action>) {
    let Some(session) = &studio.session else {
        return;
    };
    let snapshot = &session.snapshot;
    let homes: HashMap<_, _> = snapshot
        .files
        .iter()
        .map(|file| (&file.id, &file.scope))
        .collect();
    let filter = &studio.filter;
    let keep = |scope: &Scope| filter.holds(scope);
    let is_kept = |file: &FileId| homes.get(file).is_none_or(|scope| keep(scope));
    let mut diagnostics = snapshot.diagnostics.iter().collect::<Vec<_>>();
    diagnostics.retain(|item| is_kept(&item.span.file));
    let view = ViewFilter {
        keep: &keep,
        focus: &filter.picked,
    };
    let premises = snapshot.premises.iter();
    let counts = [
        diagnostics.len(),
        session.references().len(),
        premises.filter(|item| is_kept(&item.span.file)).count(),
    ];
    ui.spacing_mut().interact_size.y = 26.0;
    ui.horizontal(|ui| {
        for ((tab, icon, title), count) in [
            (DockTab::Problems, IconKind::Warning, tr!(dock_problems)),
            (DockTab::References, IconKind::Refs, tr!(dock_references)),
            (DockTab::WhatIf, IconKind::WhatIf, tr!(dock_what_if)),
        ]
        .into_iter()
        .zip(counts)
        {
            let active = studio.dock_open && studio.dock == tab;
            let label = format!("{title} · {count}");
            if pill_button(ui, Some(icon), &label, active, theme).clicked() {
                studio.dock_open = !active;
                studio.dock = tab;
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let icon = if studio.dock_open {
                IconKind::ChevronDown
            } else {
                IconKind::ChevronRight
            };
            if icon_button(ui, icon, 26.0, false, tr!(toggle_dock), theme).clicked() {
                studio.dock_open = !studio.dock_open;
            }
        });
    });
    if !studio.dock_open {
        return;
    }
    let event = match studio.dock {
        DockTab::Problems => problems(ui, diagnostics, theme),
        DockTab::References => references(ui, session, theme),
        DockTab::WhatIf => what_if_panel(ui, snapshot, view, session.falsified.as_ref(), theme),
    };
    actions.extend(event.map(Action::Ui));
}

fn problems(ui: &mut Ui, mut diagnostics: Vec<&Diagnostic>, theme: &Theme) -> Option<UiEvent> {
    if diagnostics.is_empty() {
        empty_state(
            ui,
            IconKind::Check,
            tr!(no_problems),
            tr!(no_problems_hint),
            theme,
        );
        return None;
    }
    diagnostics.sort_by_key(|diagnostic| diagnostic.severity as u8);
    ui.spacing_mut().item_spacing.y = 2.0;
    ScrollArea::vertical()
        .id_salt("problems")
        .auto_shrink(false)
        .show_rows(ui, DIAGNOSTIC_HEIGHT, diagnostics.len(), |ui, rows| {
            let mut event = None;
            for diagnostic in &diagnostics[rows] {
                let path = diagnostic.span.file.as_str();
                event = diagnostic_row(ui, diagnostic, path, theme).or(event);
            }
            event
        })
        .inner
}

fn references(ui: &mut Ui, session: &Session, theme: &Theme) -> Option<UiEvent> {
    if session.selected().is_none() {
        empty_state(
            ui,
            IconKind::Refs,
            tr!(select_symbol),
            tr!(select_symbol_hint),
            theme,
        );
        return None;
    }
    let spans = session.references();
    if spans.is_empty() {
        empty_state(
            ui,
            IconKind::Refs,
            tr!(no_references),
            tr!(no_references_hint),
            theme,
        );
        return None;
    }
    ui.spacing_mut().item_spacing.y = 2.0;
    ScrollArea::vertical()
        .id_salt("references")
        .auto_shrink(false)
        .show(ui, |ui| {
            let mut event = None;
            for (index, span) in spans.into_iter().enumerate() {
                let line = session
                    .snapshot
                    .file(&span.file)
                    .and_then(|file| file.content.lines().nth(span.start_line.saturating_sub(1)))
                    .unwrap_or_default();
                let item = NavItem {
                    icon: IconKind::Refs,
                    label: line.trim(),
                    trailing: Some(format!(
                        tr!(location_fmt),
                        path = span.file,
                        line = span.start_line,
                        column = span.start_col
                    )),
                    active: false,
                    indent: 0,
                };
                let id = ui.make_persistent_id(("reference", index));
                if sidebar_nav_row(ui, id, item, theme).clicked() {
                    event = Some(UiEvent::Reveal(span));
                }
            }
            event
        })
        .inner
}
