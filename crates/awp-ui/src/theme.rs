use crate::tr;
use egui::{
    Color32, CornerRadius, FontDefinitions, FontFamily, FontId, Mesh, Painter, Rect, Shape, Stroke,
    Style, TextStyle, Vec2, Visuals,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeKind {
    #[default]
    Obsidian,
    Hazelnut,
    MidnightNeon,
    Dracula,
    Nord,
    CrispLight,
}

impl ThemeKind {
    pub const ALL: [ThemeKind; 6] = [
        ThemeKind::Obsidian,
        ThemeKind::Hazelnut,
        ThemeKind::MidnightNeon,
        ThemeKind::Dracula,
        ThemeKind::Nord,
        ThemeKind::CrispLight,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            ThemeKind::Obsidian => tr!(theme_obsidian),
            ThemeKind::Hazelnut => tr!(theme_hazelnut),
            ThemeKind::MidnightNeon => tr!(theme_midnight_neon),
            ThemeKind::Dracula => tr!(theme_dracula),
            ThemeKind::Nord => tr!(theme_nord),
            ThemeKind::CrispLight => tr!(theme_crisp_light),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyntaxPalette {
    pub keyword: Color32,
    pub kind: Color32,
    pub symbol: Color32,
    pub string: Color32,
    pub number: Color32,
    pub arrow: Color32,
    pub punctuation: Color32,
    pub plain: Color32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub kind: ThemeKind,
    pub dark: bool,
    pub bg_top: Color32,
    pub bg_bottom: Color32,
    pub surface: Color32,
    pub surface_hi: Color32,
    pub stroke: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub accent: Color32,
    pub accent2: Color32,
    pub danger: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub neutral: Color32,
    pub syntax: SyntaxPalette,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub fn theme_for(kind: ThemeKind) -> Theme {
    match kind {
        ThemeKind::Obsidian => Theme {
            kind,
            dark: true,
            bg_top: hex(0x111318),
            bg_bottom: hex(0x090A0E),
            surface: hex(0x171A22),
            surface_hi: hex(0x212531),
            stroke: hex(0x2A2F3E),
            text: hex(0xEDF0F6),
            text_dim: hex(0x959EB2),
            text_faint: hex(0x6F788C),
            accent: hex(0x5B8FF9),
            accent2: hex(0x9D73F7),
            danger: hex(0xE85A6B),
            ok: hex(0x3DC487),
            warn: hex(0xEBAC42),
            neutral: hex(0x495060),
            syntax: SyntaxPalette {
                keyword: hex(0xA98BFA),
                kind: hex(0x4FC1D9),
                symbol: hex(0x7FAAFB),
                string: hex(0x7CCB9B),
                number: hex(0xE8A76A),
                arrow: hex(0xE57FB0),
                punctuation: hex(0x7C869B),
                plain: hex(0xD5DBE7),
            },
        },
        ThemeKind::Hazelnut => Theme {
            kind,
            dark: true,
            bg_top: hex(0x1C1526),
            bg_bottom: hex(0x120D19),
            surface: hex(0x251C33),
            surface_hi: hex(0x312643),
            stroke: hex(0x3E3154),
            text: hex(0xF3EEF9),
            text_dim: hex(0xB1A4C4),
            text_faint: hex(0x877A9D),
            accent: hex(0x8C6BFA),
            accent2: hex(0xE874B8),
            danger: hex(0xE34B62),
            ok: hex(0x52C97C),
            warn: hex(0xEBA444),
            neutral: hex(0x5D5273),
            syntax: SyntaxPalette {
                keyword: hex(0xB79CFF),
                kind: hex(0x74C7E8),
                symbol: hex(0xF0A3D2),
                string: hex(0x8FD6A4),
                number: hex(0xEDB46C),
                arrow: hex(0xF27F9A),
                punctuation: hex(0x8E80A6),
                plain: hex(0xE2D9EE),
            },
        },
        ThemeKind::MidnightNeon => Theme {
            kind,
            dark: true,
            bg_top: hex(0x0B0F1D),
            bg_bottom: hex(0x05070F),
            surface: hex(0x13192D),
            surface_hi: hex(0x1C253F),
            stroke: hex(0x253152),
            text: hex(0xE8F1FF),
            text_dim: hex(0x94A5C6),
            text_faint: hex(0x6A7A9F),
            accent: hex(0x12C2E9),
            accent2: hex(0xE539C2),
            danger: hex(0xEE4266),
            ok: hex(0x32D292),
            warn: hex(0xF5B727),
            neutral: hex(0x465270),
            syntax: SyntaxPalette {
                keyword: hex(0xF062D4),
                kind: hex(0x9C86FF),
                symbol: hex(0x38D3F2),
                string: hex(0x5FE0AE),
                number: hex(0xF8C95A),
                arrow: hex(0xFF7A92),
                punctuation: hex(0x7385AB),
                plain: hex(0xD2DFF5),
            },
        },
        ThemeKind::Dracula => Theme {
            kind,
            dark: true,
            bg_top: hex(0x22242F),
            bg_bottom: hex(0x181922),
            surface: hex(0x2B2E3B),
            surface_hi: hex(0x373B4C),
            stroke: hex(0x43475C),
            text: hex(0xF4F5EF),
            text_dim: hex(0xB4B9CE),
            text_faint: hex(0x868CA8),
            accent: hex(0xA982EA),
            accent2: hex(0xEB6BB8),
            danger: hex(0xEC555C),
            ok: hex(0x4AD97B),
            warn: hex(0xE6CA68),
            neutral: hex(0x5B678E),
            syntax: SyntaxPalette {
                keyword: hex(0xFF79C6),
                kind: hex(0x8BE9FD),
                symbol: hex(0x50FA7B),
                string: hex(0xF1FA8C),
                number: hex(0xBD93F9),
                arrow: hex(0xFFB86C),
                punctuation: hex(0x9AA3C4),
                plain: hex(0xF4F5EF),
            },
        },
        ThemeKind::Nord => Theme {
            kind,
            dark: true,
            bg_top: hex(0x292E39),
            bg_bottom: hex(0x20252E),
            surface: hex(0x333947),
            surface_hi: hex(0x3E4657),
            stroke: hex(0x495367),
            text: hex(0xEBEEF4),
            text_dim: hex(0xC5CDDA),
            text_faint: hex(0x949EB2),
            accent: hex(0x7BB4C7),
            accent2: hex(0xB794B1),
            danger: hex(0xD0737C),
            ok: hex(0x8FB37C),
            warn: hex(0xDBB975),
            neutral: hex(0x4E586C),
            syntax: SyntaxPalette {
                keyword: hex(0x8FB1D6),
                kind: hex(0x8FBCBB),
                symbol: hex(0x88C0D0),
                string: hex(0xA3BE8C),
                number: hex(0xC9A0C0),
                arrow: hex(0xDE9A82),
                punctuation: hex(0x9AA5BA),
                plain: hex(0xE0E5EE),
            },
        },
        ThemeKind::CrispLight => Theme {
            kind,
            dark: false,
            bg_top: hex(0xF6F7FA),
            bg_bottom: hex(0xECEFF5),
            surface: hex(0xFFFFFF),
            surface_hi: hex(0xF1F4F9),
            stroke: hex(0xDAE0EC),
            text: hex(0x161A24),
            text_dim: hex(0x525D73),
            text_faint: hex(0x737D92),
            accent: hex(0x2563EB),
            accent2: hex(0x7C3AED),
            danger: hex(0xD92D20),
            ok: hex(0x128A40),
            warn: hex(0xB45F06),
            neutral: hex(0x9EA6B5),
            syntax: SyntaxPalette {
                keyword: hex(0x7C3AED),
                kind: hex(0x0E7490),
                symbol: hex(0x1D4ED8),
                string: hex(0x15803D),
                number: hex(0xB45309),
                arrow: hex(0xBE185D),
                punctuation: hex(0x64708A),
                plain: hex(0x1F2532),
            },
        },
    }
}

pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    #[cfg(target_os = "macos")]
    for (family, name, path) in [
        (
            FontFamily::Proportional,
            "sf_pro",
            "/System/Library/Fonts/SFNS.ttf",
        ),
        (
            FontFamily::Monospace,
            "sf_mono",
            "/System/Library/Fonts/SFNSMono.ttf",
        ),
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                name.to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, name.to_owned());
        }
    }
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.entry(family).or_default();
    }
    ctx.set_fonts(fonts);
}

pub fn apply_theme(ctx: &egui::Context, kind: ThemeKind) -> Theme {
    let theme = theme_for(kind);
    let mut style = Style {
        visuals: visuals(&theme),
        ..Style::default()
    };
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.text_styles = BTreeMap::from([
        (TextStyle::Heading, FontId::proportional(18.0)),
        (TextStyle::Body, FontId::proportional(12.5)),
        (TextStyle::Button, FontId::proportional(12.0)),
        (TextStyle::Small, FontId::proportional(11.0)),
        (TextStyle::Monospace, FontId::monospace(11.5)),
    ]);
    let native = if theme.dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_theme(native);
    ctx.set_style_of(native, style);
    theme
}

fn visuals(theme: &Theme) -> Visuals {
    let mut visuals = if theme.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = theme.surface;
    visuals.window_corner_radius = cr(12.0);
    visuals.window_stroke = Stroke::new(1.0_f32, theme.stroke);
    visuals.faint_bg_color = theme.bg_bottom;
    visuals.extreme_bg_color = theme.bg_bottom;
    visuals.selection.bg_fill = with_alpha(theme.accent, 0.26);
    visuals.selection.stroke = Stroke::new(1.0_f32, theme.accent);

    let widgets = &mut visuals.widgets;
    for (state, fill, border) in [
        (&mut widgets.noninteractive, theme.surface, theme.stroke),
        (&mut widgets.inactive, theme.surface_hi, theme.stroke),
        (
            &mut widgets.hovered,
            lerp_color(theme.surface_hi, theme.accent, 0.14),
            theme.accent,
        ),
        (
            &mut widgets.active,
            with_alpha(theme.accent, 0.22),
            theme.accent,
        ),
        (&mut widgets.open, theme.surface_hi, theme.stroke),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0_f32, border);
        state.fg_stroke = Stroke::new(1.0_f32, theme.text);
        state.corner_radius = cr(7.0);
    }
    visuals
}

pub fn paint_backdrop(painter: &Painter, rect: Rect, theme: &Theme) {
    vgradient(painter, rect, theme.bg_top, theme.bg_bottom);
    let strength = if theme.dark { 0.07 } else { 0.05 };
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let radius = rect.size().max_elem() * 0.45;
    for (center, color) in [
        (rect.left_top(), theme.accent),
        (rect.right_bottom(), theme.accent2),
    ] {
        painter.add(glow(center, radius, with_alpha(color, strength)));
    }
}

fn glow(center: egui::Pos2, radius: f32, color: Color32) -> Shape {
    const SEGMENTS: u32 = 48;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);
    for i in 0..=SEGMENTS {
        let angle = i as f32 / SEGMENTS as f32 * TAU;
        mesh.colored_vertex(center + Vec2::angled(angle) * radius, Color32::TRANSPARENT);
    }
    for i in 1..=SEGMENTS {
        mesh.add_triangle(0, i, i + 1);
    }
    Shape::mesh(mesh)
}

pub fn vgradient(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(Shape::mesh(mesh));
}

pub fn cr(radius: f32) -> CornerRadius {
    CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8)
}

pub fn lerp_color(from: Color32, to: Color32, t: f32) -> Color32 {
    from.lerp_to_gamma(to, t.clamp(0.0, 1.0))
}

pub fn with_alpha(color: Color32, alpha: f32) -> Color32 {
    color.gamma_multiply(alpha.clamp(0.0, 1.0))
}

pub fn lighten(color: Color32, amount: f32) -> Color32 {
    let target = if amount < 0.0 {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    lerp_color(color, target.gamma_multiply_u8(color.a()), amount.abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Color32) -> f32 {
        let [r, g, b] = [color.r(), color.g(), color.b()].map(|channel| {
            let c = channel as f32 / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_theme_keeps_text_and_syntax_readable() {
        for kind in ThemeKind::ALL {
            let theme = theme_for(kind);
            assert_eq!(theme.kind, kind);
            for background in [theme.surface, theme.bg_bottom] {
                assert!(contrast(theme.text, background) >= 7.0, "{kind:?}");
                assert!(contrast(theme.text_dim, background) >= 4.5, "{kind:?}");
                assert!(contrast(theme.text_faint, background) >= 3.0, "{kind:?}");
                let s = theme.syntax;
                for color in [
                    s.keyword,
                    s.kind,
                    s.symbol,
                    s.string,
                    s.number,
                    s.arrow,
                    s.punctuation,
                    s.plain,
                ] {
                    assert!(contrast(color, background) >= 3.5, "{kind:?} {color:?}");
                }
                for color in [theme.danger, theme.ok, theme.warn, theme.accent] {
                    assert!(contrast(color, background) >= 3.0, "{kind:?} {color:?}");
                }
            }
        }
    }

    #[test]
    fn transparency_and_lightening_compose_without_losing_alpha() {
        let half = with_alpha(Color32::from_rgb(200, 100, 50), 0.5);
        assert_eq!(half.a(), 128);
        assert_eq!(lighten(half, 0.3).a(), half.a());
        assert_eq!(with_alpha(half, 0.5).a(), 64);
    }

    #[test]
    fn applying_a_theme_controls_the_active_style() {
        let ctx = egui::Context::default();
        for kind in ThemeKind::ALL {
            let theme = apply_theme(&ctx, kind);
            assert_eq!(ctx.global_style().visuals.window_fill, theme.surface);
            assert_eq!(ctx.global_style().visuals.dark_mode, theme.dark);
        }
    }
}
