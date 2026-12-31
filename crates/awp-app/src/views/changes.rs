use crate::session::PendingProposal;
use crate::session::Session;
use crate::state::{Action, Pane, Studio};
use awp_core::{FileId, Span};
use awp_ui::{
    IconKind, NavKey, Step, Stop, Theme, TreeItem, UiEvent, badge, empty_state, pill_button, tr,
    tr_delivery, tr_remote, tree_row,
};
use egui::{Label, Response, RichText, ScrollArea, Ui};

fn controls(ui: &mut Ui, proposal: &PendingProposal, theme: &Theme, actions: &mut Vec<Action>) {
    if pill_button(ui, None, tr_remote!(dismiss_proposal), false, theme)
        .on_hover_text(tr_remote!(dismiss_proposal_hint))
        .clicked()
    {
        actions.push(Action::DropProposal(proposal.clone()));
    }
    if let Some(url) = &proposal.pr_url {
        ui.hyperlink_to(tr_remote!(publish_open_pull_request), url)
            .on_hover_text(url);
    } else if let Some(branch) = &proposal.branch {
        ui.label(RichText::new(branch).monospace().color(theme.text_dim));
    }
}

pub fn file_proposals(
    ui: &mut Ui,
    session: &Session,
    file: &FileId,
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    for proposal in session.proposals_for(file) {
        let hint = if session.shows_proposal(proposal) {
            tr_remote!(in_review_hint)
        } else {
            tr_remote!(in_review_other_hint)
        };
        ui.scope(|ui| badge(ui, tr_remote!(in_review), theme.accent2, theme))
            .response
            .on_hover_text(hint);
        controls(ui, proposal, theme, actions);
    }
}

fn first_line(file: &FileId) -> UiEvent {
    UiEvent::OpenSource {
        id: String::new(),
        span: Span {
            file: file.clone(),
            start_byte: 0,
            end_byte: 0,
            start_line: 1,
            start_col: 1,
            end_line: 1,
            end_col: 1,
        },
    }
}

pub fn changes(
    ui: &mut Ui,
    studio: &mut Studio,
    keys: &[NavKey],
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let Some(session) = &studio.session else {
        return;
    };
    let locale = studio.shown.preferences.guide_locale;
    ui.horizontal(|ui| {
        let has_edits = !session.dirty().is_empty();
        ui.add_enabled_ui(has_edits, |ui| {
            let icon = Some(IconKind::Save);
            if pill_button(ui, icon, locale.key_save_all(), has_edits, theme).clicked() {
                actions.push(Action::SaveAll);
            }
        });
        let can_sync = session.manifest().is_some() && !studio.is_syncing();
        ui.add_enabled_ui(can_sync, |ui| {
            let icon = Some(IconKind::Refresh);
            if pill_button(ui, icon, locale.key_refresh(), false, theme)
                .on_hover_text(tr_delivery!(sync_hint))
                .clicked()
            {
                actions.push(Action::Refresh);
            }
        });
    });
    let is_incoming = |id: &FileId| session.is_diverged(id) || session.is_detached(id);
    let (incoming, unsaved): (Vec<_>, Vec<_>) =
        session.dirty().iter().partition(|id| is_incoming(id));
    let proposals = session.proposals();
    let mut files: Vec<&FileId> = incoming.iter().chain(&unsaved).copied().collect();
    files.extend(proposals.iter().map(|proposal| &proposal.file));
    if files.is_empty() {
        let (title, hint) = (tr_delivery!(no_changes), tr_delivery!(no_changes_hint));
        empty_state(ui, IconKind::Check, title, hint, theme);
        return;
    }
    let stops: Vec<_> = (0..files.len())
        .map(|place| Stop {
            key: place.to_string(),
            depth: 0,
            is_open: None,
        })
        .collect();
    for key in keys {
        if let Some(Step::Open(key)) = studio.list.step(*key, &stops)
            && let Some(file) = key.parse::<usize>().ok().and_then(|at| files.get(at))
        {
            actions.push(Action::Ui(first_line(file)));
        }
    }
    studio.list.settle(&stops);
    let follow = studio.list.take_follow();
    let is_focused = studio.pane == Pane::Workbench;
    let mut place = 0;
    ScrollArea::vertical()
        .id_salt("changes")
        .auto_shrink(false)
        .show(ui, |ui| {
            for (title, members, note) in [
                (
                    tr_delivery!(incoming),
                    &incoming,
                    tr_remote!(changed_at_source),
                ),
                (tr_delivery!(unsaved_files), &unsaved, tr!(unsaved)),
            ] {
                heading(ui, title, members.len(), theme);
                for file in members {
                    ui.horizontal(|ui| {
                        if is_incoming(file)
                            && pill_button(ui, None, tr_remote!(discard_draft), false, theme)
                                .clicked()
                        {
                            actions.push(Action::AskDiscard((*file).clone()));
                        }
                        let is_here = studio.list.is_at(&place.to_string());
                        let is_ringed = is_here && is_focused;
                        let row = file_row(ui, (file, note), (place, is_ringed), theme, actions);
                        if is_here && follow {
                            row.scroll_to_me(None);
                        }
                    });
                    place += 1;
                }
            }
            heading(ui, tr_delivery!(proposals), proposals.len(), theme);
            for proposal in proposals {
                ui.horizontal(|ui| {
                    controls(ui, proposal, theme, actions);
                    let is_here = studio.list.is_at(&place.to_string());
                    let is_ringed = is_here && is_focused;
                    let shown = (&proposal.file, tr_remote!(in_review));
                    let row = file_row(ui, shown, (place, is_ringed), theme, actions);
                    if is_here && follow {
                        row.scroll_to_me(None);
                    }
                });
                place += 1;
            }
        });
}

fn heading(ui: &mut Ui, title: &str, count: usize, theme: &Theme) {
    if count > 0 {
        ui.add_space(6.0);
        let text = RichText::new(format!("{title} · {count}")).strong();
        ui.add(Label::new(text.color(theme.text)));
    }
}

fn file_row(
    ui: &mut Ui,
    (file, note): (&FileId, &str),
    (place, is_focused): (usize, bool),
    theme: &Theme,
    actions: &mut Vec<Action>,
) -> Response {
    let item = TreeItem {
        icon: IconKind::Document,
        label: file.as_str(),
        trailing: Some(note),
        depth: 0,
        is_open: None,
        is_active: false,
        is_focused,
        is_strong: true,
    };
    let id = ui.make_persistent_id(("change", place));
    let response = tree_row(ui, id, item, theme).response;
    if response.clicked() {
        actions.push(Action::Ui(first_line(file)));
    }
    response
}
