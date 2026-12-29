use crate::icons::{IconKind, icon_button, paint_icon};
use crate::lineage_layout::{Edge, Lineage, LineageScope, Node, Trace};
use crate::theme::{Theme, cr, lerp_color, with_alpha};
use crate::widgets::{
    badge, badge_text, elided, empty_state, meta, paint_badge, paint_left, pill_button,
};
use crate::{UiEvent, labels, tr};
use awp_core::{
    AnyEntityId, FalsificationReport, FramingMode, GroundingMode, ImpactSeverity, PremiseId,
    SymbolKind, WorkspaceSnapshot,
};
use egui::emath::TSTransform;
use egui::epaint::CubicBezierShape;
use egui::{
    Align, Align2, Color32, CursorIcon, FontId, Layout, Painter, Pos2, Rect, Response, RichText,
    Role, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo,
};
use std::collections::HashMap;

const HEADER_HEIGHT: f32 = 30.0;
const FOOTER_HEIGHT: f32 = 44.0;
const ZOOM_RANGE: (f32, f32) = (0.35, 3.0);

#[derive(Debug, Clone, PartialEq)]
pub struct LineageState {
    pub pan: Vec2,
    pub zoom: f32,
    pub traced: Option<AnyEntityId>,
}

impl Default for LineageState {
    fn default() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.0,
            traced: None,
        }
    }
}

impl LineageState {
    pub fn reset_view(&mut self) {
        self.pan = Vec2::ZERO;
        self.zoom = 1.0;
    }

    pub(crate) fn transform(&self, view: Rect, graph: Rect) -> TSTransform {
        let fit = (view.width() / graph.width().max(1.0))
            .min(view.height() / graph.height().max(1.0))
            .clamp(0.55, 1.15);
        let scale = fit * self.zoom.clamp(ZOOM_RANGE.0, ZOOM_RANGE.1);
        let visible = (graph.size() * fit).min(view.size()) / fit;
        let focus = graph.min + visible * 0.5;
        TSTransform::new(
            view.center().to_vec2() + self.pan - focus.to_vec2() * scale,
            scale,
        )
    }

    pub(crate) fn zoom_at(&mut self, pointer: Pos2, factor: f32, view: Rect, graph: Rect) {
        let anchor = self.transform(view, graph).inverse() * pointer;
        self.zoom = (self.zoom * factor).clamp(ZOOM_RANGE.0, ZOOM_RANGE.1);
        self.pan += pointer - self.transform(view, graph) * anchor;
    }
}

struct Scene<'a> {
    snapshot: &'a WorkspaceSnapshot,
    lineage: Lineage,
    trace: Option<Trace>,
    falsified: Option<&'a PremiseId>,
    impact: HashMap<&'a AnyEntityId, ImpactSeverity>,
    theme: &'a Theme,
}

pub fn lineage_canvas(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    scope: &LineageScope,
    falsified: Option<&PremiseId>,
    state: &mut LineageState,
    theme: &Theme,
) -> Option<UiEvent> {
    let lineage = Lineage::new(snapshot, scope);
    if lineage.nodes.is_empty() {
        empty_state(
            ui,
            IconKind::Lineage,
            tr!(no_edges),
            tr!(no_edges_hint),
            theme,
        );
        return None;
    }
    let traced = state.traced.as_ref().and_then(|id| lineage.find(id));
    let scene = Scene {
        snapshot,
        trace: traced.map(|index| lineage.trace(index)),
        lineage,
        falsified,
        impact: falsified
            .and_then(|id| snapshot.falsification_for(id))
            .map(impact_by_id)
            .unwrap_or_default(),
        theme,
    };
    let available = ui.available_size();
    let height = if available.y.is_finite() {
        available.y.max(240.0)
    } else {
        480.0
    };
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(available.x.max(240.0), height),
        Sense::click_and_drag(),
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, tr!(rail_lineage)));
    let view = Rect::from_min_max(
        rect.min + Vec2::new(20.0, HEADER_HEIGHT),
        rect.max - Vec2::new(20.0, FOOTER_HEIGHT),
    );
    let graph = scene.lineage.bounds();
    navigate(ui, &response, state, view, graph);
    let transform = state.transform(view, graph);
    let hovered = response
        .hover_pos()
        .filter(|_| !response.dragged())
        .and_then(|pos| scene.lineage.hit(transform.inverse() * pos));

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, cr(10.0), with_alpha(theme.bg_bottom, 0.6));
    scene.paint_grid(&painter, rect, &transform);
    for (index, edge) in scene.lineage.edges.iter().enumerate() {
        scene.paint_edge(&painter, index, edge, &transform);
    }
    for index in 0..scene.lineage.nodes.len() {
        scene.paint_node(&painter, index, hovered == Some(index), &transform);
    }
    scene.paint_headers(&painter, rect, &transform);
    painter.rect_stroke(
        rect,
        cr(10.0),
        Stroke::new(1.0_f32, theme.stroke),
        StrokeKind::Inside,
    );

    let mut event = None;
    if let Some(index) = hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        scene.tooltip(ui, &response, &scene.lineage.nodes[index]);
    }
    if response.double_clicked()
        && let Some(index) = hovered
    {
        let id = scene.lineage.nodes[index].id.clone();
        event = Some(match &id {
            AnyEntityId::Premise(premise) => UiEvent::Falsify(scene.toggled(premise)),
            _ => UiEvent::Select(id.clone()),
        });
        state.traced = Some(id);
    } else if response.clicked() {
        state.traced = hovered
            .map(|index| scene.lineage.nodes[index].id.clone())
            .filter(|id| state.traced.as_ref() != Some(id));
    }
    let footer = Rect::from_min_max(
        Pos2::new(rect.left() + 10.0, rect.bottom() - FOOTER_HEIGHT),
        rect.max - Vec2::new(10.0, 6.0),
    );
    let action = scene.footer(ui, footer, state);
    event.or(action)
}

fn impact_by_id(report: &FalsificationReport) -> HashMap<&AnyEntityId, ImpactSeverity> {
    report
        .items
        .iter()
        .map(|item| (&item.id, item.severity))
        .collect()
}

fn navigate(ui: &Ui, response: &Response, state: &mut LineageState, view: Rect, graph: Rect) {
    if response.dragged() {
        state.pan += response.drag_delta();
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    }
    if let Some(pointer) = response.hover_pos() {
        let factor = ui.input_mut(|input| {
            let scroll = std::mem::take(&mut input.smooth_scroll_delta);
            input.zoom_delta() * (scroll.y / 320.0).exp()
        });
        if factor != 1.0 {
            state.zoom_at(pointer, factor, view, graph);
        }
    }
}

pub(crate) fn impact_color(severity: ImpactSeverity, theme: &Theme) -> Color32 {
    match severity {
        ImpactSeverity::Falls => theme.danger,
        ImpactSeverity::Weakened => theme.warn,
    }
}

fn scaled_font(size: f32, scale: f32) -> FontId {
    FontId::proportional((size * scale * 2.0).round().max(2.0) * 0.5)
}

fn grounding_label(grounding: GroundingMode) -> &'static str {
    match grounding {
        GroundingMode::All => tr!(all_grounding),
        GroundingMode::Any => tr!(any_grounding),
    }
}

impl Scene<'_> {
    fn toggled(&self, premise: &PremiseId) -> Option<PremiseId> {
        (self.falsified != Some(premise)).then(|| premise.clone())
    }

    fn is_false(&self, id: &AnyEntityId) -> bool {
        matches!(id, AnyEntityId::Premise(premise) if self.falsified == Some(premise))
    }

    fn tint(&self, id: &AnyEntityId) -> Option<Color32> {
        if self.is_false(id) {
            Some(self.theme.danger)
        } else {
            self.impact
                .get(id)
                .map(|&severity| impact_color(severity, self.theme))
        }
    }

    fn color(&self, kind: SymbolKind) -> Color32 {
        match kind {
            SymbolKind::Premise => self.theme.accent2,
            SymbolKind::Outcome => self.theme.ok,
            _ => self.theme.accent,
        }
    }

    fn paint_grid(&self, painter: &Painter, rect: Rect, transform: &TSTransform) {
        let mut step = 32.0 * transform.scaling;
        while step < 18.0 {
            step *= 2.0;
        }
        let color = with_alpha(self.theme.text_faint, 0.16);
        let start = |edge: f32, origin: f32| edge + (origin - edge).rem_euclid(step);
        let mut x = start(rect.left(), transform.translation.x);
        while x < rect.right() {
            let mut y = start(rect.top(), transform.translation.y);
            while y < rect.bottom() {
                painter.circle_filled(Pos2::new(x, y), 0.9, color);
                y += step;
            }
            x += step;
        }
    }

    fn paint_headers(&self, painter: &Painter, rect: Rect, transform: &TSTransform) {
        let strip = Rect::from_min_size(rect.min, Vec2::new(rect.width(), HEADER_HEIGHT - 4.0));
        painter.rect_filled(strip, cr(10.0), with_alpha(self.theme.surface, 0.92));
        for (column, title) in [tr!(premises), tr!(principles), tr!(outcomes)]
            .into_iter()
            .enumerate()
        {
            let nodes = self
                .lineage
                .nodes
                .iter()
                .filter(|node| node.column == column);
            let Some(node) = nodes.clone().next() else {
                continue;
            };
            let center = Pos2::new((*transform * node.rect).center().x, strip.center().y);
            let mut text = String::from(title);
            text.push_str(" · ");
            text.push_str(&nodes.count().to_string());
            painter.text(
                center,
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(11.5),
                self.theme.text_dim,
            );
        }
    }

    fn paint_edge(&self, painter: &Painter, index: usize, edge: &Edge, transform: &TSTransform) {
        let nodes = &self.lineage.nodes;
        let from = *transform * nodes[edge.from].rect.right_center();
        let to = *transform * nodes[edge.to].rect.left_center();
        if !Rect::from_two_pos(from, to)
            .expand(2.0)
            .intersects(painter.clip_rect())
        {
            return;
        }
        let traced = self
            .trace
            .as_ref()
            .map(|trace| trace.edges.contains(&index));
        let tint = self
            .tint(&nodes[edge.from].id)
            .and_then(|_| self.tint(&nodes[edge.to].id));
        let (color, width) = match (tint, traced) {
            (Some(color), _) => (color, 2.0),
            (None, Some(true)) => (self.theme.accent, 2.0),
            (None, _) => (
                lerp_color(self.theme.stroke, self.theme.text_dim, 0.45),
                1.3,
            ),
        };
        let fade = if traced == Some(false) { 0.18 } else { 0.9 };
        let stroke = Stroke::new(
            width * transform.scaling.clamp(0.6, 1.6),
            with_alpha(color, fade),
        );
        let bend = Vec2::new((to.x - from.x).abs() * 0.5, 0.0);
        let curve = CubicBezierShape::from_points_stroke(
            [from, from + bend, to - bend, to],
            false,
            Color32::TRANSPARENT,
            stroke,
        );
        if edge.grounding == GroundingMode::Any {
            painter.extend(Shape::dashed_line(
                &curve.flatten(Some(0.2)),
                stroke,
                6.0,
                4.0,
            ));
        } else {
            painter.add(curve);
        }
        painter.circle_filled(to, stroke.width * 1.5, stroke.color);
    }

    fn paint_node(&self, painter: &Painter, index: usize, hovered: bool, transform: &TSTransform) {
        let theme = self.theme;
        let node = &self.lineage.nodes[index];
        let rect = *transform * node.rect;
        if !rect.expand(24.0).intersects(painter.clip_rect()) {
            return;
        }
        let scale = transform.scaling;
        let mut painter = painter.clone();
        if self
            .trace
            .as_ref()
            .is_some_and(|trace| !trace.nodes.contains(&index))
        {
            painter.multiply_opacity(0.32);
        }
        let color = self.color(node.id.kind());
        let tint = self.tint(&node.id);
        let edge = tint.unwrap_or(if hovered {
            color
        } else {
            lerp_color(theme.stroke, color, 0.35)
        });
        let fill = match tint {
            Some(tint) => lerp_color(theme.surface, tint, 0.16),
            None if hovered => theme.surface_hi,
            None => theme.surface,
        };
        let emphasized = hovered || tint.is_some();
        painter.rect(
            rect,
            cr(8.0 * scale),
            fill,
            Stroke::new(if emphasized { 1.6_f32 } else { 1.0_f32 }, edge),
            StrokeKind::Inside,
        );
        let icon = Rect::from_center_size(
            Pos2::new(rect.left() + 19.0 * scale, rect.center().y),
            Vec2::splat(16.0 * scale),
        );
        paint_icon(
            &painter,
            icon,
            IconKind::for_symbol(node.id.kind()),
            tint.unwrap_or(color),
            1.4 * scale.clamp(0.7, 1.4),
        );
        let left = rect.left() + 34.0 * scale;
        let width = rect.right() - 10.0 * scale - left;
        let title = elided(
            &painter,
            &node.title,
            scaled_font(12.5, scale),
            theme.text,
            width,
        );
        let show_summary = scale >= 0.6 && !node.summary.is_empty();
        let title_y = if show_summary { -8.0 } else { 0.0 };
        paint_left(
            &painter,
            Pos2::new(left, rect.center().y + title_y * scale),
            title,
        );
        if show_summary {
            let summary = elided(
                &painter,
                &node.summary,
                scaled_font(10.5, scale),
                theme.text_dim,
                width,
            );
            paint_left(
                &painter,
                Pos2::new(left, rect.center().y + 9.0 * scale),
                summary,
            );
        }
        if let Some(grounding) = node.grounding {
            self.paint_grounding(&painter, rect, grounding, scale);
        }
    }

    fn paint_grounding(&self, painter: &Painter, rect: Rect, grounding: GroundingMode, scale: f32) {
        let color = match grounding {
            GroundingMode::All => self.theme.accent,
            GroundingMode::Any => self.theme.accent2,
        };
        let galley = painter.layout_no_wrap(
            grounding_label(grounding).to_owned(),
            scaled_font(9.5, scale),
            badge_text(color, self.theme),
        );
        let size = galley.size() + Vec2::new(10.0, 2.0) * scale;
        let pill = Rect::from_center_size(
            Pos2::new(rect.left() - size.x * 0.5 - 7.0 * scale, rect.center().y),
            size,
        );
        painter.rect_filled(pill, cr(size.y * 0.5), self.theme.surface);
        paint_badge(painter, pill, galley, color);
    }

    fn tooltip(&self, ui: &Ui, response: &Response, node: &Node) {
        let theme = self.theme;
        egui::Tooltip::always_open(
            ui.ctx().clone(),
            response.layer_id,
            response.id,
            egui::PopupAnchor::Pointer,
        )
        .gap(14.0)
        .width(320.0)
        .show(|ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&node.title).strong().color(theme.text));
                let kind = node.id.kind();
                badge(ui, labels::symbol_kind(kind), self.color(kind), theme);
                if self.is_false(&node.id) {
                    badge(ui, tr!(marked_false), theme.danger, theme);
                } else if let Some(&severity) = self.impact.get(&node.id) {
                    badge(
                        ui,
                        labels::impact(severity),
                        impact_color(severity, theme),
                        theme,
                    );
                }
            });
            if !node.summary.is_empty() {
                ui.label(RichText::new(&node.summary).color(theme.text));
            }
            for line in self.details(node) {
                ui.label(meta(line, theme));
            }
        });
    }

    fn details(&self, node: &Node) -> Vec<String> {
        let mut lines = Vec::new();
        let count = |outgoing: bool| {
            self.lineage
                .edges
                .iter()
                .filter(|edge| {
                    let end = if outgoing { edge.from } else { edge.to };
                    self.lineage.nodes[end].id == node.id
                })
                .count()
        };
        match &node.id {
            AnyEntityId::Premise(id) => {
                if let Some(text) = self
                    .snapshot
                    .premise(id)
                    .and_then(|premise| premise.when_false.clone())
                {
                    lines.push(text);
                }
                lines.push(format!(tr!(supported_principles_fmt), count = count(true)));
                lines.push(tr!(premise_hint).to_owned());
            }
            AnyEntityId::Principle(id) => {
                lines.push(format!(tr!(supporting_premises_fmt), count = count(false)));
                lines.push(format!(tr!(verified_outcomes_fmt), count = count(true)));
                match node.grounding {
                    Some(GroundingMode::All) => lines.push(tr!(all_grounding_hint).to_owned()),
                    Some(GroundingMode::Any) => lines.push(tr!(any_grounding_hint).to_owned()),
                    None => {}
                }
                if let Some(principle) = self.snapshot.principle(id) {
                    let framing = match principle.frame {
                        FramingMode::PositiveOnly => tr!(positive_framing),
                        FramingMode::Balanced => tr!(balanced_framing),
                    };
                    lines.push(framing.to_owned());
                }
            }
            AnyEntityId::Outcome(id) => {
                if let Some(outcome) = self.snapshot.outcome(id) {
                    lines.push(labels::evidence(outcome.evidence).to_owned());
                }
                lines.push(format!(tr!(supported_principles_fmt), count = count(false)));
            }
            _ => {}
        }
        if self.trace.is_none() && !matches!(node.id, AnyEntityId::Premise(_)) {
            lines.push(tr!(trace_hint).to_owned());
        }
        lines
    }

    fn footer(&self, ui: &mut Ui, rect: Rect, state: &mut LineageState) -> Option<UiEvent> {
        let theme = self.theme;
        let mut event = None;
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::right_to_left(Align::Center)),
        );
        if icon_button(
            &mut child,
            IconKind::Refresh,
            26.0,
            false,
            tr!(reset_view),
            theme,
        )
        .clicked()
        {
            state.reset_view();
        }
        child.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let traced = state
                .traced
                .as_ref()
                .and_then(|id| self.lineage.find(id))
                .map(|index| &self.lineage.nodes[index]);
            if let Some(node) = traced {
                let icon = IconKind::for_symbol(node.id.kind());
                if pill_button(ui, Some(icon), &node.title, true, theme)
                    .on_hover_text(tr!(open))
                    .clicked()
                {
                    event = Some(UiEvent::Select(node.id.clone()));
                }
                if let AnyEntityId::Premise(premise) = &node.id
                    && self.falsified != Some(premise)
                    && pill_button(ui, Some(IconKind::WhatIf), tr!(mark_false), false, theme)
                        .clicked()
                {
                    event = Some(UiEvent::Falsify(Some(premise.clone())));
                }
            }
            if let Some(premise) = self.falsified {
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
                if let Some(report) = self.snapshot.falsification_for(premise) {
                    impact_badges(ui, report.falls_count, report.weakened_count, theme);
                }
            }
        });
        event
    }
}

pub(crate) fn impact_badges(ui: &mut Ui, falls: usize, weakened: usize, theme: &Theme) {
    badge(
        ui,
        &format!(tr!(falls_count_fmt), count = falls),
        theme.danger,
        theme,
    );
    badge(
        ui,
        &format!(tr!(weakened_count_fmt), count = weakened),
        theme.warn,
        theme,
    );
}
