use crate::icons::{IconKind, paint_icon};
use crate::theme::{Theme, cr, with_alpha};
use crate::widgets::{badge, card, empty_state, meta, pill_button, section_header};
use crate::{UiEvent, labels, tr};
use awp_core::{
    AnyEntityId, Phase, Route, RouteAction, Skill, SkillId, Workflow, WorkflowId, WorkflowStep,
    WorkspaceSnapshot,
};
use egui::{
    Align2, Color32, CursorIcon, FontId, Pos2, Rect, Response, RichText, Sense, Stroke, Ui, Vec2,
};

const RAIL_WIDTH: f32 = 34.0;
const NODE_RADIUS: f32 = 12.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RailScope {
    Skill(SkillId),
    Workflow(WorkflowId),
}

pub fn workflow_rail(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    scope: &RailScope,
    theme: &Theme,
) -> Option<UiEvent> {
    let shown = match scope {
        RailScope::Skill(id) => snapshot
            .skill(id)
            .map(|skill| skill_rail(ui, snapshot, skill, theme)),
        RailScope::Workflow(id) => snapshot
            .workflow(id)
            .map(|workflow| process_rail(ui, snapshot, workflow, theme)),
    };
    shown.unwrap_or_else(|| {
        empty_state(
            ui,
            IconKind::Workflow,
            tr!(missing_scope),
            tr!(missing_scope_hint),
            theme,
        );
        None
    })
}

fn skill_rail(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    skill: &Skill,
    theme: &Theme,
) -> Option<UiEvent> {
    if skill.phases.is_empty() && skill.routes.is_empty() {
        empty_state(
            ui,
            IconKind::Workflow,
            tr!(no_phases),
            tr!(no_phases_hint),
            theme,
        );
        return None;
    }
    let mut event = None;
    if !skill.phases.is_empty() {
        section_header(
            ui,
            IconKind::Workflow,
            tr!(phases),
            Some(skill.phases.len()),
            theme,
        );
        let mut phases: Vec<_> = skill.phases.iter().collect();
        phases.sort_by_key(|phase| phase.order);
        for (index, phase) in phases.iter().enumerate() {
            let last = index + 1 == phases.len();
            let response = rail_row(ui, phase.order, theme.accent, last, theme, |ui| {
                phase_body(ui, phase, theme)
            });
            if response.clicked() {
                event = Some(UiEvent::Reveal(phase.span.clone()));
            }
        }
    }
    if !skill.routes.is_empty() {
        if !skill.phases.is_empty() {
            ui.add_space(6.0);
        }
        section_header(
            ui,
            IconKind::Route,
            tr!(routes),
            Some(skill.routes.len()),
            theme,
        );
        for route in &skill.routes {
            event = route_row(ui, snapshot, route, theme).or(event);
        }
    }
    event
}

fn phase_body(ui: &mut Ui, phase: &Phase, theme: &Theme) {
    ui.label(
        RichText::new(&phase.symbol)
            .size(13.0)
            .strong()
            .color(theme.text),
    );
    ui.label(RichText::new(&phase.instruction).color(theme.text_dim));
    if let Some(gate) = &phase.exit_gate {
        ui.horizontal_wrapped(|ui| {
            badge(ui, tr!(exit_gate), theme.ok, theme);
            ui.label(meta(gate, theme).color(theme.text));
        });
    }
}

fn route_color(action: RouteAction, theme: &Theme) -> Color32 {
    match action {
        RouteAction::Invoke => theme.accent,
        RouteAction::Consult => theme.accent2,
        RouteAction::TellUser => theme.warn,
    }
}

fn route_row(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    route: &Route,
    theme: &Theme,
) -> Option<UiEvent> {
    let target = snapshot
        .skill(&route.target)
        .map_or(route.target.as_str(), |skill| &skill.symbol);
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 26.0;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&route.when).color(theme.text));
            flow_arrow(ui, theme);
            badge(
                ui,
                labels::route_action(route.action),
                route_color(route.action, theme),
                theme,
            );
            pill_button(ui, Some(IconKind::Skill), target, false, theme)
                .clicked()
                .then(|| UiEvent::Select(route.target.clone().into()))
        })
        .inner
    })
}

fn flow_arrow(ui: &mut Ui, theme: &Theme) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(22.0, 14.0), Sense::hover());
    let stroke = Stroke::new(1.4_f32, theme.text_faint);
    let tip = rect.right_center() - Vec2::new(2.0, 0.0);
    let painter = ui.painter();
    painter.line_segment([rect.left_center(), tip], stroke);
    for side in [-3.5, 3.5] {
        painter.line_segment([tip, tip + Vec2::new(-4.5, side)], stroke);
    }
}

fn process_rail(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    workflow: &Workflow,
    theme: &Theme,
) -> Option<UiEvent> {
    let mut event = tenet_chips(ui, snapshot, workflow, theme);
    if workflow.steps.is_empty() {
        empty_state(
            ui,
            IconKind::Workflow,
            tr!(no_steps),
            tr!(no_steps_hint),
            theme,
        );
        return event;
    }
    section_header(
        ui,
        IconKind::Workflow,
        tr!(steps),
        Some(workflow.steps.len()),
        theme,
    );
    let mut steps: Vec<_> = workflow.steps.iter().collect();
    steps.sort_by_key(|step| step.order);
    for (index, step) in steps.iter().enumerate() {
        let following = steps.get(index + 1).map(|step| step.symbol.as_str());
        let color = if step.manual_gate {
            theme.warn
        } else {
            theme.accent
        };
        let mut chosen = None;
        let response = rail_row(ui, step.order, color, following.is_none(), theme, |ui| {
            chosen = step_body(ui, snapshot, step, following, theme);
        });
        if response.clicked() {
            event = Some(UiEvent::Reveal(step.span.clone()));
        }
        event = chosen.or(event);
    }
    event
}

fn step_body(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    step: &WorkflowStep,
    following: Option<&str>,
    theme: &Theme,
) -> Option<UiEvent> {
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(&step.title)
                .size(13.0)
                .strong()
                .color(theme.text),
        );
        if step.manual_gate {
            badge(ui, tr!(manual_gate), theme.warn, theme);
        }
    });
    let branches = !step.next.is_empty()
        && (step.next.len() > 1 || step.next.first().map(String::as_str) != following);
    if branches {
        ui.label(meta(
            format!(tr!(next_steps_fmt), steps = step.next.join(", ")),
            theme,
        ));
    }
    let target = step.skill.as_ref()?;
    let label = snapshot
        .skill(target)
        .map_or(target.as_str(), |skill| &skill.symbol);
    ui.spacing_mut().interact_size.y = 26.0;
    ui.horizontal(|ui| {
        badge(
            ui,
            labels::route_action(RouteAction::Invoke),
            theme.accent,
            theme,
        );
        pill_button(ui, Some(IconKind::Skill), label, false, theme).clicked()
    })
    .inner
    .then(|| UiEvent::Select(target.clone().into()))
}

fn tenet_chips(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    workflow: &Workflow,
    theme: &Theme,
) -> Option<UiEvent> {
    let premises = workflow.premises.iter().map(|id| {
        let label = snapshot.premise(id).map(|item| item.symbol.as_str());
        (AnyEntityId::from(id.clone()), label)
    });
    let principles = workflow.principles.iter().map(|id| {
        let label = snapshot.principle(id).map(|item| item.symbol.as_str());
        (AnyEntityId::from(id.clone()), label)
    });
    let tenets: Vec<_> = premises.chain(principles).collect();
    if tenets.is_empty() {
        return None;
    }
    let mut event = None;
    section_header(
        ui,
        IconKind::Lineage,
        tr!(tenets),
        Some(tenets.len()),
        theme,
    );
    ui.horizontal_wrapped(|ui| {
        for (id, label) in tenets {
            let icon = IconKind::for_symbol(id.kind());
            let label = label.unwrap_or(id.as_str());
            if pill_button(ui, Some(icon), label, false, theme).clicked() {
                event = Some(UiEvent::Select(id.clone()));
            }
        }
    });
    ui.add_space(6.0);
    event
}

fn rail_row(
    ui: &mut Ui,
    order: usize,
    color: Color32,
    last: bool,
    theme: &Theme,
    add_contents: impl FnOnce(&mut Ui),
) -> Response {
    let gap = 14.0;
    let top = ui.cursor().min;
    let width = ui.available_width();
    let marker_id = ui.next_auto_id().with(order);
    let content = ui
        .horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(RAIL_WIDTH);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                card(ui, theme, |ui| {
                    ui.set_width((width - RAIL_WIDTH - 26.0).max(80.0));
                    add_contents(ui);
                });
            });
        })
        .response
        .rect;
    let center = Pos2::new(top.x + NODE_RADIUS + 1.0, content.top() + 21.0);
    let marker = Rect::from_center_size(center, Vec2::splat(NODE_RADIUS * 2.0));
    let response = ui
        .interact(marker, marker_id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tr!(mode_source));
    let painter = ui.painter();
    if !last {
        let end = content.bottom() + gap + ui.spacing().item_spacing.y + 21.0 - NODE_RADIUS - 5.0;
        let stroke = Stroke::new(1.6_f32, with_alpha(color, 0.55));
        painter.vline(center.x, center.y + NODE_RADIUS + 3.0..=end, stroke);
        paint_icon(
            painter,
            Rect::from_center_size(Pos2::new(center.x, end - 1.0), Vec2::splat(11.0)),
            IconKind::ChevronDown,
            with_alpha(color, 0.8),
            1.6,
        );
    }
    painter.rect(
        marker,
        cr(NODE_RADIUS),
        with_alpha(color, if response.hovered() { 0.4 } else { 0.2 }),
        Stroke::new(1.5_f32, color),
        egui::StrokeKind::Inside,
    );
    painter.text(
        center,
        Align2::CENTER_CENTER,
        order,
        FontId::proportional(11.5),
        theme.text,
    );
    if !last {
        ui.add_space(gap);
    }
    response
}
