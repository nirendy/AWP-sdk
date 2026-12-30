use crate::icons::{IconKind, paint_icon};
use crate::lineage_scene::{impact_badges, impact_color};
use crate::overlay_records::Records;
use crate::scope_cards::{add_ons, composition_card};
use crate::theme::{Theme, cr, lerp_color, with_alpha};
use crate::view_filter::{Index, ViewFilter};
use crate::widgets::{
    NavItem, badge, card, elided, empty_state, meta, paint_left, pill_button, section_header,
    segment_rects, sidebar_nav_row, token_meter, token_stack,
};
use crate::{UiEvent, labels, tr, tr_views};
use awp_core::{
    AnyEntityId, FalsificationReport, ImpactSeverity, Loadout, LoadoutId, LoadoutMatrixRow,
    Premise, PremiseId, PrincipleCoverage, PrincipleId, ProfileId, SkillId, WorkspaceSnapshot,
};
use egui::{
    Color32, CursorIcon, FontId, Painter, Pos2, Rect, RichText, Role, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo,
};
use std::collections::HashSet;

const LABEL_WIDTH: f32 = 190.0;
const COLUMN_WIDTH: f32 = 92.0;
const ROW_HEIGHT: f32 = 26.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadoutScope {
    Loadout(LoadoutId),
    Profile(ProfileId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SkillCost {
    id: SkillId,
    label: String,
    pub tokens: Option<(usize, usize)>,
}

pub fn loadout_panel(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    scope: &LoadoutScope,
    falsified: Option<&PremiseId>,
    theme: &Theme,
) -> Option<UiEvent> {
    let (loadouts, budget) = scoped_loadouts(snapshot, scope);
    let mut event = None;
    if let LoadoutScope::Profile(id) = scope
        && let Some(profile) = snapshot.profile(id)
        && !profile.add_ons.is_empty()
    {
        let records = Records::new(snapshot, ViewFilter::everything());
        event = card(ui, theme, |ui| {
            section_header(
                ui,
                IconKind::Profile,
                tr_views!(direct_add_ons),
                Some(profile.add_ons.len()),
                theme,
            );
            ui.label(meta(tr_views!(loadout_tokens_only), theme));
            add_ons(ui, &records, &profile.add_ons, theme)
        });
        if loadouts.is_empty() {
            return event;
        }
    }
    if loadouts.is_empty() {
        empty_state(
            ui,
            IconKind::Loadout,
            tr!(missing_scope),
            tr!(missing_scope_hint),
            theme,
        );
        return None;
    }
    let costs = skill_costs(snapshot, &loadouts);
    event = cost_card(ui, &costs, budget, theme).or(event);
    for loadout in &loadouts {
        event = composition_card(ui, loadout, snapshot, theme).or(event);
    }
    let report = falsified.and_then(|id| snapshot.falsification_for(id));
    let mut used = HashSet::new();
    for loadout in &loadouts {
        let rows = used_rows(snapshot.loadout_matrix(&loadout.id));
        used.extend(rows.iter().map(|row| row.principle_id.clone()));
        let clicked = card(ui, theme, |ui| {
            ui.set_width(ui.available_width());
            section_header(
                ui,
                IconKind::Principle,
                tr!(shared_principles),
                Some(rows.len()),
                theme,
            );
            if loadouts.len() > 1 {
                ui.label(meta(&loadout.symbol, theme));
            }
            matrix(ui, snapshot, loadout, &rows, report, theme)
        });
        event = clicked.or(event);
    }
    let premises: Vec<_> = snapshot
        .premises
        .iter()
        .filter(|premise| {
            falsified == Some(&premise.id)
                || snapshot.principles.iter().any(|principle| {
                    used.contains(&principle.id) && principle.from.contains(&premise.id)
                })
        })
        .collect();
    let clicked = card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        section_header(
            ui,
            IconKind::WhatIf,
            tr!(dock_what_if),
            Some(premises.len()),
            theme,
        );
        ui.label(meta(tr!(what_if_hint), theme));
        premise_bars(ui, snapshot, premises, falsified, theme)
    });
    clicked.or(event)
}

fn scoped_loadouts<'a>(
    snapshot: &'a WorkspaceSnapshot,
    scope: &LoadoutScope,
) -> (Vec<&'a Loadout>, Option<usize>) {
    match scope {
        LoadoutScope::Loadout(id) => {
            let budget = snapshot
                .profiles
                .iter()
                .filter(|profile| profile.loadouts.contains(id))
                .filter_map(|profile| profile.always_on_budget)
                .min();
            (snapshot.loadout(id).into_iter().collect(), budget)
        }
        LoadoutScope::Profile(id) => snapshot.profile(id).map_or_else(Default::default, |item| {
            let loadouts = item
                .loadouts
                .iter()
                .filter_map(|id| snapshot.loadout(id))
                .collect();
            (loadouts, item.always_on_budget)
        }),
    }
}

pub(crate) fn skill_costs(snapshot: &WorkspaceSnapshot, loadouts: &[&Loadout]) -> Vec<SkillCost> {
    snapshot
        .loadout_skills(loadouts.iter().copied())
        .into_iter()
        .map(|(loadout, id)| SkillCost {
            id: id.clone(),
            label: skill_label(snapshot, id).to_owned(),
            tokens: snapshot
                .compiled_skill_in_loadout(id, &loadout.id)
                .or_else(|| snapshot.compiled_skill(id))
                .map(|skill| (skill.budget.trigger_tokens, skill.budget.body_tokens)),
        })
        .collect()
}

fn skill_label<'a>(snapshot: &'a WorkspaceSnapshot, id: &'a SkillId) -> &'a str {
    snapshot
        .skill(id)
        .map_or(id.as_str(), |skill| skill.symbol.as_str())
}

fn principle_label<'a>(snapshot: &'a WorkspaceSnapshot, id: &'a PrincipleId) -> &'a str {
    snapshot
        .principle(id)
        .map_or(id.as_str(), |principle| principle.symbol.as_str())
}

fn cost_card(
    ui: &mut Ui,
    costs: &[SkillCost],
    budget: Option<usize>,
    theme: &Theme,
) -> Option<UiEvent> {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        section_header(
            ui,
            IconKind::Loadout,
            tr!(always_on),
            Some(costs.len()),
            theme,
        );
        if costs.is_empty() {
            empty_state(
                ui,
                IconKind::Skill,
                tr!(no_loadout_skills),
                tr!(no_loadout_skills_hint),
                theme,
            );
            return None;
        }
        let measured = costs.iter().filter_map(|cost| cost.tokens);
        let trigger = measured.clone().map(|tokens| tokens.0).sum();
        let body = measured.clone().map(|tokens| tokens.1).sum();
        let label = if budget.is_some() {
            tr!(budget)
        } else {
            tr!(no_budget)
        };
        token_meter(ui, label, trigger, budget, theme);
        token_stack(ui, tr!(total_tokens), trigger, body, None, theme);
        ui.add_space(4.0);
        let widest = measured
            .map(|tokens| tokens.0 + tokens.1)
            .max()
            .unwrap_or(1);
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut event = None;
        for cost in costs {
            if cost_row(ui, cost, widest, theme) {
                event = Some(UiEvent::Select(cost.id.clone().into()));
            }
        }
        event
    })
}

fn bar_row(
    ui: &mut Ui,
    label: &str,
    trailing: &str,
    active: bool,
    theme: &Theme,
) -> (egui::Response, Rect) {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(160.0), ROW_HEIGHT),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), active, label));
    let painter = ui.painter();
    if active || response.hovered() || response.has_focus() {
        let fill = if active { theme.danger } else { theme.neutral };
        painter.rect_filled(rect, cr(6.0), with_alpha(fill, 0.16));
    }
    let label_width = (rect.width() * 0.32).clamp(70.0, LABEL_WIDTH);
    let center = rect.center().y;
    let text = elided(
        painter,
        label,
        FontId::proportional(12.0),
        theme.text,
        label_width - 12.0,
    );
    paint_left(painter, Pos2::new(rect.left() + 6.0, center), text);
    let trailing =
        painter.layout_no_wrap(trailing.to_owned(), FontId::monospace(11.0), theme.text_dim);
    let right = rect.right() - 6.0;
    let trailing_width = trailing.size().x;
    paint_left(painter, Pos2::new(right - trailing_width, center), trailing);
    let track = Rect::from_min_max(
        Pos2::new(rect.left() + label_width, center - 4.0),
        Pos2::new(
            (right - trailing_width.max(72.0) - 10.0).max(rect.left() + label_width + 8.0),
            center + 4.0,
        ),
    );
    painter.rect_filled(track, cr(4.0), theme.bg_bottom);
    (response.on_hover_cursor(CursorIcon::PointingHand), track)
}

fn paint_segments(
    painter: &Painter,
    track: Rect,
    values: [usize; 2],
    colors: [Color32; 2],
    scale: usize,
) {
    for (rect, color) in segment_rects(track, &values, scale).into_iter().zip(colors) {
        if rect.width() > 0.0 {
            painter.rect_filled(rect, cr(2.0), color);
        }
    }
}

fn cost_row(ui: &mut Ui, cost: &SkillCost, widest: usize, theme: &Theme) -> bool {
    let trailing = match cost.tokens {
        Some((trigger, body)) => format!("{trigger} + {body}"),
        None => tr!(unmeasured).to_owned(),
    };
    let (response, track) = bar_row(ui, &cost.label, &trailing, false, theme);
    let (trigger, body) = cost.tokens.unwrap_or_default();
    paint_segments(
        ui.painter(),
        track,
        [trigger, body],
        [theme.accent, theme.accent2],
        widest,
    );
    response.clicked()
}

fn used_rows(rows: Vec<LoadoutMatrixRow>) -> Vec<LoadoutMatrixRow> {
    let sharing = |row: &LoadoutMatrixRow| {
        row.skill_states
            .iter()
            .filter(|(_, state)| {
                matches!(state, PrincipleCoverage::Bundle | PrincipleCoverage::Direct)
            })
            .count()
    };
    let mut rows: Vec<_> = rows
        .into_iter()
        .filter(|row| {
            row.skill_states
                .iter()
                .any(|(_, state)| *state != PrincipleCoverage::None)
        })
        .collect();
    rows.sort_by_key(|row| std::cmp::Reverse(sharing(row)));
    rows
}

fn severity_of(report: Option<&FalsificationReport>, id: &AnyEntityId) -> Option<ImpactSeverity> {
    report?
        .items
        .iter()
        .find(|item| &item.id == id)
        .map(|item| item.severity)
}

fn matrix(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    loadout: &Loadout,
    rows: &[LoadoutMatrixRow],
    report: Option<&FalsificationReport>,
    theme: &Theme,
) -> Option<UiEvent> {
    let Some(first) = rows.first() else {
        empty_state(
            ui,
            IconKind::Principle,
            tr!(no_shared_principles),
            tr!(no_shared_principles_hint),
            theme,
        );
        return None;
    };
    let mut event = None;
    ScrollArea::horizontal()
        .id_salt(loadout.id.as_str())
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.horizontal(|ui| {
                ui.allocate_exact_size(Vec2::new(LABEL_WIDTH, ROW_HEIGHT), Sense::hover());
                for (skill, _) in &first.skill_states {
                    let id = AnyEntityId::from(skill.clone());
                    let label = skill_label(snapshot, skill);
                    let tint = severity_of(report, &id);
                    if matrix_label(ui, label, COLUMN_WIDTH, true, tint, theme) {
                        event = Some(UiEvent::Select(id));
                    }
                }
            });
            for row in rows {
                ui.horizontal(|ui| {
                    let id = AnyEntityId::from(row.principle_id.clone());
                    let label = principle_label(snapshot, &row.principle_id);
                    let tint = severity_of(report, &id);
                    if matrix_label(ui, label, LABEL_WIDTH, false, tint, theme) {
                        event = Some(UiEvent::Select(id));
                    }
                    for (skill, state) in &row.skill_states {
                        let hint = format!(
                            tr!(matrix_cell_fmt),
                            principle = label,
                            skill = skill_label(snapshot, skill),
                            coverage = labels::coverage(*state)
                        );
                        matrix_cell(ui, *state, &hint, tint, theme);
                    }
                });
            }
        });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        for state in [
            PrincipleCoverage::Direct,
            PrincipleCoverage::Bundle,
            PrincipleCoverage::Excluded,
            PrincipleCoverage::None,
        ] {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
            paint_coverage(ui.painter(), rect.center(), state, None, theme);
            ui.label(meta(labels::coverage(state), theme));
        }
    });
    event
}

fn matrix_label(
    ui: &mut Ui,
    label: &str,
    width: f32,
    centered: bool,
    tint: Option<ImpactSeverity>,
    theme: &Theme,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, ROW_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Link, ui.is_enabled(), label));
    let color = match tint {
        Some(severity) => impact_color(severity, theme),
        None if response.hovered() || response.has_focus() => theme.accent,
        None if centered => theme.text_dim,
        None => theme.text,
    };
    let painter = ui.painter();
    let galley = elided(
        painter,
        label,
        FontId::proportional(12.0),
        color,
        width - 12.0,
    );
    let left = if centered {
        rect.center().x - galley.size().x * 0.5
    } else {
        rect.left() + 6.0
    };
    paint_left(painter, Pos2::new(left, rect.center().y), galley);
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(label)
        .clicked()
}

fn matrix_cell(
    ui: &mut Ui,
    state: PrincipleCoverage,
    hint: &str,
    tint: Option<ImpactSeverity>,
    theme: &Theme,
) {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(COLUMN_WIDTH, ROW_HEIGHT), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, hint));
    let fill = if response.hovered() {
        theme.surface_hi
    } else {
        with_alpha(theme.surface_hi, 0.45)
    };
    ui.painter().rect_filled(rect.shrink(1.0), cr(4.0), fill);
    paint_coverage(ui.painter(), rect.center(), state, tint, theme);
    response.on_hover_text(hint);
}

fn paint_coverage(
    painter: &Painter,
    center: Pos2,
    state: PrincipleCoverage,
    tint: Option<ImpactSeverity>,
    theme: &Theme,
) {
    let tinted = |color| tint.map_or(color, |severity| impact_color(severity, theme));
    match state {
        PrincipleCoverage::Direct => {
            painter.circle_filled(center, 5.0, tinted(theme.accent));
        }
        PrincipleCoverage::Bundle => {
            painter.circle_stroke(center, 4.2, Stroke::new(2.0_f32, tinted(theme.accent2)));
        }
        PrincipleCoverage::Excluded => paint_icon(
            painter,
            Rect::from_center_size(center, Vec2::splat(14.0)),
            IconKind::Close,
            theme.text_dim,
            1.8,
        ),
        PrincipleCoverage::None => {
            painter.circle_filled(center, 1.6, theme.text_faint);
        }
    }
}

fn impact_counts(snapshot: &WorkspaceSnapshot, id: &PremiseId) -> (usize, usize) {
    snapshot
        .falsification_for(id)
        .map_or((0, 0), |report| (report.falls_count, report.weakened_count))
}

fn premise_bars(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    premises: Vec<&Premise>,
    falsified: Option<&PremiseId>,
    theme: &Theme,
) -> Option<UiEvent> {
    if premises.is_empty() {
        empty_state(
            ui,
            IconKind::Premise,
            tr!(no_premises),
            tr!(no_premises_hint),
            theme,
        );
        return None;
    }
    let mut rows: Vec<_> = premises
        .into_iter()
        .map(|premise| (premise, impact_counts(snapshot, &premise.id)))
        .collect();
    rows.sort_by_key(|(_, counts)| std::cmp::Reverse(*counts));
    let widest = rows
        .iter()
        .map(|(_, (falls, weakened))| falls + weakened)
        .max()
        .unwrap_or(1);
    ui.spacing_mut().item_spacing.y = 2.0;
    let mut event = None;
    for (premise, (falls, weakened)) in rows {
        let active = falsified == Some(&premise.id);
        let counts = format!("{falls} / {weakened}");
        let (response, track) = bar_row(ui, &premise.symbol, &counts, active, theme);
        paint_segments(
            ui.painter(),
            track,
            [falls, weakened],
            [theme.danger, theme.warn],
            widest,
        );
        if active {
            ui.painter().rect_stroke(
                response.rect,
                cr(6.0),
                Stroke::new(1.0_f32, with_alpha(theme.danger, 0.7)),
                StrokeKind::Inside,
            );
        }
        let response = response.on_hover_ui(|ui| {
            ui.label(RichText::new(&premise.statement).color(theme.text));
            ui.horizontal(|ui| impact_badges(ui, falls, weakened, theme));
        });
        if response.clicked() {
            event = Some(UiEvent::Falsify((!active).then(|| premise.id.clone())));
        }
    }
    event
}

pub fn what_if_panel(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: ViewFilter<'_>,
    falsified: Option<&PremiseId>,
    theme: &Theme,
) -> Option<UiEvent> {
    let index = Index::new(snapshot);
    let is_kept = |premise: &&Premise| {
        let id = premise.id.clone().into();
        (filter.keep)(&index.scope(&id, &premise.span.file))
    };
    let premises: Vec<_> = snapshot.premises.iter().filter(is_kept).collect();
    if ui.available_width() < 520.0 {
        let chosen = premise_bars(ui, snapshot, premises, falsified, theme);
        return impact_list(ui, snapshot, falsified, theme).or(chosen);
    }
    ui.columns(2, |columns| {
        let chosen = ScrollArea::vertical()
            .id_salt("what-if-premises")
            .auto_shrink([false, true])
            .show(&mut columns[0], |ui| {
                premise_bars(ui, snapshot, premises, falsified, theme)
            })
            .inner;
        let selected = ScrollArea::vertical()
            .id_salt("what-if-impact")
            .auto_shrink([false, true])
            .show(&mut columns[1], |ui| {
                impact_list(ui, snapshot, falsified, theme)
            })
            .inner;
        selected.or(chosen)
    })
}

fn impact_list(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    falsified: Option<&PremiseId>,
    theme: &Theme,
) -> Option<UiEvent> {
    let Some(premise) = falsified.and_then(|id| snapshot.premise(id)) else {
        empty_state(
            ui,
            IconKind::WhatIf,
            tr!(select_premise),
            tr!(select_premise_hint),
            theme,
        );
        return None;
    };
    let mut event = None;
    ui.spacing_mut().interact_size.y = 26.0;
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(&premise.symbol)
                .size(13.0)
                .strong()
                .color(theme.text),
        );
        badge(ui, tr!(marked_false), theme.danger, theme);
        if pill_button(
            ui,
            Some(IconKind::Close),
            tr!(clear_falsification),
            false,
            theme,
        )
        .clicked()
        {
            event = Some(UiEvent::Falsify(None));
        }
    });
    ui.label(meta(&premise.statement, theme));
    let items = snapshot
        .falsification_for(&premise.id)
        .map_or(&[][..], |report| report.items.as_slice());
    if items.is_empty() {
        empty_state(
            ui,
            IconKind::Check,
            tr!(no_impact),
            tr!(no_impact_hint),
            theme,
        );
        return event;
    }
    ui.spacing_mut().item_spacing.y = 2.0;
    for severity in [ImpactSeverity::Falls, ImpactSeverity::Weakened] {
        let group: Vec<_> = items
            .iter()
            .filter(|item| item.severity == severity)
            .collect();
        if group.is_empty() {
            continue;
        }
        let color = impact_color(severity, theme);
        ui.horizontal(|ui| {
            badge(ui, labels::impact(severity), color, theme);
            ui.label(meta(group.len().to_string(), theme));
        });
        for item in group {
            let row = NavItem {
                icon: IconKind::for_symbol(item.kind),
                label: &item.label,
                trailing: Some(labels::symbol_kind(item.kind).to_owned()),
                active: false,
                indent: 0,
            };
            let id = ui.make_persistent_id(("impact", item.id.as_str()));
            let response = sidebar_nav_row(ui, id, row, theme);
            let edge = Rect::from_min_size(
                response.rect.min + Vec2::new(0.0, 6.0),
                Vec2::new(3.0, response.rect.height() - 12.0),
            );
            ui.painter()
                .rect_filled(edge, cr(1.5), lerp_color(theme.surface, color, 0.9));
            if response.clicked() {
                event = Some(UiEvent::Select(item.id.clone()));
            }
        }
    }
    event
}
