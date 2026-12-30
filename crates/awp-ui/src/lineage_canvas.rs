use crate::icons::{IconKind, icon_button};
use crate::lineage_layout::{Lineage, Openness};
use crate::lineage_scene::{Scene, impact_badges};
use crate::lineage_select::{Graph, LaneKey, Layers, LineageScope};
use crate::theme::{Theme, cr, with_alpha};
use crate::view_filter::ViewFilter;
use crate::widgets::{badge, empty_state, pill_button, search_field};
use crate::{UiEvent, tr, tr_views};
use awp_core::{AnyEntityId, FalsificationReport, ImpactSeverity, PremiseId, WorkspaceSnapshot};
use egui::emath::TSTransform;
use egui::{
    Align, CursorIcon, Layout, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2, WidgetInfo,
};
use std::collections::{BTreeMap, HashMap};

pub(crate) const HEADER_HEIGHT: f32 = 30.0;
const FOOTER_HEIGHT: f32 = 40.0;
const MARGIN: f32 = 16.0;
pub(crate) const OVERSCROLL_MARGIN: f32 = 48.0;
const FIT_RANGE: (f32, f32) = (0.78, 1.1);
const ZOOM_RANGE: (f32, f32) = (0.35, 3.0);

#[derive(Debug, Clone, PartialEq)]
pub struct LineageState {
    pub pan: Vec2,
    pub zoom: f32,
    pub traced: Option<AnyEntityId>,
    pub follow: bool,
    pub layers: Layers,
    pub search: String,
    pub lanes: BTreeMap<LaneKey, bool>,
}

impl Default for LineageState {
    fn default() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.0,
            traced: None,
            follow: false,
            layers: Layers::default(),
            search: String::new(),
            lanes: BTreeMap::new(),
        }
    }
}

impl LineageState {
    pub fn reset_view(&mut self) {
        self.pan = Vec2::ZERO;
        self.zoom = 1.0;
    }

    pub fn focus(&mut self, traced: Option<AnyEntityId>) {
        self.reset_view();
        self.follow = traced.is_some();
        self.traced = traced;
    }

    pub(crate) fn transform(&self, view: Rect, graph: Rect) -> TSTransform {
        let fit = (view.width() / graph.width().max(1.0)).clamp(FIT_RANGE.0, FIT_RANGE.1);
        let scale = fit * self.zoom.clamp(ZOOM_RANGE.0, ZOOM_RANGE.1);
        let slack = (view.width() - graph.width() * scale).max(0.0) * 0.5;
        let corner = view.min.to_vec2() + Vec2::new(slack, 0.0);
        TSTransform::new(corner + self.pan - graph.min.to_vec2() * scale, scale)
    }

    pub(crate) fn zoom_at(&mut self, pointer: Pos2, factor: f32, view: Rect, graph: Rect) {
        let anchor = self.transform(view, graph).inverse() * pointer;
        self.zoom = (self.zoom * factor).clamp(ZOOM_RANGE.0, ZOOM_RANGE.1);
        self.pan += pointer - self.transform(view, graph) * anchor;
    }

    pub(crate) fn settle(&mut self, view: Rect, graph: Rect) {
        let shown = self.transform(view, graph) * graph;
        let spare = view.size() - shown.size();
        let left = if spare.x < 0.0 {
            let last = view.right() - OVERSCROLL_MARGIN - shown.width();
            shown.left().clamp(last, view.left() + OVERSCROLL_MARGIN)
        } else {
            let center = view.left() + spare.x * 0.5;
            let (first, last) = (center - OVERSCROLL_MARGIN, center + OVERSCROLL_MARGIN);
            shown.left().clamp(first, last)
        };
        let highest = if spare.y < 0.0 {
            view.bottom() - OVERSCROLL_MARGIN - shown.height()
        } else {
            view.top()
        };
        let top = shown.top().clamp(highest, view.top() + OVERSCROLL_MARGIN);
        self.pan += Vec2::new(left - shown.left(), top - shown.top());
    }

    fn reveal(&mut self, place: Rect, view: Rect, graph: Rect) {
        let shown = self.transform(view, graph) * place;
        let offset = view.center() - shown.center();
        if shown.left() < view.left() || shown.right() > view.right() {
            self.pan.x += offset.x;
        }
        self.pan.y += offset.y;
    }
}

pub fn lineage_canvas(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    (scope, filter): (&LineageScope, ViewFilter<'_>),
    falsified: Option<&PremiseId>,
    state: &mut LineageState,
    theme: &Theme,
) -> Option<UiEvent> {
    let graph = Graph::new(snapshot, scope, filter, state.layers);
    let search = state.search.trim().to_lowercase();
    let lineage = Lineage::new(
        graph,
        &Openness {
            chosen: &state.lanes,
            focus: filter.focus,
            traced: state.traced.as_ref(),
            search: &search,
        },
    );
    toolbar(ui, state, &lineage, theme);
    if lineage.lanes.is_empty() {
        let (title, hint) = (tr!(no_edges), tr!(no_edges_hint));
        empty_state(ui, IconKind::Lineage, title, hint, theme);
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
        search,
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
        rect.min + Vec2::new(MARGIN, HEADER_HEIGHT + 6.0),
        rect.max - Vec2::new(MARGIN, FOOTER_HEIGHT),
    );
    let bounds = scene.lineage.bounds();
    if std::mem::take(&mut state.follow)
        && let Some(index) = traced
    {
        state.reveal(scene.lineage.nodes[index].rect, view, bounds);
    }
    navigate(ui, &response, state, view, bounds);
    let transform = state.transform(view, bounds);
    let pointer = response.hover_pos().filter(|_| !response.dragged());
    let pointer = pointer
        .filter(|pos| pos.y > rect.top() + HEADER_HEIGHT && pos.y < rect.bottom() - FOOTER_HEIGHT)
        .map(|pos| transform.inverse() * pos);
    let hovered = pointer.and_then(|point| scene.lineage.hit(point));
    let banner = pointer
        .and_then(|point| scene.lineage.banner_at(point))
        .map(|lane| lane.key.clone());

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, cr(10.0), with_alpha(theme.bg_bottom, 0.6));
    let body = painter.with_clip_rect(rect.with_min_y(rect.top() + HEADER_HEIGHT));
    scene.paint(&body, view, (hovered, banner.as_ref()), &transform);
    scene.paint_headers(&painter, rect, &transform);
    scroll_thumb(&painter, view, transform * bounds, theme);
    painter.rect_stroke(
        rect,
        cr(10.0),
        Stroke::new(1.0_f32, theme.stroke),
        StrokeKind::Inside,
    );

    let mut event = None;
    if hovered.is_some() || banner.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if let Some(index) = hovered {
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
        if let Some(key) = banner {
            let lanes = scene.lineage.lanes.iter();
            let is_open = lanes.clone().any(|l| l.key == key && l.is_open);
            if is_open && traced.is_some_and(|index| scene.lane_of(index) == Some(&key)) {
                state.traced = None;
            }
            state.lanes.insert(key, !is_open);
        } else {
            state.traced = hovered
                .map(|index| scene.lineage.nodes[index].id.clone())
                .filter(|id| state.traced.as_ref() != Some(id));
        }
    }
    let footer = Rect::from_min_max(
        Pos2::new(rect.left() + 10.0, rect.bottom() - FOOTER_HEIGHT),
        rect.max - Vec2::new(10.0, 4.0),
    );
    let strip = footer.expand2(Vec2::new(9.0, 3.0));
    painter.rect_filled(strip, cr(9.0), theme.surface);
    let action = scene.footer(ui, footer, state);
    event.or(action)
}

fn toolbar(ui: &mut Ui, state: &mut LineageState, lineage: &Lineage, theme: &Theme) {
    ui.horizontal_wrapped(|ui| {
        for (icon, label, is_open) in [
            (IconKind::ChevronDown, tr_views!(expand_all), true),
            (IconKind::ChevronRight, tr_views!(collapse_all), false),
        ] {
            if pill_button(ui, Some(icon), label, false, theme).clicked() {
                let lanes = lineage.lanes.iter();
                state.lanes = lanes.map(|lane| (lane.key.clone(), is_open)).collect();
                if !is_open {
                    state.traced = None;
                }
                state.reset_view();
            }
        }
        ui.separator();
        let layers = &mut state.layers;
        for (icon, label, shown) in [
            (IconKind::Vision, tr_views!(visions), &mut layers.visions),
            (
                IconKind::Decision,
                tr_views!(decisions),
                &mut layers.decisions,
            ),
            (IconKind::Guard, tr!(guards), &mut layers.guards),
            (IconKind::Skill, tr!(skills), &mut layers.skills),
        ] {
            if pill_button(ui, Some(icon), label, *shown, theme).clicked() {
                *shown = !*shown;
            }
        }
        ui.separator();
        search_field(
            ui,
            &mut state.search,
            tr_views!(search_tenets),
            190.0,
            theme,
        );
        if !state.search.trim().is_empty() {
            let text = format!(tr_views!(matches_fmt), count = lineage.matches);
            let color = if lineage.matches == 0 {
                theme.warn
            } else {
                theme.accent
            };
            badge(ui, &text, color, theme);
        }
    });
}

fn scroll_thumb(painter: &egui::Painter, view: Rect, shown: Rect, theme: &Theme) {
    if shown.height() <= view.height() + 1.0 {
        return;
    }
    let share = view.height() / shown.height();
    let start = ((view.top() - shown.top()) / shown.height()).clamp(0.0, 1.0 - share);
    let thumb = Rect::from_min_size(
        Pos2::new(view.right() + 7.0, view.top() + start * view.height()),
        Vec2::new(4.0, (share * view.height()).max(18.0)),
    );
    painter.rect_filled(thumb, cr(2.0), with_alpha(theme.text_dim, 0.5));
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
        let (scroll, factor) = ui.input_mut(|input| {
            let scroll = std::mem::take(&mut input.smooth_scroll_delta);
            (scroll, input.zoom_delta())
        });
        state.pan += scroll;
        if factor != 1.0 {
            state.zoom_at(pointer, factor, view, graph);
        }
    }
    state.settle(view, graph);
}

impl Scene<'_> {
    fn footer(&self, ui: &mut Ui, rect: Rect, state: &mut LineageState) -> Option<UiEvent> {
        let theme = self.theme;
        let mut event = None;
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::right_to_left(Align::Center)),
        );
        let hint = tr!(reset_view);
        if icon_button(&mut child, IconKind::Refresh, 26.0, false, hint, theme).clicked() {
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
                let label = tr!(clear_falsification);
                if pill_button(ui, Some(IconKind::Close), label, false, theme).clicked() {
                    event = Some(UiEvent::Falsify(None));
                }
                if let Some(report) = self.snapshot.falsification_for(premise) {
                    impact_badges(ui, report.falls_count, report.weakened_count, theme);
                }
            }
            if traced.is_none() && self.falsified.is_none() {
                self.legend(ui);
            }
        });
        event
    }
}
