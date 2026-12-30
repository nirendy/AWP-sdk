use crate::facts::{Link, chips, fact, masonry, row};
use crate::icons::{IconKind, paint_icon};
use crate::standing::{Standing, standing_badges};
use crate::theme::{Theme, cr, with_alpha};
use crate::view_filter::{Index, ViewFilter};
use crate::widgets::{badge, badge_text, card, empty_state, pill_button};
use crate::{UiEvent, labels, tr_relations};
use awp_core::{
    PremiseId, RetirementReason, SoftwarePatch, SoftwarePatchFinding, SoftwarePatchScope,
    WorkspaceSnapshot, software_patch_findings,
};
use egui::{Label, Margin, RichText, Sense, Stroke, Ui, Vec2};

const CARD_WIDTH: f32 = 400.0;

#[derive(Clone, Copy)]
pub struct Retiring<'a> {
    pub today: &'a str,
    pub falsified: Option<&'a PremiseId>,
}

fn scope_name(snapshot: &WorkspaceSnapshot, patch: &SoftwarePatch) -> String {
    match &patch.scope {
        SoftwarePatchScope::Global => tr_relations!(scope_everywhere).to_owned(),
        SoftwarePatchScope::Project { project } => {
            let name = snapshot.project(project).map(|item| item.name.as_str());
            let name = name.unwrap_or(project.as_str());
            format!(tr_relations!(scope_project_fmt), name = name)
        }
        SoftwarePatchScope::Repo { repo } => {
            format!(tr_relations!(scope_repo_fmt), name = repo)
        }
    }
}

pub fn retirement_reason(
    snapshot: &WorkspaceSnapshot,
    patch: &SoftwarePatch,
    (finding, falsified): (&SoftwarePatchFinding, Option<&PremiseId>),
) -> String {
    let premise = patch.bug_premise.as_ref();
    let is_guess = premise.is_some() && premise == falsified && {
        let status = premise.and_then(|id| snapshot.premise(id));
        status.is_some_and(|item| item.status != awp_core::PremiseStatus::Falsified)
    };
    match finding.reason {
        RetirementReason::BugFalsified if is_guess => tr_relations!(retire_what_if).to_owned(),
        RetirementReason::BugFalsified => tr_relations!(retire_falsified).to_owned(),
        RetirementReason::BugRetired => tr_relations!(retire_retired).to_owned(),
        RetirementReason::ReviewOverdue => format!(
            tr_relations!(retire_overdue_fmt),
            date = patch.review_by.as_deref().unwrap_or_default()
        ),
    }
}

fn banner(ui: &mut Ui, reason: &str, theme: &Theme) {
    let color = theme.warn;
    let frame = egui::Frame::new()
        .fill(with_alpha(color, 0.14))
        .stroke(Stroke::new(1.0_f32, with_alpha(color, 0.5)))
        .corner_radius(cr(6.0))
        .inner_margin(Margin::symmetric(8, 5));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
            paint_icon(ui.painter(), rect, IconKind::Warning, color, 1.4);
            let title = RichText::new(tr_relations!(ready_to_retire)).strong();
            ui.label(title.color(badge_text(color, theme)));
            ui.add(Label::new(RichText::new(reason).color(theme.text)).wrap());
        });
    });
}

pub fn software_patch_card(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    patch: &SoftwarePatch,
    retiring: Retiring<'_>,
    theme: &Theme,
) -> Option<UiEvent> {
    let findings = software_patch_findings(snapshot, retiring.today, retiring.falsified);
    let finding = findings.iter().find(|item| item.id == patch.id);
    patch_card(ui, snapshot, (patch, finding), retiring, theme)
}

fn patch_card(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    (patch, finding): (&SoftwarePatch, Option<&SoftwarePatchFinding>),
    retiring: Retiring<'_>,
    theme: &Theme,
) -> Option<UiEvent> {
    let index = Index::new(snapshot);
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 24.0;
        let mut event = None;
        if let Some(finding) = finding {
            let reason = retirement_reason(snapshot, patch, (finding, retiring.falsified));
            banner(ui, &reason, theme);
        }
        ui.horizontal_wrapped(|ui| {
            let icon = Some(IconKind::Fix);
            if pill_button(ui, icon, &patch.name, false, theme).clicked() {
                event = Some(UiEvent::Select(patch.id.clone().into()));
            }
            standing_badges(ui, &Standing::from(patch), retiring.today, theme);
        });
        fact(
            ui,
            tr_relations!(patched_software),
            &patch.target_software,
            theme,
        );
        let scope = scope_name(snapshot, patch);
        fact(ui, tr_relations!(scope), &scope, theme);
        fact(ui, tr_relations!(why), &patch.why, theme);
        let until = patch.until.as_deref().unwrap_or(tr_relations!(no_until));
        fact(ui, tr_relations!(until_when), until, theme);
        event = premise_row(ui, snapshot, (patch, &index), retiring, theme).or(event);
        let review = patch.review_by.as_deref().unwrap_or_default();
        fact(ui, tr_relations!(review_by), review, theme);
        event
    })
}

fn premise_row(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    (patch, index): (&SoftwarePatch, &Index<'_>),
    retiring: Retiring<'_>,
    theme: &Theme,
) -> Option<UiEvent> {
    let Some(id) = &patch.bug_premise else {
        let missing = tr_relations!(no_bug);
        fact(ui, tr_relations!(bug_premise), missing, theme);
        return None;
    };
    let mut event = None;
    row(ui, tr_relations!(bug_premise), theme, |ui| {
        ui.horizontal_wrapped(|ui| {
            let link = Link::symbol(index, &id.clone().into());
            event = chips(ui, vec![link], theme);
            let Some(premise) = snapshot.premise(id) else {
                return;
            };
            let is_false = retiring.falsified == Some(id);
            let status = labels::tenet_status(premise.status);
            let color = crate::delivery_why::status_color(premise.status, theme);
            badge(ui, status, color, theme);
            let label = match is_false {
                true => tr_relations!(what_if_clear),
                false => tr_relations!(what_if),
            };
            let icon = Some(IconKind::WhatIf);
            if pill_button(ui, icon, label, is_false, theme).clicked() {
                event = Some(UiEvent::Falsify((!is_false).then(|| id.clone())));
            }
        });
        if let Some(premise) = snapshot.premise(id) {
            let text = RichText::new(&premise.statement).color(theme.text_dim);
            ui.add(Label::new(text).wrap());
        }
    });
    event
}

pub fn software_patches_view(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: ViewFilter<'_>,
    retiring: Retiring<'_>,
    theme: &Theme,
) -> Option<UiEvent> {
    let findings = software_patch_findings(snapshot, retiring.today, retiring.falsified);
    let patches = snapshot.software_patches.iter();
    let kept = patches.filter(|patch| {
        let scope = snapshot.patch_owner(patch);
        filter.holds(patch.id.as_str(), &scope)
    });
    let finding_of = |patch: &SoftwarePatch| findings.iter().find(|item| item.id == patch.id);
    let mut kept: Vec<_> = kept.map(|patch| (patch, finding_of(patch))).collect();
    kept.sort_by_key(|(_, finding)| finding.is_none());
    if kept.is_empty() {
        let (title, hint) = (tr_relations!(no_software), tr_relations!(no_software_hint));
        empty_state(ui, IconKind::Fix, title, hint, theme);
        return None;
    }
    masonry(ui, (kept.len(), CARD_WIDTH), |ui, place| {
        let event = patch_card(ui, snapshot, kept[place], retiring, theme);
        ui.add_space(4.0);
        event
    })
}
