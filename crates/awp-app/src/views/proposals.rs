use crate::session::{PendingProposal, Session};
use crate::state::Action;
use awp_core::FileId;
use awp_ui::{IconKind, Theme, badge, pill_button, tr_remote};
use egui::{Label, RichText, Ui};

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

pub fn proposal_menu(ui: &mut Ui, session: &Session, theme: &Theme, actions: &mut Vec<Action>) {
    let proposals = session.proposals();
    if proposals.is_empty() {
        return;
    }
    let label = format!(tr_remote!(in_review_count_fmt), count = proposals.len());
    let button = pill_button(ui, Some(IconKind::Route), &label, true, theme);
    egui::Popup::menu(&button).show(|ui| {
        ui.set_max_width(560.0);
        for proposal in proposals {
            ui.horizontal(|ui| {
                controls(ui, proposal, theme, actions);
                let file = RichText::new(proposal.file.as_str()).monospace();
                ui.add(Label::new(file.color(theme.text)).truncate());
            });
        }
    });
}
