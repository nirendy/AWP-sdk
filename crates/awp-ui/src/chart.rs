use crate::icons::{IconKind, paint_icon};
use crate::theme::{Theme, cr, lerp_color, with_alpha};
use crate::widgets::{badge_text, elided, paint_badge, paint_left};
use egui::epaint::CubicBezierShape;
use egui::{
    Color32, CursorIcon, FontId, Painter, Pos2, Rect, Role, ScrollArea, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo,
};
use std::collections::BTreeMap;

const NODE: Vec2 = Vec2::new(196.0, 42.0);
const ROW: f32 = NODE.y + 12.0;
const GROUP_GAP: f32 = 16.0;
const MARGIN: f32 = 14.0;
const LOOP_ROOM: f32 = 34.0;
const MANY_LINES: usize = 60;
const SMALLEST_GAP: f32 = 0.7;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Dot {
    pub title: String,
    pub detail: String,
    pub icon: IconKind,
    pub color: Color32,
    pub group: usize,
    pub column: usize,
    pub mark: Option<(&'static str, Color32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Line {
    pub from: usize,
    pub to: usize,
    pub color: Color32,
    pub is_dashed: bool,
    pub is_mutual: bool,
    pub label: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Chart {
    pub dots: Vec<Dot>,
    pub lines: Vec<Line>,
    pub column_gap: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Press {
    Once(usize),
    Twice(usize),
    Empty,
}

pub(crate) fn layers(count: usize, links: &[(usize, usize)]) -> Vec<usize> {
    let mut below = vec![Vec::new(); count];
    let mut above = vec![0; count];
    for &(from, to) in links {
        if from != to {
            below[from].push(to);
            above[to] += 1;
        }
    }
    let mut layer = vec![0; count];
    let mut state = vec![0_u8; count];
    let mut order = Vec::with_capacity(count);
    let mut starts: Vec<_> = (0..count).collect();
    starts.sort_by_key(|&index| (above[index] > 0, index));
    let mut forward = Vec::new();
    for start in starts {
        if state[start] != 0 {
            continue;
        }
        let mut stack = vec![(start, 0)];
        state[start] = 1;
        while let Some((node, next)) = stack.pop() {
            let Some(&child) = below[node].get(next) else {
                state[node] = 2;
                order.push(node);
                continue;
            };
            stack.push((node, next + 1));
            if state[child] != 1 {
                forward.push((node, child));
            }
            if state[child] == 0 {
                state[child] = 1;
                stack.push((child, 0));
            }
        }
    }
    let mut children = vec![Vec::new(); count];
    for (from, to) in forward {
        children[from].push(to);
    }
    for &node in order.iter().rev() {
        for &child in &children[node] {
            layer[child] = layer[child].max(layer[node] + 1);
        }
    }
    layer
}

impl Chart {
    fn rows(&self) -> Vec<f32> {
        let mut groups: BTreeMap<usize, BTreeMap<usize, Vec<usize>>> = BTreeMap::new();
        for (index, dot) in self.dots.iter().enumerate() {
            let columns = groups.entry(dot.group).or_default();
            columns.entry(dot.column).or_default().push(index);
        }
        let mut linked = vec![Vec::new(); self.dots.len()];
        for line in &self.lines {
            linked[line.from].push(line.to);
            linked[line.to].push(line.from);
        }
        let mut top = vec![0.0; self.dots.len()];
        let mut start = 0.0;
        for columns in groups.into_values() {
            let height = columns.values().map(Vec::len).max().unwrap_or(0) as f32 * ROW;
            let mut placed: Vec<Option<f32>> = vec![None; self.dots.len()];
            for mut members in columns.into_values() {
                let wish = |index: usize| {
                    let known = linked[index].iter().filter_map(|&other| placed[other]);
                    let (sum, count) = known.fold((0.0, 0), |(sum, n), y| (sum + y, n + 1));
                    (count > 0).then(|| sum / count as f32)
                };
                let wishes: BTreeMap<_, _> = members.iter().map(|&i| (i, wish(i))).collect();
                members.sort_by(|a, b| {
                    let place = |index| wishes[index].unwrap_or(f32::MAX);
                    place(a).total_cmp(&place(b)).then(a.cmp(b))
                });
                let slack = (height - members.len() as f32 * ROW) * 0.5;
                for (row, index) in members.into_iter().enumerate() {
                    let y = slack + row as f32 * ROW;
                    placed[index] = Some(y);
                    top[index] = start + y;
                }
            }
            start += height + GROUP_GAP;
        }
        top
    }

    pub fn places(&self, origin: Pos2) -> Vec<Rect> {
        let step = NODE.x + self.column_gap;
        let rows = self.rows();
        let dots = self.dots.iter().zip(rows);
        dots.map(|(dot, top)| {
            let offset = Vec2::new(dot.column as f32 * step, top);
            Rect::from_min_size(origin + offset, NODE)
        })
        .collect()
    }

    fn fitted(&self, width: f32) -> Self {
        let mut fitted = self.clone();
        let gaps = self.dots.iter().map(|dot| dot.column).max().unwrap_or(0);
        let excess = self.size().x - width;
        if gaps > 0 && excess > 0.0 {
            let smallest = self.column_gap * SMALLEST_GAP;
            fitted.column_gap = (self.column_gap - excess / gaps as f32).max(smallest);
        }
        fitted
    }

    fn has_loops(&self) -> bool {
        let column = |index: usize| self.dots[index].column;
        self.lines
            .iter()
            .any(|line| column(line.from) >= column(line.to))
    }

    fn size(&self) -> Vec2 {
        let places = self.places(Pos2::ZERO).into_iter();
        let bounds = places.fold(Rect::NOTHING, Rect::union);
        let loops = if self.has_loops() { LOOP_ROOM } else { 0.0 };
        bounds.max.to_vec2() + Vec2::new(MARGIN * 2.0, MARGIN * 2.0 + loops)
    }
}

pub(crate) fn chart(
    ui: &mut Ui,
    (salt, name): (&str, &str),
    chart: &Chart,
    (selected, max_height): (Option<usize>, f32),
    theme: &Theme,
) -> Option<Press> {
    if chart.dots.is_empty() {
        return None;
    }
    let chart = &chart.fitted(ui.available_width() - 4.0);
    let size = chart.size();
    egui::Frame::new()
        .fill(with_alpha(theme.bg_bottom, 0.6))
        .stroke(Stroke::new(1.0_f32, theme.stroke))
        .corner_radius(cr(10.0))
        .show(ui, |ui| {
            ScrollArea::both()
                .id_salt(("chart", salt))
                .max_height(max_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let room = Vec2::new(size.x.max(ui.available_width()), size.y);
                    let (rect, response) = ui.allocate_exact_size(room, Sense::click());
                    response.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, name));
                    let slack = ((room.x - size.x) * 0.5).clamp(0.0, 40.0);
                    let origin = rect.min + Vec2::new(MARGIN + slack, MARGIN);
                    let places = chart.places(origin);
                    let hovered = response
                        .hover_pos()
                        .and_then(|pos| places.iter().position(|place| place.contains(pos)));
                    paint(ui.painter(), chart, &places, (selected, hovered), theme);
                    if let Some(index) = hovered {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        let dot = &chart.dots[index];
                        if !dot.detail.is_empty() {
                            let hint = [dot.title.as_str(), &dot.detail].join("\n");
                            response.clone().on_hover_text_at_pointer(hint);
                        }
                    }
                    let press = match hovered {
                        Some(index) if response.double_clicked() => Press::Twice(index),
                        Some(index) => Press::Once(index),
                        None => Press::Empty,
                    };
                    response.clicked().then_some(press)
                })
                .inner
        })
        .inner
}

fn paint(
    painter: &Painter,
    chart: &Chart,
    places: &[Rect],
    (selected, hovered): (Option<usize>, Option<usize>),
    theme: &Theme,
) {
    let center = hovered.or(selected);
    let touches = |line: &Line| center.is_none_or(|index| line.from == index || line.to == index);
    let mut labels = Vec::new();
    for line in &chart.lines {
        let fade = match touches(line) {
            true if center.is_none() && chart.lines.len() > MANY_LINES => 0.4,
            true => 0.85,
            false => 0.12,
        };
        let middle = paint_line(painter, line, (places, fade), chart);
        if !line.label.is_empty() && touches(line) {
            labels.push((middle, line));
        }
    }
    for (index, (dot, &place)) in chart.dots.iter().zip(places).enumerate() {
        let is_near = center.is_none_or(|center| {
            let mut lines = chart.lines.iter();
            center == index
                || lines.any(|line| {
                    (line.from, line.to) == (center, index)
                        || (line.to, line.from) == (center, index)
                })
        });
        let mut painter = painter.clone();
        if !is_near {
            painter.multiply_opacity(0.4);
        }
        paint_dot(&painter, dot, place, center == Some(index), theme);
    }
    for (middle, line) in labels {
        let galley = painter.layout_no_wrap(
            line.label.clone(),
            FontId::proportional(10.0),
            badge_text(line.color, theme),
        );
        let pill = Rect::from_center_size(middle, galley.size() + Vec2::new(10.0, 3.0));
        painter.rect_filled(pill, cr(pill.height() * 0.5), theme.surface);
        paint_badge(painter, pill, galley, line.color);
    }
}

fn paint_line(
    painter: &Painter,
    line: &Line,
    (places, fade): (&[Rect], f32),
    chart: &Chart,
) -> Pos2 {
    let (from, to) = (places[line.from], places[line.to]);
    let is_back = chart.dots[line.from].column >= chart.dots[line.to].column;
    let points = if is_back {
        let (start, end) = (from.center_bottom(), to.center_bottom());
        let between = from.union(to).x_range();
        let near = places
            .iter()
            .filter(|place| between.intersects(place.x_range()));
        let near = near.filter(|place| place.top() <= start.y.max(end.y) + ROW);
        let lowest = near.map(|place| place.bottom()).fold(start.y, f32::max);
        let deep = (lowest + LOOP_ROOM * 0.6 - (start.y + end.y) * 0.125) / 0.75;
        [start, Pos2::new(start.x, deep), Pos2::new(end.x, deep), end]
    } else {
        let (start, end) = (from.right_center(), to.left_center());
        let bend = Vec2::new(((end.x - start.x) * 0.5).max(20.0), 0.0);
        [start, start + bend, end - bend, end]
    };
    let points = match line.is_mutual && !is_back {
        true => points.map(|point| point - Vec2::new(0.0, NODE.y * 0.3)),
        false => points,
    };
    let stroke = Stroke::new(1.6_f32, with_alpha(line.color, fade));
    let curve = CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, stroke);
    let middle = curve.sample(0.5);
    if line.is_dashed {
        let path = curve.flatten(Some(0.2));
        painter.extend(Shape::dashed_line(&path, stroke, 6.0, 4.0));
    } else {
        painter.add(curve);
    }
    if line.is_mutual {
        return middle;
    }
    let tip = points[3];
    let back = (points[2] - tip).normalized();
    let side = back.rot90() * 3.5;
    let arrow = vec![tip, tip + back * 7.0 + side, tip + back * 7.0 - side];
    painter.add(Shape::convex_polygon(arrow, stroke.color, Stroke::NONE));
    middle
}

fn paint_dot(painter: &Painter, dot: &Dot, place: Rect, is_center: bool, theme: &Theme) {
    let edge = if is_center {
        dot.color
    } else {
        lerp_color(theme.stroke, dot.color, 0.5)
    };
    painter.rect(
        place,
        cr(8.0),
        if is_center {
            theme.surface_hi
        } else {
            theme.surface
        },
        Stroke::new(if is_center { 1.8_f32 } else { 1.0_f32 }, edge),
        StrokeKind::Inside,
    );
    let middle = place.center().y;
    let icon = Rect::from_center_size(Pos2::new(place.left() + 17.0, middle), Vec2::splat(14.0));
    paint_icon(painter, icon, dot.icon, dot.color, 1.4);
    let left = place.left() + 31.0;
    let mut width = place.right() - 8.0 - left;
    if let Some((text, color)) = dot.mark {
        let font = FontId::proportional(9.5);
        let galley = painter.layout_no_wrap(text.to_owned(), font, badge_text(color, theme));
        let size = galley.size() + Vec2::new(10.0, 2.0);
        let corner = Pos2::new(place.right() - size.x - 6.0, middle - size.y * 0.5);
        width -= size.x + 6.0;
        paint_badge(painter, Rect::from_min_size(corner, size), galley, color);
    }
    let offset = if dot.detail.is_empty() { 0.0 } else { 7.5 };
    let title = elided(
        painter,
        &dot.title,
        FontId::proportional(12.5),
        theme.text,
        width,
    );
    paint_left(painter, Pos2::new(left, middle - offset), title);
    if !dot.detail.is_empty() {
        let line = dot.detail.lines().next().unwrap_or_default();
        let font = FontId::proportional(10.5);
        let detail = elided(painter, line, font, theme.text_dim, width);
        paint_left(painter, Pos2::new(left, middle + 8.5), detail);
    }
}
