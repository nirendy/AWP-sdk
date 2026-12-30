use crate::theme::{Theme, cr, with_alpha};
use crate::tr_views;
use awp_core::{DiffLine, DiffLineKind};
use egui::{
    Align, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Role, Sense, Ui, Vec2, WidgetInfo,
};
use std::collections::BTreeSet;
use std::ops::Range;

const LINE_HEIGHT: f32 = 17.0;
const AROUND: usize = 3;
const TAB: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Row {
    Line { index: usize, part: Range<usize> },
    Gap { start: usize, count: usize },
}

pub(crate) fn wrapped(text: &str, columns: usize) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut width = 0;
    let mut space = None;
    for (at, letter) in text.char_indices() {
        let size = match letter {
            '\t' => TAB,
            '\u{1100}'.. => 2,
            _ => 1,
        };
        if width + size > columns && at > start {
            let end = space.filter(|&end| end > start).unwrap_or(at);
            parts.push(start..end);
            width = text[end..at].chars().count();
            start = end;
            space = None;
        }
        width += size;
        if letter == ' ' {
            space = Some(at + 1);
        }
    }
    parts.push(start..text.len());
    parts
}

pub(crate) fn changes(lines: &[DiffLine]) -> Vec<usize> {
    let is_change = |line: &DiffLine| line.kind != DiffLineKind::Context;
    (0..lines.len())
        .filter(|&at| is_change(&lines[at]) && (at == 0 || !is_change(&lines[at - 1])))
        .collect()
}

pub(crate) fn rows(
    lines: &[DiffLine],
    columns: usize,
    is_open: &dyn Fn(usize) -> bool,
) -> Vec<Row> {
    let mut is_shown = vec![false; lines.len()];
    for (at, line) in lines.iter().enumerate() {
        if line.kind != DiffLineKind::Context {
            let end = (at + AROUND + 1).min(lines.len());
            is_shown[at.saturating_sub(AROUND)..end].fill(true);
        }
    }
    let mut rows = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let hidden = is_shown[at..].iter().take_while(|shown| !**shown).count();
        if hidden > 1 && !is_open(at) {
            rows.push(Row::Gap {
                start: at,
                count: hidden,
            });
            at += hidden;
            continue;
        }
        for (index, line) in lines.iter().enumerate().skip(at).take(hidden.max(1)) {
            let parts = wrapped(&line.text, columns).into_iter();
            rows.extend(parts.map(|part| Row::Line { index, part }));
        }
        at += hidden.max(1);
    }
    rows
}

pub(crate) struct Shown<'a> {
    pub path: &'a str,
    pub lines: &'a [DiffLine],
    pub is_whole: bool,
    pub jump: Option<usize>,
}

pub(crate) fn diff_lines(
    ui: &mut Ui,
    shown: &Shown<'_>,
    opened: &mut BTreeSet<(String, usize)>,
    theme: &Theme,
) {
    let font = FontId::monospace(11.5);
    let zero = "0".to_owned();
    let zero = ui.painter().layout_no_wrap(zero, font, theme.text);
    let letter = zero.size().x;
    let digits = shown.lines.len().to_string().len().max(3) as f32;
    let number = digits * letter + 10.0;
    let gutter = number * 2.0 + letter * 2.0 + 6.0;
    let width = ui.available_width();
    let columns = (((width - gutter - 8.0) / letter).floor() as usize).max(24);
    let is_open = |at| shown.is_whole || opened.contains(&(shown.path.to_owned(), at));
    let rows = rows(shown.lines, columns, &is_open);
    let size = Vec2::new(width, rows.len() as f32 * LINE_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, shown.path));
    let strip = |row: usize| {
        let top = rect.top() + row as f32 * LINE_HEIGHT;
        Rect::from_min_size(Pos2::new(rect.left(), top), Vec2::new(width, LINE_HEIGHT))
    };
    let target = shown.jump.and_then(|change| {
        let first = *changes(shown.lines).get(change)?;
        rows.iter()
            .position(|row| matches!(row, Row::Line { index, .. } if *index == first))
    });
    if let Some(row) = target {
        ui.scroll_to_rect(strip(row), Some(Align::Center));
    }
    let seen = ui.clip_rect();
    let first = ((seen.top() - rect.top()) / LINE_HEIGHT).floor().max(0.0) as usize;
    let count = (seen.height().max(0.0) / LINE_HEIGHT).ceil() as usize + 2;
    let painter = ui.painter().with_clip_rect(rect.intersect(seen));
    for (place, row) in rows.iter().enumerate().skip(first).take(count) {
        let strip = strip(place);
        match row {
            Row::Line { index, part } => {
                let line = &shown.lines[*index];
                paint_line(
                    &painter,
                    strip,
                    (line, part.clone()),
                    (number, gutter),
                    theme,
                );
            }
            Row::Gap { start, count } => {
                if gap(ui, strip, (shown.path, *start, *count), theme) {
                    opened.insert((shown.path.to_owned(), *start));
                }
            }
        }
    }
}

fn gap(
    ui: &mut Ui,
    strip: Rect,
    (path, start, count): (&str, usize, usize),
    theme: &Theme,
) -> bool {
    let id = ui.make_persistent_id(("gap", path, start));
    let response = ui.interact(strip, id, Sense::click());
    let text = format!(tr_views!(gap_fmt), count = count);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &text));
    let is_lit = response.hovered() || response.has_focus();
    let fill = with_alpha(theme.accent, if is_lit { 0.20 } else { 0.07 });
    ui.painter().rect_filled(strip, cr(0.0), fill);
    let color = if is_lit { theme.text } else { theme.text_dim };
    let font = FontId::proportional(11.0);
    let galley = ui.painter().layout_no_wrap(text, font, color);
    let pos = strip.center() - galley.size() * 0.5;
    ui.painter().galley(pos, galley, color);
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tr_views!(gap_hint))
        .clicked()
}

fn paint_line(
    painter: &Painter,
    strip: Rect,
    (line, part): (&DiffLine, Range<usize>),
    (number, gutter): (f32, f32),
    theme: &Theme,
) {
    let (sign, tone) = match line.kind {
        DiffLineKind::Context => ("", None),
        DiffLineKind::Added => ("+", Some(theme.ok)),
        DiffLineKind::Removed => ("-", Some(theme.danger)),
    };
    if let Some(tone) = tone {
        painter.rect_filled(strip, cr(0.0), with_alpha(tone, 0.13));
    }
    let font = FontId::monospace(11.5);
    let write = |x: f32, text: String, color: Color32| {
        let galley = painter.layout_no_wrap(text, font.clone(), color);
        painter.galley(Pos2::new(x, strip.top() + 1.0), galley, color);
    };
    if part.start == 0 {
        for (column, value) in [line.old_line, line.new_line].into_iter().enumerate() {
            if let Some(value) = value {
                let galley =
                    painter.layout_no_wrap(value.to_string(), font.clone(), theme.text_faint);
                let right = strip.left() + number * (column as f32 + 1.0) - 6.0;
                let pos = Pos2::new(right - galley.size().x, strip.top() + 1.0);
                painter.galley(pos, galley, theme.text_faint);
            }
        }
        if let Some(tone) = tone {
            write(strip.left() + number * 2.0, sign.to_owned(), tone);
        }
    }
    let text = line.text.get(part).unwrap_or_default();
    let color = if tone.is_some() {
        theme.text
    } else {
        theme.text_dim
    };
    write(strip.left() + gutter, text.replace('\t', "    "), color);
}
