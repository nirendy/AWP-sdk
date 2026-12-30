use crate::highlight::{HighlightKind, highlighted};
use crate::icons::IconKind;
use crate::markdown::markdown_preview;
use crate::remote::lock_badge;
use crate::theme::{Theme, cr, with_alpha};
use crate::widgets::{
    badge, card, meta, pill_button, rating_card, section_header, severity_color, token_stack,
};
use crate::{UiEvent, labels, tr};
use awp_core::{CompiledSkill, Diagnostic};
use egui::text::{CCursor, CCursorRange, CharIndex};
use egui::{
    Align, Align2, Color32, FontId, Galley, Id, Margin, Painter, Pos2, Rect, Response, ScrollArea,
    Sense, Shape, Stroke, TextBuffer, TextEdit, Ui, Vec2,
};
use std::ops::Range;
use std::sync::Arc;

const TEXT_MARGIN: f32 = 8.0;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EditorOutput {
    pub changed: bool,
    pub hovered_diag: Option<usize>,
    pub cursor_byte: Option<usize>,
    pub event: Option<UiEvent>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EditorOptions {
    pub kind: HighlightKind,
    pub read_only: bool,
    pub focus: bool,
    pub view: u64,
}

fn byte_of(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map_or(text.len(), |(index, _)| index)
}

fn char_range(text: &str, diagnostic: &Diagnostic) -> Range<usize> {
    let clamp = |byte: usize| {
        let mut byte = byte.min(text.len());
        while !text.is_char_boundary(byte) {
            byte -= 1;
        }
        byte
    };
    let start = clamp(diagnostic.span.start_byte);
    let end = clamp(diagnostic.span.end_byte).max(start);
    let first = text[..start].chars().count();
    first..first + text[start..end].chars().count()
}

fn marked_rects(galley: &Galley, chars: &Range<usize>) -> Vec<Rect> {
    let mut start = 0;
    let mut rects = Vec::new();
    for row in &galley.rows {
        let visible = row.char_count_excluding_newline().0;
        let end = start + visible;
        let from = chars.start.max(start);
        let to = chars.end.min(end);
        let touches = from < to || (chars.is_empty() && (start..=end).contains(&chars.start));
        if touches {
            let left = row.pos.x + row.x_offset(CharIndex(from - start));
            let right = row.pos.x + row.x_offset(CharIndex(to.max(from) - start));
            rects.push(Rect::from_min_max(
                Pos2::new(left, row.pos.y),
                Pos2::new(right.max(left + 7.0), row.pos.y + row.height()),
            ));
        }
        start = end + usize::from(row.ends_with_newline);
    }
    rects
}

fn line_rect(galley: &Galley, line: usize) -> Option<Rect> {
    let mut current = 1;
    for row in &galley.rows {
        if current == line {
            return Some(row.rect());
        }
        current += usize::from(row.ends_with_newline);
    }
    galley.rows.last().map(|row| row.rect())
}

fn line_start(text: &str, line: usize) -> usize {
    text.split_inclusive('\n')
        .take(line.saturating_sub(1))
        .map(|line| line.chars().count())
        .sum()
}

pub fn awp_editor(
    ui: &mut Ui,
    id_salt: &str,
    text: &mut String,
    diagnostics: &[Diagnostic],
    scroll_to_line: Option<usize>,
    theme: &Theme,
) -> EditorOutput {
    let options = EditorOptions {
        focus: scroll_to_line.is_some(),
        ..EditorOptions::default()
    };
    awp_editor_for(
        ui,
        id_salt,
        text,
        diagnostics,
        scroll_to_line,
        options,
        theme,
    )
}

pub fn awp_editor_for(
    ui: &mut Ui,
    id_salt: &str,
    text: &mut String,
    diagnostics: &[Diagnostic],
    scroll_to_line: Option<usize>,
    options: EditorOptions,
    theme: &Theme,
) -> EditorOutput {
    let id = ui.make_persistent_id(id_salt);
    if options.read_only {
        lock_badge(ui, theme);
    }
    egui::Frame::new()
        .fill(theme.bg_bottom)
        .stroke(Stroke::new(1.0_f32, theme.stroke))
        .corner_radius(cr(8.0))
        .show(ui, |ui| {
            ScrollArea::both()
                .id_salt((id, options.view))
                .auto_shrink(false)
                .show(ui, |ui| {
                    editor_contents(ui, id, text, diagnostics, scroll_to_line, options, theme)
                })
                .inner
        })
        .inner
}

fn editor_contents(
    ui: &mut Ui,
    id: Id,
    text: &mut String,
    diagnostics: &[Diagnostic],
    scroll_to_line: Option<usize>,
    options: EditorOptions,
    theme: &Theme,
) -> EditorOutput {
    if let Some(line) = scroll_to_line {
        let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        let cursor = CCursor::new(CharIndex(line_start(text, line)));
        state.cursor.set_char_range(Some(CCursorRange::one(cursor)));
        state.store(ui.ctx(), id);
    }
    if options.focus {
        ui.memory_mut(|memory| memory.request_focus(id));
    }
    let digits = text.lines().count().max(1).ilog10() + 1;
    let gutter_width = 34.0 + digits.max(2) as f32 * 8.0;
    let mut layouter = |ui: &Ui, buffer: &dyn TextBuffer, _: f32| -> Arc<Galley> {
        ui.fonts_mut(|fonts| fonts.layout_job(highlighted(buffer.as_str(), options.kind, theme)))
    };
    let content = layouter(ui, text, f32::INFINITY).size();
    let visible = ui.clip_rect().size().min(ui.available_size());
    let size = Vec2::new(
        (visible.x - gutter_width).max(content.x + TEXT_MARGIN * 4.0),
        visible.y.max(content.y + TEXT_MARGIN * 2.0),
    );
    let current_line = ui.painter().add(Shape::Noop);
    let (origin, output) = ui
        .horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(gutter_width);
            let mut locked = text.as_str();
            let buffer: &mut dyn TextBuffer = if options.read_only { &mut locked } else { text };
            let output = TextEdit::multiline(buffer)
                .id(id)
                .code_editor()
                .frame(egui::Frame::new().inner_margin(Margin::same(TEXT_MARGIN as i8)))
                .min_size(size)
                .desired_width(size.x)
                .layouter(&mut layouter)
                .show(ui);
            (output.galley_pos, output)
        })
        .inner;
    let galley = &output.galley;
    let clip = ui.clip_rect();
    let cursor_byte = output
        .cursor_range
        .map(|range| byte_of(text, range.primary.index.0));
    if let Some(range) = output.cursor_range {
        let row = galley
            .pos_from_cursor(range.primary)
            .translate(origin.to_vec2());
        ui.painter().set(
            current_line,
            Shape::rect_filled(
                Rect::from_x_y_ranges(clip.x_range(), row.y_range()),
                cr(0.0),
                with_alpha(theme.surface_hi, 0.6),
            ),
        );
    }
    if let Some(row) = scroll_to_line.and_then(|line| line_rect(galley, line)) {
        let target = Rect::from_min_size(
            Pos2::new(clip.left(), origin.y + row.top()),
            Vec2::new(1.0, row.height()),
        );
        ui.scroll_to_rect(target, Some(Align::Center));
    }

    let mut result = EditorOutput {
        changed: output.response.changed() && !options.read_only,
        cursor_byte,
        ..EditorOutput::default()
    };
    let gutter = Rect::from_min_max(
        clip.left_top(),
        Pos2::new(clip.left() + gutter_width, clip.bottom()),
    );
    let body = Rect::from_min_max(gutter.right_top(), clip.right_bottom());
    let marks: Vec<_> = diagnostics
        .iter()
        .map(|diagnostic| marked_rects(galley, &char_range(text, diagnostic)))
        .collect();
    let painter = ui.painter().with_clip_rect(body);
    for (index, (diagnostic, rects)) in diagnostics.iter().zip(&marks).enumerate() {
        let color = severity_color(diagnostic.severity, theme);
        for (row, rect) in rects.iter().enumerate() {
            let rect = rect.translate(origin.to_vec2());
            if !rect.intersects(body) {
                continue;
            }
            paint_wave(&painter, rect, color);
            let response = ui.interact(
                rect.intersect(body),
                id.with(("mark", index, row)),
                Sense::hover(),
            );
            explain(response, index, diagnostic, &mut result, theme);
        }
    }
    paint_gutter(
        ui,
        gutter,
        origin.y,
        galley,
        result.cursor_byte,
        text,
        theme,
    );
    for (index, (diagnostic, rects)) in diagnostics.iter().zip(&marks).enumerate() {
        let Some(first) = rects.first() else {
            continue;
        };
        let center = Pos2::new(gutter.left() + 11.0, origin.y + first.center().y);
        if !gutter.contains(center) {
            continue;
        }
        let color = severity_color(diagnostic.severity, theme);
        ui.painter().circle_filled(center, 3.8, color);
        let response = ui.interact(
            Rect::from_center_size(center, Vec2::splat(14.0)),
            id.with(("dot", index)),
            Sense::hover(),
        );
        explain(response, index, diagnostic, &mut result, theme);
    }
    result
}

fn explain(
    response: Response,
    index: usize,
    diagnostic: &Diagnostic,
    result: &mut EditorOutput,
    theme: &Theme,
) {
    if response.hovered() {
        result.hovered_diag = Some(index);
    }
    response.on_hover_ui(|ui| {
        ui.set_max_width(420.0);
        ui.horizontal(|ui| {
            badge(
                ui,
                labels::severity(diagnostic.severity),
                severity_color(diagnostic.severity, theme),
                theme,
            );
            ui.label(meta(
                format!(tr!(line_fmt), line = diagnostic.span.start_line),
                theme,
            ));
        });
        ui.label(egui::RichText::new(labels::diagnostic(diagnostic)).color(theme.text));
        if let Some(fix) = &diagnostic.quick_fix
            && pill_button(
                ui,
                Some(IconKind::Fix),
                &labels::quick_fix(&fix.kind),
                true,
                theme,
            )
            .clicked()
        {
            result.event = Some(UiEvent::ApplyQuickFix(fix.clone()));
        }
    });
}

fn paint_wave(painter: &Painter, rect: Rect, color: Color32) {
    let visible = rect.x_range().intersection(painter.clip_rect().x_range());
    let y = rect.bottom() - 1.0;
    let mut points = Vec::new();
    let mut x = visible.min;
    while x < visible.max {
        let phase = (x - rect.left()) * 1.25;
        points.push(Pos2::new(x, y + phase.sin() * 1.3));
        x += 1.0;
    }
    painter.line(points, Stroke::new(1.3_f32, color));
}

fn paint_gutter(
    ui: &Ui,
    gutter: Rect,
    top: f32,
    galley: &Galley,
    cursor_byte: Option<usize>,
    text: &str,
    theme: &Theme,
) {
    let painter = ui.painter().with_clip_rect(gutter);
    painter.rect_filled(
        gutter,
        egui::CornerRadius {
            nw: 8,
            sw: 8,
            ..egui::CornerRadius::ZERO
        },
        theme.bg_bottom,
    );
    painter.vline(
        gutter.right() - 1.0,
        gutter.y_range(),
        Stroke::new(1.0_f32, theme.stroke),
    );
    let active = cursor_byte.map(|byte| text[..byte].matches('\n').count() + 1);
    let mut line = 1;
    let mut starts_line = true;
    for row in &galley.rows {
        let center = top + row.pos.y + row.height() * 0.5;
        if starts_line && gutter.y_range().expand(12.0).contains(center) {
            let color = if active == Some(line) {
                theme.text
            } else {
                theme.text_faint
            };
            painter.text(
                Pos2::new(gutter.right() - 10.0, center),
                Align2::RIGHT_CENTER,
                line,
                FontId::monospace(11.0),
                color,
            );
        }
        starts_line = row.ends_with_newline;
        line += usize::from(row.ends_with_newline);
    }
}

pub fn skill_preview(ui: &mut Ui, skill: &CompiledSkill, theme: &Theme) {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        token_stack(
            ui,
            &skill.relative_path,
            skill.budget.trigger_tokens,
            skill.budget.body_tokens,
            None,
            theme,
        );
    });
    if !skill.omitted_not_approved.is_empty() {
        card(ui, theme, |ui| {
            section_header(
                ui,
                IconKind::Warning,
                crate::tr_views!(omitted_not_approved),
                Some(skill.omitted_not_approved.len()),
                theme,
            );
            for id in &skill.omitted_not_approved {
                ui.label(id.as_str());
            }
        });
    }
    rating_card(ui, &skill.rating, theme);
    if !skill.attachments.is_empty() {
        card(ui, theme, |ui| {
            ui.set_width(ui.available_width());
            section_header(
                ui,
                IconKind::Document,
                tr!(attached_files),
                Some(skill.attachments.len()),
                theme,
            );
            for file in &skill.attachments {
                let (label, color) = if file.exists {
                    (tr!(verified), theme.ok)
                } else {
                    (tr!(missing), theme.danger)
                };
                ui.horizontal(|ui| {
                    badge(ui, label, color, theme);
                    let path = meta(&file.path, theme).monospace();
                    ui.add(egui::Label::new(path).truncate());
                });
            }
        });
    }
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        markdown_preview(ui, &skill.markdown, theme);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use awp_core::{DiagnosticCode, DiagnosticSeverity, FileId, Span};

    #[test]
    fn stale_diagnostic_spans_stay_on_character_boundaries() {
        let mut diagnostic = Diagnostic {
            code: DiagnosticCode::UnresolvedSymbol { symbol: "A".into() },
            severity: DiagnosticSeverity::Error,
            span: Span {
                file: FileId::new("a.awp"),
                start_byte: 2,
                end_byte: 90,
                start_line: 1,
                start_col: 1,
                end_line: 1,
                end_col: 1,
            },
            quick_fix: None,
        };
        assert_eq!(char_range("aéb", &diagnostic), 1..3);
        diagnostic.span.start_byte = 80;
        assert_eq!(char_range("aéb", &diagnostic), 3..3);
        assert_eq!(char_range("", &diagnostic), 0..0);
    }

    #[test]
    fn line_jumps_count_characters_not_bytes() {
        assert_eq!(line_start("é\nab\n", 1), 0);
        assert_eq!(line_start("é\nab\n", 2), 2);
        assert_eq!(line_start("é\nab\n", 3), 5);
        assert_eq!(line_start("é\nab\n", 9), 5);
        assert_eq!(byte_of("éab", 1), 2);
    }
}
