use super::finding_count;
use crate::commands::{Bindings, Command};
use crate::state::{Action, Pane, Place, Studio};
use awp_core::SyncState;
use awp_ui::{Theme, status_item, tr_delivery, tr_views};
use egui::{Align, Label, Layout, RichText, Ui};

fn visible(shown: usize, total: usize) -> String {
    match shown == total {
        true => total.to_string(),
        false => format!(
            tr_views!(filtered_count_fmt),
            filtered = shown,
            total = total
        ),
    }
}

pub fn status_bar(ui: &mut Ui, studio: &Studio, theme: &Theme, actions: &mut Vec<Action>) {
    let Some(session) = &studio.session else {
        return;
    };
    ui.spacing_mut().item_spacing.x = 4.0;
    ui.spacing_mut().interact_size.y = 20.0;
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let total = session.snapshot.stats;
        let shown = studio.filter.stats(&session.snapshot);
        let warnings = visible(shown.warning_count, total.warning_count);
        let errors = visible(shown.error_count, total.error_count);
        for (count, text, color) in [
            (
                shown.warning_count,
                format!(tr_delivery!(warnings_fmt), count = warnings),
                theme.warn,
            ),
            (
                shown.error_count,
                format!(tr_delivery!(errors_fmt), count = errors),
                theme.danger,
            ),
        ] {
            let color = if count == 0 { theme.text_dim } else { color };
            let hint = format!("{} · {}", Place::Findings.title(), finding_count(studio));
            if status_item(ui, (&text, color), theme)
                .on_hover_text(hint)
                .clicked()
            {
                actions.push(Action::Place(Place::Findings));
            }
        }
        let label = RichText::new(tr_delivery!(diagnostics)).size(11.5);
        ui.label(label.color(theme.text_dim));
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            sources(ui, studio, theme, actions);
            changes(ui, studio, theme, actions);
            if !studio.layout.is_narrow()
                && let Some(hint) = shortcut_hint(ui, studio)
            {
                let hint = RichText::new(hint).size(11.0).color(theme.text_faint);
                ui.add_space(10.0);
                ui.add(Label::new(hint).truncate());
            }
        });
    });
}

fn shortcut_hint(ui: &Ui, studio: &Studio) -> Option<String> {
    let bindings = Bindings::active(ui.ctx(), studio);
    let key = |cmd| bindings.hint(ui.ctx(), cmd);
    Some(match studio.pane {
        Pane::Sidebar => format!(
            tr_delivery!(hint_tree_fmt),
            peek = key(Command::Peek)?,
            open = key(Command::Open)?
        ),
        Pane::Workbench if studio.shows_delivery() => format!(
            tr_delivery!(hint_rows_fmt),
            peek = key(Command::Peek)?,
            open = key(Command::Open)?,
            difference = key(Command::Difference)?,
        ),
        Pane::Workbench if studio.is_page() || studio.lists_rows() || studio.shows_group() => {
            format!(
                tr_delivery!(hint_list_fmt),
                peek = key(Command::Peek)?,
                open = key(Command::Open)?
            )
        }
        Pane::Workbench if studio.shown_tab().shows_source() => {
            format!(tr_delivery!(hint_source_fmt), pane = key(Command::Pane)?)
        }
        _ => format!(tr_delivery!(hint_page_fmt), pane = key(Command::Pane)?),
    })
}

fn sources(ui: &mut Ui, studio: &Studio, theme: &Theme, actions: &mut Vec<Action>) {
    let Some(session) = &studio.session else {
        return;
    };
    if session.manifest().is_none() {
        let text = RichText::new(tr_delivery!(source_local)).size(11.5);
        ui.label(text.color(theme.text_dim));
        return;
    }
    let statuses = session.statuses(studio.is_syncing());
    let is_current = |state: &SyncState| *state == SyncState::Connected;
    let current = statuses.iter().filter(|item| is_current(&item.state));
    let current = current.count();
    let (text, color) = if studio.is_syncing() {
        (tr_delivery!(source_sync).to_owned(), theme.accent)
    } else {
        let text = format!(
            tr_delivery!(sources_current_fmt),
            current = current,
            total = statuses.len()
        );
        let color = match current == statuses.len() {
            true => theme.text_dim,
            false => theme.warn,
        };
        (text, color)
    };
    if status_item(ui, (&text, color), theme)
        .on_hover_text(tr_delivery!(sync_hint))
        .clicked()
        && !studio.is_syncing()
    {
        actions.push(Action::Refresh);
    }
}

fn changes(ui: &mut Ui, studio: &Studio, theme: &Theme, actions: &mut Vec<Action>) {
    let Some(session) = &studio.session else {
        return;
    };
    let is_local = |id: &&awp_core::FileId| {
        let file = session.snapshot.file(id);
        file.is_none_or(|file| file.origin.is_local())
    };
    let unsaved = session.dirty().iter().filter(is_local).count();
    let unpublished = session.dirty().len() - unsaved;
    let mut parts = Vec::new();
    if unsaved > 0 {
        parts.push(format!(tr_delivery!(unsaved_fmt), count = unsaved));
    }
    if unpublished > 0 {
        parts.push(format!(tr_delivery!(unpublished_fmt), count = unpublished));
    }
    let proposals = session.proposals().len();
    if proposals > 0 {
        parts.push(format!(tr_delivery!(in_review_fmt), count = proposals));
    }
    let (text, color) = match parts.is_empty() {
        true => (tr_delivery!(nothing_changed).to_owned(), theme.text_dim),
        false => (parts.join(" · "), theme.accent2),
    };
    if status_item(ui, (&text, color), theme).clicked() {
        actions.push(Action::Place(Place::Changes));
    }
}
