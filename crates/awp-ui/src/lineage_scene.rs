use crate::icons::{IconKind, paint_icon};
use crate::lineage_canvas::HEADER_HEIGHT;
use crate::lineage_layout::{Edge, Lane, Lineage, Node, Trace, header_rects};
use crate::lineage_select::{LaneKey, Relation, Tier};
use crate::remote::scope_color;
use crate::theme::{Theme, cr, lerp_color, with_alpha};
use crate::widgets::{badge, badge_text, elided, meta, paint_badge, paint_left};
use crate::{labels, tr, tr_views};
use awp_core::{
    AnyEntityId, FramingMode, GroundingMode, ImpactSeverity, PremiseId, SymbolKind,
    WorkspaceSnapshot,
};
use egui::emath::TSTransform;
use egui::epaint::CubicBezierShape;
use egui::{
    Color32, FontId, Painter, Pos2, Rect, Response, RichText, Shape, Stroke, StrokeKind, Ui, Vec2,
};
use std::collections::HashMap;

const HEADER_GAP: f32 = 12.0;

pub(crate) struct Scene<'a> {
    pub snapshot: &'a WorkspaceSnapshot,
    pub lineage: Lineage,
    pub trace: Option<Trace>,
    pub falsified: Option<&'a PremiseId>,
    pub impact: HashMap<&'a AnyEntityId, ImpactSeverity>,
    pub search: String,
    pub theme: &'a Theme,
}

pub(crate) fn impact_color(severity: ImpactSeverity, theme: &Theme) -> Color32 {
    match severity {
        ImpactSeverity::Falls => theme.danger,
        ImpactSeverity::Weakened => theme.warn,
    }
}

pub(crate) fn kind_color(kind: SymbolKind, theme: &Theme) -> Color32 {
    match kind {
        SymbolKind::Premise => theme.accent2,
        SymbolKind::Vision => theme.syntax.kind,
        SymbolKind::Decision => theme.syntax.number,
        SymbolKind::Guard => theme.syntax.arrow,
        SymbolKind::Outcome => theme.ok,
        SymbolKind::Skill => theme.syntax.string,
        _ => theme.accent,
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

fn tier_title(tier: Tier) -> &'static str {
    match tier {
        Tier::Roots => tr_views!(tier_roots),
        Tier::Principles => tr!(principles),
        Tier::Downstream => tr_views!(tier_downstream),
    }
}

impl Scene<'_> {
    pub fn toggled(&self, premise: &PremiseId) -> Option<PremiseId> {
        (self.falsified != Some(premise)).then(|| premise.clone())
    }

    pub fn lane_of(&self, node: usize) -> Option<&LaneKey> {
        let center = self.lineage.nodes[node].rect.center();
        let mut lanes = self.lineage.lanes.iter();
        lanes
            .find(|lane| lane.area.contains(center))
            .map(|lane| &lane.key)
    }

    fn is_false(&self, id: &AnyEntityId) -> bool {
        matches!(id, AnyEntityId::Premise(premise) if self.falsified == Some(premise))
    }

    pub fn tint(&self, id: &AnyEntityId) -> Option<Color32> {
        if self.is_false(id) {
            Some(self.theme.danger)
        } else {
            self.impact
                .get(id)
                .map(|&severity| impact_color(severity, self.theme))
        }
    }

    fn relation_color(&self, relation: Relation) -> Color32 {
        let theme = self.theme;
        match relation {
            Relation::Grounds(_) => lerp_color(theme.stroke, theme.text_dim, 0.6),
            Relation::Serves | Relation::Proves => theme.ok,
            Relation::Tensions => theme.warn,
            Relation::Uses => theme.accent,
        }
    }

    pub fn paint(
        &self,
        painter: &Painter,
        view: Rect,
        (hovered, banner): (Option<usize>, Option<&LaneKey>),
        transform: &TSTransform,
    ) {
        for lane in &self.lineage.lanes {
            self.paint_lane(painter, view, lane, banner == Some(&lane.key), transform);
        }
        for (index, edge) in self.lineage.edges.iter().enumerate() {
            let near = hovered.map(|node| edge.from == node || edge.to == node);
            self.paint_edge(painter, (index, edge), near, transform);
        }
        for index in 0..self.lineage.nodes.len() {
            self.paint_node(painter, index, hovered == Some(index), transform);
        }
    }

    fn paint_lane(
        &self,
        painter: &Painter,
        view: Rect,
        lane: &Lane,
        hovered: bool,
        transform: &TSTransform,
    ) {
        let theme = self.theme;
        let color = scope_color(&lane.key.0, theme);
        let area = *transform * lane.area;
        if !area.intersects(painter.clip_rect()) {
            return;
        }
        painter.rect(
            area,
            cr(9.0),
            with_alpha(color, 0.035),
            Stroke::new(1.0_f32, with_alpha(color, 0.22)),
            StrokeKind::Inside,
        );
        let banner = *transform * lane.banner;
        let fill = with_alpha(color, if hovered { 0.26 } else { 0.15 });
        painter.rect_filled(banner, cr(9.0), fill);
        let left = banner.left().max(view.left() - 8.0);
        let right = banner.right().min(view.right() + 8.0);
        let center = banner.center().y;
        let icon = if lane.is_open {
            IconKind::ChevronDown
        } else {
            IconKind::ChevronRight
        };
        let mark = Rect::from_center_size(Pos2::new(left + 14.0, center), Vec2::splat(12.0));
        paint_icon(painter, mark, icon, color, 1.6);
        let counts = lane.counts.iter();
        let parts: Vec<_> = counts
            .map(|(&kind, count)| [labels::symbol_kinds(kind), &count.to_string()].join(" "))
            .collect();
        let space = (right - left - 40.0).max(0.0);
        let counts = elided(
            painter,
            &parts.join(" · "),
            FontId::proportional(11.0),
            theme.text_dim,
            space * 0.55,
        );
        let title = elided(
            painter,
            &labels::lane(&lane.key, self.snapshot),
            FontId::proportional(13.0),
            theme.text,
            space - counts.size().x - 12.0,
        );
        paint_left(painter, Pos2::new(left + 26.0, center), title);
        let place = Pos2::new(right - counts.size().x - 12.0, center);
        paint_left(painter, place, counts);
    }

    pub fn paint_headers(&self, painter: &Painter, rect: Rect, transform: &TSTransform) {
        let strip = Rect::from_min_size(rect.min, Vec2::new(rect.width(), HEADER_HEIGHT));
        painter.rect_filled(strip, cr(10.0), with_alpha(self.theme.surface, 0.96));
        let spans: Vec<_> = self
            .lineage
            .tiers
            .iter()
            .map(|tier| {
                let place = |x: f32| (*transform * Pos2::new(x, 0.0)).x;
                (place(tier.left), place(tier.right))
            })
            .collect();
        let bounds = strip.shrink2(Vec2::new(10.0, 4.0));
        let places = header_rects(&spans, bounds, HEADER_GAP);
        for (tier, place) in self.lineage.tiers.iter().zip(places) {
            if place.width() < 24.0 || place.left() >= bounds.right() {
                continue;
            }
            let text = [tier_title(tier.tier), &tier.count.to_string()].join(" · ");
            let font = FontId::proportional(12.0);
            let galley = elided(painter, &text, font, self.theme.text, place.width() - 12.0);
            painter.rect_filled(place, cr(6.0), with_alpha(self.theme.neutral, 0.35));
            let left = place.center().x - galley.size().x * 0.5;
            paint_left(painter, Pos2::new(left, place.center().y), galley);
        }
    }

    fn paint_edge(
        &self,
        painter: &Painter,
        (index, edge): (usize, &Edge),
        near: Option<bool>,
        transform: &TSTransform,
    ) {
        let nodes = &self.lineage.nodes;
        let from = *transform * nodes[edge.from].rect.right_center();
        let to = *transform * nodes[edge.to].rect.left_center();
        let place = Rect::from_two_pos(from, to).expand(2.0);
        if !place.intersects(painter.clip_rect()) {
            return;
        }
        let traced = self.trace.as_ref();
        let traced = traced.map(|trace| trace.edges.contains(&index)).or(near);
        let tint = self
            .tint(&nodes[edge.from].id)
            .and_then(|_| self.tint(&nodes[edge.to].id));
        let base = self.relation_color(edge.relation);
        let (color, width) = match (tint, traced) {
            (Some(color), _) => (color, 2.0),
            (None, Some(true)) if matches!(edge.relation, Relation::Grounds(_)) => {
                (self.theme.accent, 2.0)
            }
            (None, Some(true)) => (base, 2.0),
            (None, _) => (base, 1.3),
        };
        let fade = match traced {
            Some(true) => 0.95,
            Some(false) => 0.10,
            None if tint.is_some() => 0.9,
            None if edge.is_main => 0.75,
            None => 0.24,
        };
        let stroke = Stroke::new(
            width * transform.scaling.clamp(0.6, 1.6),
            with_alpha(color, fade),
        );
        let reach = ((to.x - from.x) * 0.5).max(30.0 * transform.scaling);
        let bend = Vec2::new(reach, 0.0);
        let curve = CubicBezierShape::from_points_stroke(
            [from, from + bend, to - bend, to],
            false,
            Color32::TRANSPARENT,
            stroke,
        );
        if matches!(
            edge.relation,
            Relation::Grounds(GroundingMode::Any) | Relation::Tensions
        ) {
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
        let is_match = !self.search.is_empty()
            && (node.title.to_lowercase().contains(&self.search)
                || node.summary.to_lowercase().contains(&self.search));
        let outside = self
            .trace
            .as_ref()
            .is_some_and(|trace| !trace.nodes.contains(&index));
        if (outside || !self.search.is_empty()) && !is_match {
            painter.multiply_opacity(0.32);
        }
        let color = kind_color(node.id.kind(), theme);
        let tint = self.tint(&node.id);
        let edge = match tint {
            Some(tint) => tint,
            None if is_match => theme.warn,
            None if hovered => color,
            None => lerp_color(theme.stroke, color, 0.45),
        };
        let fill = match tint {
            Some(tint) => lerp_color(theme.surface, tint, 0.16),
            None if hovered => theme.surface_hi,
            None => theme.surface,
        };
        let is_strong = hovered || is_match || tint.is_some();
        painter.rect(
            rect,
            cr(8.0 * scale),
            fill,
            Stroke::new(if is_strong { 1.8_f32 } else { 1.0_f32 }, edge),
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
        let title_font = scaled_font(13.0, scale);
        let title = elided(&painter, &node.title, title_font, theme.text, width);
        let show_summary = scale >= 0.6 && !node.summary.is_empty();
        let title_y = if show_summary { -8.0 } else { 0.0 };
        let place = Pos2::new(left, rect.center().y + title_y * scale);
        paint_left(&painter, place, title);
        if show_summary {
            let font = scaled_font(11.0, scale);
            let summary = elided(&painter, &node.summary, font, theme.text_dim, width);
            let place = Pos2::new(left, rect.center().y + 9.0 * scale);
            paint_left(&painter, place, summary);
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

    pub fn legend(&self, ui: &mut Ui) {
        for (text, relation) in [
            (
                tr_views!(legend_grounds),
                Relation::Grounds(GroundingMode::All),
            ),
            (tr!(field_serves), Relation::Serves),
            (tr!(field_tensions), Relation::Tensions),
            (tr_views!(legend_uses), Relation::Uses),
        ] {
            let size = Vec2::new(18.0, 14.0);
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let stroke = Stroke::new(2.0_f32, self.relation_color(relation));
            let ends = [rect.left_center(), rect.right_center()];
            ui.painter().line_segment(ends, stroke);
            ui.label(meta(text, self.theme));
        }
        ui.label(meta(tr_views!(canvas_keys), self.theme).color(self.theme.text_faint));
    }

    pub fn tooltip(&self, ui: &Ui, response: &Response, node: &Node) {
        let theme = self.theme;
        egui::Tooltip::always_open(
            ui.ctx().clone(),
            response.layer_id,
            response.id,
            egui::PopupAnchor::Pointer,
        )
        .gap(14.0)
        .width(340.0)
        .show(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&node.title).strong().color(theme.text));
                let kind = node.id.kind();
                badge(
                    ui,
                    labels::symbol_kind(kind),
                    kind_color(kind, theme),
                    theme,
                );
                if self.is_false(&node.id) {
                    badge(ui, tr!(marked_false), theme.danger, theme);
                } else if let Some(&severity) = self.impact.get(&node.id) {
                    let color = impact_color(severity, theme);
                    badge(ui, labels::impact(severity), color, theme);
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

    fn links(&self, node: &Node, outgoing: bool) -> usize {
        let edges = self.lineage.edges.iter();
        edges
            .filter(|edge| {
                let end = if outgoing { edge.from } else { edge.to };
                self.lineage.nodes[end].id == node.id
            })
            .count()
    }

    fn details(&self, node: &Node) -> Vec<String> {
        let review = |when: &String| format!("{} · {when}", tr_views!(review_when));
        let mut lines = Vec::new();
        let (above, below) = (self.links(node, false), self.links(node, true));
        lines.push(format!(tr_views!(links_fmt), above = above, below = below));
        if node.hidden_links > 0 {
            lines.push(format!(
                tr_views!(hidden_links_fmt),
                count = node.hidden_links
            ));
        }
        match &node.id {
            AnyEntityId::Premise(id) => {
                if let Some(premise) = self.snapshot.premise(id) {
                    if premise.review_when != premise.when_false {
                        lines.extend(premise.when_false.clone());
                    }
                    lines.extend(premise.review_when.iter().map(review));
                    let rank = (premise.priority, premise.confidence);
                    lines.extend(labels::tenet_rank(premise.status, rank));
                }
                lines.push(tr!(premise_hint).to_owned());
            }
            AnyEntityId::Vision(id) => {
                if let Some(vision) = self.snapshot.vision(id) {
                    lines.extend(vision.review_when.iter().map(review));
                    let rank = (vision.priority, vision.confidence);
                    lines.extend(labels::tenet_rank(vision.status, rank));
                }
            }
            AnyEntityId::Principle(id) => {
                match node.grounding {
                    Some(GroundingMode::All) => lines.push(tr!(all_grounding_hint).to_owned()),
                    Some(GroundingMode::Any) => lines.push(tr!(any_grounding_hint).to_owned()),
                    None => {}
                }
                if let Some(principle) = self.snapshot.principle(id) {
                    lines.extend(principle.review_when.iter().map(review));
                    let rank = (principle.priority, principle.confidence);
                    lines.extend(labels::tenet_rank(principle.status, rank));
                    let framing = match principle.frame {
                        FramingMode::PositiveOnly => tr!(positive_framing),
                        FramingMode::Balanced => tr!(balanced_framing),
                    };
                    lines.push(framing.to_owned());
                }
            }
            AnyEntityId::Outcome(id) => {
                let outcome = self.snapshot.outcome(id);
                lines.extend(outcome.map(|item| labels::evidence(item.evidence).to_owned()));
            }
            _ => {}
        }
        if self.trace.is_none() && !matches!(node.id, AnyEntityId::Premise(_)) {
            lines.push(tr!(trace_hint).to_owned());
        }
        lines
    }
}

pub(crate) fn impact_badges(ui: &mut Ui, falls: usize, weakened: usize, theme: &Theme) {
    for (text, color) in [
        (format!(tr!(falls_count_fmt), count = falls), theme.danger),
        (
            format!(tr!(weakened_count_fmt), count = weakened),
            theme.warn,
        ),
    ] {
        badge(ui, &text, color, theme);
    }
}
