use crate::theme::{Theme, cr, lerp_color, with_alpha};
use awp_core::SymbolKind;
use egui::{
    Color32, CursorIcon, Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui,
    Vec2, WidgetInfo,
};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum IconKind {
    Skill,
    Workflow,
    Premise,
    Principle,
    Outcome,
    Bundle,
    Term,
    Guard,
    Loadout,
    Profile,
    Overlay,
    Module,
    Search,
    Compile,
    Save,
    Folder,
    Error,
    Warning,
    Info,
    Check,
    ChevronRight,
    ChevronDown,
    Close,
    Lineage,
    Code,
    Split,
    Document,
    Bolt,
    Gate,
    Route,
    Palette,
    Refresh,
    Fix,
    Refs,
    WhatIf,
    Globe,
    Lock,
    Vision,
    Decision,
    Filter,
    Import,
    Menu,
    More,
    Back,
    Forward,
    Panel,
    Pin,
    Settings,
    Help,
}

impl IconKind {
    pub fn for_symbol(kind: SymbolKind) -> Self {
        match kind {
            SymbolKind::Module => Self::Module,
            SymbolKind::Vision => Self::Vision,
            SymbolKind::Decision => Self::Decision,
            SymbolKind::Premise => Self::Premise,
            SymbolKind::Principle => Self::Principle,
            SymbolKind::Outcome => Self::Outcome,
            SymbolKind::Bundle => Self::Bundle,
            SymbolKind::Term => Self::Term,
            SymbolKind::Guard => Self::Guard,
            SymbolKind::Skill => Self::Skill,
            SymbolKind::Workflow => Self::Workflow,
            SymbolKind::Loadout => Self::Loadout,
            SymbolKind::Profile => Self::Profile,
            SymbolKind::Overlay => Self::Overlay,
            SymbolKind::Policy => Self::Guard,
            SymbolKind::SoftwarePatch => Self::Fix,
            SymbolKind::Project => Self::Folder,
            SymbolKind::Adviser => Self::Profile,
        }
    }
}

struct Pen<'a> {
    painter: &'a Painter,
    center: Pos2,
    radius: f32,
    stroke: Stroke,
}

impl Pen<'_> {
    fn at(&self, (x, y): (f32, f32)) -> Pos2 {
        self.center + Vec2::new(x, y) * self.radius
    }

    fn line(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|&point| self.at(point)).collect();
        self.painter.add(Shape::line(points, self.stroke));
    }

    fn outline(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|&point| self.at(point)).collect();
        self.painter.add(Shape::closed_line(points, self.stroke));
    }

    fn circle(&self, center: (f32, f32), radius: f32) {
        self.painter
            .circle_stroke(self.at(center), radius * self.radius, self.stroke);
    }

    fn dot(&self, center: (f32, f32), radius: f32) {
        self.painter.circle_filled(
            self.at(center),
            (radius * self.radius).max(0.9),
            self.stroke.color,
        );
    }

    fn block(&self, min: (f32, f32), max: (f32, f32), radius: f32) {
        self.painter.rect_stroke(
            Rect::from_min_max(self.at(min), self.at(max)),
            cr(radius * self.radius),
            self.stroke,
            StrokeKind::Middle,
        );
    }

    fn arc(&self, center: (f32, f32), radius: f32, from: f32, to: f32) {
        const STEPS: usize = 16;
        let points: Vec<_> = (0..=STEPS)
            .map(|i| {
                let angle = from + (to - from) * i as f32 / STEPS as f32;
                (
                    center.0 + angle.cos() * radius,
                    center.1 + angle.sin() * radius,
                )
            })
            .collect();
        self.line(&points);
    }
}

pub fn paint_icon(
    painter: &Painter,
    rect: Rect,
    kind: IconKind,
    color: Color32,
    stroke_width: f32,
) {
    let pen = Pen {
        painter,
        center: rect.center(),
        radius: rect.width().min(rect.height()) * 0.42,
        stroke: Stroke::new(stroke_width, color),
    };
    match kind {
        IconKind::Skill => {
            pen.outline(&[
                (-0.15, -0.85),
                (0.08, -0.12),
                (0.8, 0.1),
                (0.08, 0.32),
                (-0.15, 1.0),
                (-0.38, 0.32),
                (-1.0, 0.1),
                (-0.38, -0.12),
            ]);
            pen.line(&[(0.7, -1.0), (0.7, -0.5)]);
            pen.line(&[(0.45, -0.75), (0.95, -0.75)]);
        }
        IconKind::Workflow => {
            pen.block((-0.95, -0.9), (-0.2, -0.3), 0.15);
            pen.block((0.2, 0.3), (0.95, 0.9), 0.15);
            pen.line(&[(-0.2, -0.6), (0.58, -0.6), (0.58, 0.3)]);
        }
        IconKind::Premise => {
            pen.outline(&[(0.0, -0.95), (0.95, 0.0), (0.0, 0.95), (-0.95, 0.0)]);
            pen.dot((0.0, 0.0), 0.2);
        }
        IconKind::Principle => {
            pen.line(&[(-0.9, -0.85), (0.9, -0.85)]);
            pen.line(&[(-0.9, 0.85), (0.9, 0.85)]);
            for x in [-0.5, 0.0, 0.5] {
                pen.line(&[(x, -0.85), (x, 0.85)]);
            }
        }
        IconKind::Outcome => {
            pen.circle((0.0, 0.0), 0.92);
            pen.circle((0.0, 0.0), 0.48);
            pen.dot((0.0, 0.0), 0.16);
        }
        IconKind::Bundle => {
            pen.outline(&[(0.0, -0.95), (0.95, -0.45), (0.0, 0.05), (-0.95, -0.45)]);
            pen.line(&[(-0.95, 0.02), (0.0, 0.52), (0.95, 0.02)]);
            pen.line(&[(-0.95, 0.48), (0.0, 0.98), (0.95, 0.48)]);
        }
        IconKind::Term => {
            pen.block((-0.72, -0.9), (0.72, 0.9), 0.2);
            pen.line(&[(-0.34, -0.9), (-0.34, 0.9)]);
            pen.line(&[(0.0, -0.4), (0.42, -0.4)]);
        }
        IconKind::Guard => pen.outline(&[
            (0.0, -0.98),
            (0.8, -0.65),
            (0.76, 0.15),
            (0.42, 0.68),
            (0.0, 0.98),
            (-0.42, 0.68),
            (-0.76, 0.15),
            (-0.8, -0.65),
        ]),
        IconKind::Loadout => {
            pen.outline(&[
                (0.0, -0.95),
                (0.85, -0.48),
                (0.85, 0.48),
                (0.0, 0.95),
                (-0.85, 0.48),
                (-0.85, -0.48),
            ]);
            pen.line(&[(-0.85, -0.48), (0.0, 0.0), (0.85, -0.48)]);
            pen.line(&[(0.0, 0.0), (0.0, 0.95)]);
        }
        IconKind::Profile => {
            pen.circle((0.0, -0.45), 0.42);
            pen.arc((0.0, 0.95), 0.8, PI, TAU);
        }
        IconKind::Overlay => {
            pen.block((-0.9, -0.9), (0.35, 0.35), 0.18);
            pen.block((-0.35, -0.35), (0.9, 0.9), 0.18);
        }
        IconKind::Module => {
            for (x, y) in [(-0.85, -0.85), (0.15, -0.85), (-0.85, 0.15), (0.15, 0.15)] {
                pen.block((x, y), (x + 0.7, y + 0.7), 0.12);
            }
        }
        IconKind::Search => {
            pen.circle((-0.2, -0.2), 0.62);
            pen.line(&[(0.26, 0.26), (0.92, 0.92)]);
        }
        IconKind::Compile => pen.outline(&[(-0.58, -0.88), (0.88, 0.0), (-0.58, 0.88)]),
        IconKind::Save => {
            pen.outline(&[
                (-0.85, -0.85),
                (0.45, -0.85),
                (0.85, -0.45),
                (0.85, 0.85),
                (-0.85, 0.85),
            ]);
            pen.line(&[(-0.42, -0.85), (-0.42, -0.32), (0.3, -0.32), (0.3, -0.85)]);
            pen.line(&[(-0.5, 0.85), (-0.5, 0.18), (0.5, 0.18), (0.5, 0.85)]);
        }
        IconKind::Folder => pen.outline(&[
            (-0.95, -0.68),
            (-0.3, -0.68),
            (-0.05, -0.38),
            (0.95, -0.38),
            (0.95, 0.72),
            (-0.95, 0.72),
        ]),
        IconKind::Error => {
            pen.circle((0.0, 0.0), 0.92);
            pen.line(&[(-0.34, -0.34), (0.34, 0.34)]);
            pen.line(&[(0.34, -0.34), (-0.34, 0.34)]);
        }
        IconKind::Warning => {
            pen.outline(&[(0.0, -0.9), (0.98, 0.82), (-0.98, 0.82)]);
            pen.line(&[(0.0, -0.3), (0.0, 0.28)]);
            pen.dot((0.0, 0.54), 0.09);
        }
        IconKind::Info => {
            pen.circle((0.0, 0.0), 0.92);
            pen.line(&[(0.0, -0.05), (0.0, 0.48)]);
            pen.dot((0.0, -0.4), 0.1);
        }
        IconKind::Check => pen.line(&[(-0.75, 0.05), (-0.22, 0.58), (0.8, -0.52)]),
        IconKind::ChevronRight => pen.line(&[(-0.28, -0.6), (0.34, 0.0), (-0.28, 0.6)]),
        IconKind::ChevronDown => pen.line(&[(-0.6, -0.28), (0.0, 0.34), (0.6, -0.28)]),
        IconKind::Close => {
            pen.line(&[(-0.6, -0.6), (0.6, 0.6)]);
            pen.line(&[(0.6, -0.6), (-0.6, 0.6)]);
        }
        IconKind::Lineage => {
            pen.circle((-0.68, -0.6), 0.26);
            pen.circle((-0.68, 0.6), 0.26);
            pen.circle((0.68, 0.0), 0.26);
            pen.line(&[(-0.42, -0.52), (0.44, -0.1)]);
            pen.line(&[(-0.42, 0.52), (0.44, 0.1)]);
        }
        IconKind::Code => {
            pen.line(&[(-0.42, -0.58), (-0.95, 0.0), (-0.42, 0.58)]);
            pen.line(&[(0.42, -0.58), (0.95, 0.0), (0.42, 0.58)]);
            pen.line(&[(0.16, -0.78), (-0.16, 0.78)]);
        }
        IconKind::Split => {
            pen.block((-0.92, -0.75), (0.92, 0.75), 0.18);
            pen.line(&[(0.0, -0.75), (0.0, 0.75)]);
        }
        IconKind::Document => {
            pen.outline(&[
                (-0.68, -0.95),
                (0.24, -0.95),
                (0.68, -0.5),
                (0.68, 0.95),
                (-0.68, 0.95),
            ]);
            pen.line(&[(-0.34, -0.08), (0.34, -0.08)]);
            pen.line(&[(-0.34, 0.4), (0.34, 0.4)]);
        }
        IconKind::Bolt => pen.outline(&[
            (0.18, -0.98),
            (-0.62, 0.16),
            (-0.06, 0.16),
            (-0.18, 0.98),
            (0.62, -0.18),
            (0.06, -0.18),
        ]),
        IconKind::Gate => {
            pen.line(&[(-0.85, -0.9), (-0.85, 0.9)]);
            pen.line(&[(0.85, -0.9), (0.85, 0.9)]);
            pen.line(&[(-0.85, -0.4), (0.85, -0.4)]);
            pen.line(&[(-0.85, 0.4), (0.85, 0.4)]);
        }
        IconKind::Route => {
            pen.line(&[(-0.95, 0.0), (-0.3, 0.0), (0.2, -0.6), (0.9, -0.6)]);
            pen.line(&[(-0.3, 0.0), (0.2, 0.6), (0.9, 0.6)]);
            for y in [-0.6, 0.6] {
                pen.line(&[(0.6, y - 0.28), (0.9, y), (0.6, y + 0.28)]);
            }
        }
        IconKind::Palette => {
            pen.circle((0.0, 0.0), 0.92);
            for center in [(-0.42, -0.22), (0.02, -0.5), (0.45, -0.18), (0.32, 0.4)] {
                pen.dot(center, 0.14);
            }
        }
        IconKind::Refresh => {
            pen.arc((0.0, 0.0), 0.82, -0.35, 4.6);
            pen.line(&[(-0.42, -1.05), (-0.06, -0.82), (-0.34, -0.45)]);
        }
        IconKind::Fix => {
            pen.arc((0.45, -0.45), 0.48, -0.35, 4.95);
            pen.line(&[(0.1, -0.1), (-0.85, 0.85)]);
            pen.line(&[(0.9, -0.62), (0.5, -0.4), (0.56, -0.92)]);
        }
        IconKind::Refs => {
            for y in [-0.6, 0.0, 0.6] {
                pen.dot((-0.8, y), 0.12);
                pen.line(&[(-0.4, y), (0.9, y)]);
            }
        }
        IconKind::WhatIf => {
            pen.arc((0.0, -0.42), 0.45, PI, TAU + 0.9);
            pen.line(&[(0.28, -0.07), (0.0, 0.18), (0.0, 0.42)]);
            pen.dot((0.0, 0.82), 0.12);
        }
        IconKind::Globe => {
            pen.circle((0.0, 0.0), 0.92);
            pen.line(&[(-0.92, 0.0), (0.92, 0.0)]);
            pen.arc((0.75, 0.0), 1.18, PI * 0.72, PI * 1.28);
            pen.arc((-0.75, 0.0), 1.18, PI * -0.28, PI * 0.28);
        }
        IconKind::Lock => {
            pen.block((-0.72, -0.1), (0.72, 0.92), 0.16);
            pen.line(&[(-0.42, -0.1), (-0.42, -0.5)]);
            pen.line(&[(0.42, -0.1), (0.42, -0.5)]);
            pen.arc((0.0, -0.5), 0.42, PI, TAU);
            pen.dot((0.0, 0.4), 0.14);
        }
        IconKind::Vision => {
            pen.arc((0.0, 0.62), 1.12, PI * 1.19, PI * 1.81);
            pen.arc((0.0, -0.62), 1.12, PI * 0.19, PI * 0.81);
            pen.circle((0.0, 0.0), 0.3);
        }
        IconKind::Decision => {
            pen.line(&[(0.0, -0.9), (0.0, 0.85)]);
            pen.line(&[(-0.5, 0.85), (0.5, 0.85)]);
            pen.line(&[(-0.75, -0.6), (0.75, -0.6)]);
            for x in [-0.6, 0.6] {
                pen.outline(&[(x, -0.6), (x + 0.38, 0.2), (x - 0.38, 0.2)]);
            }
        }
        IconKind::Filter => pen.outline(&[
            (-0.9, -0.8),
            (0.9, -0.8),
            (0.2, 0.05),
            (0.2, 0.85),
            (-0.2, 0.55),
            (-0.2, 0.05),
        ]),
        IconKind::Menu => {
            for y in [-0.6, 0.0, 0.6] {
                pen.line(&[(-0.85, y), (0.85, y)]);
            }
        }
        IconKind::More => {
            for x in [-0.7, 0.0, 0.7] {
                pen.dot((x, 0.0), 0.17);
            }
        }
        IconKind::Back => {
            pen.line(&[(0.85, 0.0), (-0.85, 0.0)]);
            pen.line(&[(-0.2, -0.65), (-0.85, 0.0), (-0.2, 0.65)]);
        }
        IconKind::Forward => {
            pen.line(&[(-0.85, 0.0), (0.85, 0.0)]);
            pen.line(&[(0.2, -0.65), (0.85, 0.0), (0.2, 0.65)]);
        }
        IconKind::Panel => {
            pen.block((-0.92, -0.75), (0.92, 0.75), 0.16);
            pen.line(&[(0.25, -0.75), (0.25, 0.75)]);
        }
        IconKind::Settings => {
            for (row, knob) in [(-0.6, -0.35), (0.0, 0.4), (0.6, -0.1)] {
                pen.line(&[(-0.95, row), (0.95, row)]);
                pen.dot((knob, row), 0.24);
            }
        }
        IconKind::Help => {
            pen.circle((0.0, 0.0), 0.95);
            pen.arc((0.0, -0.22), 0.32, PI, TAU + 0.9);
            pen.line(&[(0.2, 0.03), (0.0, 0.2), (0.0, 0.3)]);
            pen.dot((0.0, 0.58), 0.1);
        }
        IconKind::Pin => {
            pen.line(&[(-0.5, -0.9), (0.5, -0.9)]);
            pen.outline(&[(-0.32, -0.9), (0.32, -0.9), (0.6, 0.2), (-0.6, 0.2)]);
            pen.line(&[(0.0, 0.2), (0.0, 0.95)]);
        }
        IconKind::Import => {
            pen.line(&[(0.0, -0.95), (0.0, 0.3)]);
            pen.line(&[(-0.42, -0.12), (0.0, 0.32), (0.42, -0.12)]);
            pen.line(&[(-0.9, 0.25), (-0.9, 0.85), (0.9, 0.85), (0.9, 0.25)]);
        }
    }
}

pub fn icon_button(
    ui: &mut Ui,
    icon: IconKind,
    size: f32,
    active: bool,
    tooltip: &str,
    theme: &Theme,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), active, tooltip));
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.10);
    let painter = ui.painter();
    let fill = if active {
        with_alpha(theme.accent, 0.18)
    } else {
        with_alpha(theme.surface_hi, hover)
    };
    painter.rect_filled(rect, cr(7.0), fill);
    if active || response.has_focus() {
        painter.rect_stroke(
            rect,
            cr(7.0),
            Stroke::new(1.0_f32, with_alpha(theme.accent, 0.5)),
            StrokeKind::Inside,
        );
    }
    let color = if active {
        theme.accent
    } else {
        lerp_color(theme.text_dim, theme.text, hover)
    };
    paint_icon(
        painter,
        Rect::from_center_size(rect.center(), Vec2::splat(size * 0.56)),
        icon,
        color,
        1.45,
    );
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}
