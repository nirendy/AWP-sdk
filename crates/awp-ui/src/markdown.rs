use crate::icons::IconKind;
use crate::theme::{Theme, cr, lerp_color};
use crate::tr;
use crate::widgets::empty_state;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Label, Margin, Pos2, RichText, Sense, Stroke, Ui, Vec2};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Block {
    Heading {
        level: usize,
        text: String,
    },
    Paragraph(String),
    Item {
        depth: usize,
        marker: String,
        text: String,
    },
    Quote(String),
    Code(String),
    Table(Vec<Vec<String>>),
    Rule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Plain,
    Strong,
    Emphasis,
    Code,
    Link,
}

fn heading(line: &str) -> Option<Block> {
    let level = line.bytes().take_while(|&byte| byte == b'#').count();
    let text = line[level..].strip_prefix(' ')?;
    (1..=6).contains(&level).then(|| Block::Heading {
        level,
        text: text.trim().trim_end_matches('#').trim_end().to_owned(),
    })
}

fn item(line: &str) -> Option<Block> {
    let text = line.trim_start();
    let indent = line.len() - text.len();
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let (marker, rest) = if digits > 0 {
        let rest = text[digits..]
            .strip_prefix(". ")
            .or_else(|| text[digits..].strip_prefix(") "))?;
        (format!("{}.", &text[..digits]), rest)
    } else {
        let rest = ["- ", "* ", "+ "]
            .into_iter()
            .find_map(|bullet| text.strip_prefix(bullet))?;
        let (marker, rest) = match rest.split_at_checked(4) {
            Some(("[ ] ", rest)) => ("[ ]", rest),
            Some(("[x] " | "[X] ", rest)) => ("[x]", rest),
            _ => ("•", rest),
        };
        (marker.to_owned(), rest)
    };
    Some(Block::Item {
        depth: indent / 2,
        marker,
        text: rest.trim().to_owned(),
    })
}

fn fence(line: &str) -> Option<&str> {
    let text = line.trim_start();
    ['`', '~'].into_iter().find_map(|mark| {
        let length = text.chars().take_while(|&c| c == mark).count();
        (length >= 3).then(|| &text[..length])
    })
}

fn cells(line: &str) -> Option<Vec<String>> {
    let row = line.trim().strip_prefix('|')?;
    let row = row.strip_suffix('|').unwrap_or(row);
    Some(row.split('|').map(|cell| cell.trim().to_owned()).collect())
}

fn is_divider(row: &[String]) -> bool {
    row.iter()
        .all(|cell| cell.contains('-') && cell.chars().all(|c| matches!(c, '-' | ':')))
}

fn is_rule(line: &str) -> bool {
    let line = line.trim();
    line.len() >= 3
        && ['-', '*', '_']
            .into_iter()
            .any(|mark| line.chars().all(|c| c == mark))
}

fn until<'a>(lines: &mut impl Iterator<Item = &'a str>, closes: impl Fn(&str) -> bool) -> Block {
    Block::Code(
        lines
            .take_while(|line| !closes(line))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

fn parse(markdown: &str) -> Vec<Block> {
    let mut lines = markdown.lines().peekable();
    let mut blocks: Vec<Block> = Vec::new();
    if lines.peek().is_some_and(|line| line.trim_end() == "---") {
        lines.next();
        blocks.push(until(&mut lines, |line| line.trim_end() == "---"));
    }
    let mut open = false;
    while let Some(line) = lines.next() {
        let continues = std::mem::replace(&mut open, false);
        if line.trim().is_empty() {
            continue;
        }
        if let Some(mark) = fence(line) {
            blocks.push(until(&mut lines, |line| {
                line.trim_start().starts_with(mark)
            }));
        } else if let Some(row) = cells(line) {
            let table = match blocks.last_mut() {
                Some(Block::Table(rows)) if continues => rows,
                _ => {
                    blocks.push(Block::Table(Vec::new()));
                    match blocks.last_mut() {
                        Some(Block::Table(rows)) => rows,
                        _ => continue,
                    }
                }
            };
            if !is_divider(&row) {
                table.push(row);
            }
            open = true;
        } else if is_rule(line) {
            blocks.push(Block::Rule);
        } else if let Some(block) = heading(line) {
            blocks.push(block);
        } else if let Some(block) = item(line) {
            blocks.push(block);
            open = true;
        } else if let Some(quote) = line.trim_start().strip_prefix('>') {
            match blocks.last_mut() {
                Some(Block::Quote(text)) if continues => append(text, quote),
                _ => blocks.push(Block::Quote(quote.trim().to_owned())),
            }
            open = true;
        } else {
            match blocks.last_mut() {
                Some(Block::Paragraph(text) | Block::Item { text, .. }) if continues => {
                    append(text, line);
                }
                _ => blocks.push(Block::Paragraph(line.trim().to_owned())),
            }
            open = true;
        }
    }
    blocks
}

fn append(text: &mut String, line: &str) {
    text.push(' ');
    text.push_str(line.trim());
}

fn inline(text: &str) -> Vec<(&str, Style)> {
    let mut spans = Vec::new();
    let mut plain = 0;
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let found = [
            ("`", Style::Code),
            ("**", Style::Strong),
            ("*", Style::Emphasis),
        ]
        .into_iter()
        .find_map(|(mark, style)| {
            let body = rest.strip_prefix(mark)?;
            let end = body.find(mark).filter(|&end| end > 0)?;
            let body = &body[..end];
            let tight = style == Style::Code || body.trim() == body;
            tight.then_some((body, style, end + mark.len() * 2))
        })
        .or_else(|| {
            let (label, target) = rest.strip_prefix('[')?.split_once("](")?;
            let end = target.find(')')?;
            (!label.contains(['[', ']'])).then_some((label, Style::Link, label.len() + end + 4))
        });
        if let Some((body, style, length)) = found {
            if plain < at {
                spans.push((&text[plain..at], Style::Plain));
            }
            spans.push((body, style));
            at += length;
            plain = at;
        } else {
            at += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    if plain < text.len() {
        spans.push((&text[plain..], Style::Plain));
    }
    spans
}

fn prose(ui: &mut Ui, text: &str, size: f32, color: Color32, theme: &Theme) {
    let mut job = LayoutJob::default();
    for (span, style) in inline(text) {
        let mut format = TextFormat::simple(FontId::proportional(size), color);
        match style {
            Style::Plain => {}
            Style::Strong => format.color = theme.text,
            Style::Emphasis => format.italics = true,
            Style::Link => {
                format.color = theme.accent;
                format.underline = Stroke::new(1.0_f32, theme.accent);
            }
            Style::Code => {
                format.font_id = FontId::monospace(size - 1.0);
                format.color = theme.syntax.string;
                format.background = theme.surface_hi;
            }
        }
        job.append(span, 0.0, format);
    }
    ui.add(Label::new(job).wrap());
}

pub fn markdown_preview(ui: &mut Ui, markdown: &str, theme: &Theme) {
    ui.scope(|ui| blocks(ui, &parse(markdown), theme));
}

fn blocks(ui: &mut Ui, blocks: &[Block], theme: &Theme) {
    if blocks.is_empty() {
        empty_state(
            ui,
            IconKind::Document,
            tr!(preview_empty),
            tr!(preview_empty_hint),
            theme,
        );
        return;
    }
    let body = lerp_color(theme.text_dim, theme.text, 0.55);
    ui.spacing_mut().item_spacing.y = 8.0;
    for (index, block) in blocks.iter().enumerate() {
        match block {
            Block::Heading { level, text } => {
                if index > 0 {
                    ui.add_space(6.0);
                }
                let size = [20.0, 16.5, 14.5, 13.5][(level - 1).min(3)];
                prose(ui, text, size, theme.text, theme);
                if *level == 1 {
                    divider(ui, theme);
                }
            }
            Block::Paragraph(text) => prose(ui, text, 13.0, body, theme),
            Block::Item {
                depth,
                marker,
                text,
            } => {
                ui.horizontal_top(|ui| {
                    ui.add_space(4.0 + *depth as f32 * 16.0);
                    ui.label(RichText::new(marker).size(13.0).color(theme.accent));
                    ui.vertical(|ui| prose(ui, text, 13.0, body, theme));
                });
            }
            Block::Quote(text) => {
                let inner = egui::Frame::new()
                    .inner_margin(Margin {
                        left: 12,
                        ..Margin::ZERO
                    })
                    .show(ui, |ui| prose(ui, text, 13.0, theme.text_dim, theme));
                let rect = inner.response.rect;
                ui.painter().vline(
                    rect.left() + 2.0,
                    rect.y_range(),
                    Stroke::new(3.0_f32, theme.accent2),
                );
            }
            Block::Code(text) => code_block(ui, index, text, theme),
            Block::Table(rows) => table(ui, index, rows, body, theme),
            Block::Rule => divider(ui, theme),
        }
    }
}

fn divider(ui: &mut Ui, theme: &Theme) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 5.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.left(), rect.center().y),
            Pos2::new(rect.right(), rect.center().y),
        ],
        Stroke::new(1.0_f32, theme.stroke),
    );
}

fn code_block(ui: &mut Ui, index: usize, text: &str, theme: &Theme) {
    egui::Frame::new()
        .fill(theme.bg_bottom)
        .stroke(Stroke::new(1.0_f32, theme.stroke))
        .corner_radius(cr(7.0))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::horizontal()
                .id_salt(("code", index))
                .show(ui, |ui| {
                    let text = RichText::new(text)
                        .monospace()
                        .size(12.0)
                        .color(theme.syntax.plain);
                    ui.add(Label::new(text).extend());
                });
        });
}

fn table(ui: &mut Ui, index: usize, rows: &[Vec<String>], body: Color32, theme: &Theme) {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let width = (ui.available_width() / columns as f32 - 14.0).clamp(90.0, 420.0);
    egui::ScrollArea::horizontal()
        .id_salt(("table", index))
        .show(ui, |ui| {
            egui::Grid::new(("grid", index))
                .striped(true)
                .spacing(Vec2::new(14.0, 6.0))
                .show(ui, |ui| {
                    for (row, cells) in rows.iter().enumerate() {
                        for cell in cells {
                            ui.vertical(|ui| {
                                ui.set_max_width(width);
                                let color = if row == 0 { theme.text } else { body };
                                prose(ui, cell, 12.5, color, theme);
                            });
                        }
                        ui.end_row();
                    }
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_files_keep_frontmatter_lists_tables_and_fences_apart() {
        let source = [
            "---",
            "name=a",
            "---",
            "# Title",
            "One",
            "two",
            "",
            "- first",
            "  more",
            "  1. nested",
            "",
            "| A | B |",
            "|---|:-:|",
            "| 1 | 2 |",
            "",
            "````md",
            "```",
            "#code",
            "```",
            "````",
            "> said",
            "> twice",
            "***",
            "#tag",
        ]
        .join("\n");
        let text = |value: &str| value.to_owned();
        assert_eq!(
            parse(&source),
            [
                Block::Code(text("name=a")),
                Block::Heading {
                    level: 1,
                    text: text("Title")
                },
                Block::Paragraph(["One", "two"].join(" ")),
                Block::Item {
                    depth: 0,
                    marker: text("•"),
                    text: ["first", "more"].join(" ")
                },
                Block::Item {
                    depth: 1,
                    marker: text("1."),
                    text: text("nested")
                },
                Block::Table(vec![vec![text("A"), text("B")], vec![text("1"), text("2")]]),
                Block::Code(text("```\n#code\n```")),
                Block::Quote(["said", "twice"].join(" ")),
                Block::Rule,
                Block::Paragraph(text("#tag")),
            ]
        );
    }

    #[test]
    fn inline_marks_keep_unmatched_and_multibyte_text() {
        assert_eq!(
            inline("é·**b**·`c*d`·[l](u)·*e*·2 * 3 **"),
            [
                ("é·", Style::Plain),
                ("b", Style::Strong),
                ("·", Style::Plain),
                ("c*d", Style::Code),
                ("·", Style::Plain),
                ("l", Style::Link),
                ("·", Style::Plain),
                ("e", Style::Emphasis),
                ("·2 * 3 **", Style::Plain),
            ]
        );
    }
}
