use crate::facts::row;
use crate::highlight::{HighlightKind, highlighted};
use crate::icons::IconKind;
use crate::markdown::markdown_preview;
use crate::overlay_records::Records;
use crate::theme::{Theme, cr, with_alpha};
use crate::widgets::{badge, card, empty_state, meta, pill_button, section_header};
use crate::workflow_text::body;
use crate::{UiEvent, tr_views};
use awp_core::{FileId, PatchEntry, PatchSeriesRecord};
use egui::{Color32, FontId, Pos2, Rect, RichText, Role, ScrollArea, Sense, Ui, Vec2, WidgetInfo};

const LINE_HEIGHT: f32 = 16.0;
const LIST_WIDTH: f32 = 280.0;
const TITLE_WIDTH: usize = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    Added,
    Removed,
    Hunk,
    Header,
    Context,
}

pub(crate) fn mark_of(line: &str) -> Mark {
    match line.bytes().next() {
        _ if line.starts_with("+++") || line.starts_with("---") => Mark::Header,
        Some(b'+') => Mark::Added,
        Some(b'-') => Mark::Removed,
        Some(b'@') => Mark::Hunk,
        Some(b' ' | b'\\') | None => Mark::Context,
        Some(_) => Mark::Header,
    }
}

fn mark_color(mark: Mark, theme: &Theme) -> Color32 {
    match mark {
        Mark::Added => theme.ok,
        Mark::Removed => theme.danger,
        Mark::Hunk => theme.accent,
        Mark::Header => theme.text,
        Mark::Context => theme.text_dim,
    }
}

pub(crate) fn check_entry<'a>(checks: &'a str, name: &str) -> Option<&'a str> {
    let key = ["\"", name, "\""].concat();
    let start = checks.match_indices(&key).find_map(|(start, _)| {
        let rest = checks[start + key.len()..].trim_start();
        rest.starts_with(':').then_some(start)
    })?;
    let mut depth = 0_usize;
    let mut is_text = false;
    let mut is_escaped = false;
    for (offset, letter) in checks[start..].char_indices().skip(key.chars().count()) {
        match letter {
            _ if is_escaped => is_escaped = false,
            '\\' if is_text => is_escaped = true,
            '"' => is_text = !is_text,
            _ if is_text => {}
            '{' | '[' => depth += 1,
            '}' | ']' | ',' if depth == 0 => return checks.get(start..start + offset),
            '}' | ']' => {
                depth -= 1;
                if depth == 0 {
                    return checks.get(start..=start + offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn unified_diff(ui: &mut Ui, (file, content): (&FileId, &str), theme: &Theme) -> Option<UiEvent> {
    let lines: Vec<_> = content.lines().map(|line| (mark_of(line), line)).collect();
    let count = |mark| lines.iter().filter(|line| line.0 == mark).count();
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        let mut event = None;
        ui.horizontal_wrapped(|ui| {
            let path = file.as_str();
            let start = path.len().saturating_sub(TITLE_WIDTH);
            let start = (start..path.len()).find(|&at| path.is_char_boundary(at));
            let name = &path[start.unwrap_or(0)..];
            if pill_button(ui, Some(IconKind::Code), name, false, theme).clicked() {
                event = Some(UiEvent::OpenDocument(file.clone()));
            }
            let added = ["+", &count(Mark::Added).to_string()].concat();
            let removed = ["-", &count(Mark::Removed).to_string()].concat();
            badge(ui, &added, theme.ok, theme);
            badge(ui, &removed, theme.danger, theme);
        });
        ScrollArea::horizontal()
            .id_salt(("patch", file.as_str()))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let font = FontId::monospace(11.5);
                let longest = lines.iter().map(|(_, line)| line.chars().count()).max();
                let letter = ui
                    .painter()
                    .layout_no_wrap("0".to_owned(), font.clone(), theme.text)
                    .size()
                    .x;
                let width = longest.unwrap_or(0) as f32 * letter + 24.0;
                let size = Vec2::new(
                    width.max(ui.available_width()),
                    lines.len() as f32 * LINE_HEIGHT,
                );
                let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
                response.widget_info(|| WidgetInfo::labeled(Role::Label, true, file.as_str()));
                let seen = ui.clip_rect();
                let first = ((seen.top() - rect.top()) / LINE_HEIGHT).floor().max(0.0) as usize;
                let shown = (seen.height() / LINE_HEIGHT).ceil() as usize + 2;
                for (row, (mark, line)) in lines.iter().enumerate().skip(first).take(shown) {
                    let top = rect.top() + row as f32 * LINE_HEIGHT;
                    let color = mark_color(*mark, theme);
                    if !matches!(mark, Mark::Context | Mark::Header) {
                        let size = Vec2::new(rect.width(), LINE_HEIGHT);
                        let strip = Rect::from_min_size(Pos2::new(rect.left(), top), size);
                        let fill = with_alpha(color, 0.12);
                        ui.painter().rect_filled(strip, cr(0.0), fill);
                    }
                    let galley =
                        ui.painter()
                            .layout_no_wrap((*line).to_owned(), font.clone(), color);
                    let pos = Pos2::new(rect.left() + 6.0, top + 1.0);
                    ui.painter().galley(pos, galley, color);
                }
            });
        event
    })
}

fn text_of<'a>(records: &Records<'a>, file: &FileId) -> Option<&'a str> {
    let file = records.snapshot.file(file)?;
    Some(file.content.as_str())
}

fn requires(
    ui: &mut Ui,
    records: &Records<'_>,
    (series, patch, chosen): (&PatchSeriesRecord, &PatchEntry, &mut Option<String>),
    theme: &Theme,
) -> Option<UiEvent> {
    if patch.requires.is_empty() {
        return None;
    }
    let mut event = None;
    row(ui, tr_views!(requires), theme, |ui| {
        ui.horizontal_wrapped(|ui| {
            for id in &patch.requires {
                let sibling = series
                    .patches
                    .iter()
                    .find(|other| other.add_on_id.as_ref() == Some(id) || other.id == *id);
                if let Some(sibling) = sibling {
                    if pill_button(ui, Some(IconKind::Overlay), &sibling.id, false, theme).clicked()
                    {
                        *chosen = Some(sibling.id.clone());
                    }
                    continue;
                }
                let link = records.add_on_link(id);
                match link.event {
                    Some(target) => {
                        if pill_button(ui, Some(link.icon), &link.label, false, theme).clicked() {
                            event = Some(target);
                        }
                    }
                    None => badge(ui, id, theme.neutral, theme),
                }
            }
        });
    });
    event
}

fn patch_detail(
    ui: &mut Ui,
    records: &Records<'_>,
    (series, patch, chosen): (&PatchSeriesRecord, &PatchEntry, &mut Option<String>),
    theme: &Theme,
) -> Option<UiEvent> {
    let mut event = card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 24.0;
        ui.horizontal_wrapped(|ui| {
            section_header(ui, IconKind::Overlay, &patch.id, None, theme);
            badge(ui, &series.artifact, theme.accent, theme);
        });
        let mut event = requires(ui, records, (series, patch, chosen), theme);
        let checks = series.checks_file.as_ref();
        if !patch.behavior_checks.is_empty() {
            row(ui, tr_views!(document_checks), theme, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for name in &patch.behavior_checks {
                        badge(ui, name, theme.ok, theme);
                    }
                    if let Some(file) = checks {
                        let label = tr_views!(open_checks);
                        let icon = Some(IconKind::Code);
                        if pill_button(ui, icon, label, false, theme).clicked() {
                            event = Some(UiEvent::OpenDocument(file.clone()));
                        }
                    }
                });
                let content = checks.and_then(|file| text_of(records, file));
                for name in &patch.behavior_checks {
                    if let Some(entry) = content.and_then(|text| check_entry(text, name)) {
                        ui.label(highlighted(entry, HighlightKind::Yaml, theme));
                    }
                }
            });
        }
        if let Some(text) = patch
            .readme_file
            .as_ref()
            .and_then(|file| text_of(records, file))
        {
            ui.separator();
            markdown_preview(ui, body(text), theme);
        }
        event
    });
    for file in &patch.patch_files {
        if let Some(content) = text_of(records, file) {
            event = unified_diff(ui, (file, content), theme).or(event);
        }
    }
    event
}

pub(crate) fn series_view(
    ui: &mut Ui,
    records: &Records<'_>,
    (series, entries): (&PatchSeriesRecord, &[&PatchEntry]),
    chosen: &mut Option<String>,
    theme: &Theme,
) -> Option<UiEvent> {
    let Some(first) = entries.first() else {
        let (title, hint) = (tr_views!(no_patches), tr_views!(no_patches_hint));
        empty_state(ui, IconKind::Overlay, title, hint, theme);
        return None;
    };
    let current = entries
        .iter()
        .find(|patch| Some(&patch.id) == chosen.as_ref())
        .unwrap_or(first);
    let list = |ui: &mut Ui, chosen: &mut Option<String>| {
        for (place, patch) in entries.iter().enumerate() {
            let label = [(place + 1).to_string().as_str(), &patch.id].join(" · ");
            let is_open = patch.id == current.id;
            let icon = Some(IconKind::Overlay);
            if pill_button(ui, icon, &label, is_open, theme).clicked() {
                *chosen = Some(patch.id.clone());
            }
        }
    };
    let count = format!(tr_views!(patches_fmt), count = entries.len());
    if ui.available_width() < 760.0 {
        ui.label(meta(count, theme));
        ui.horizontal_wrapped(|ui| list(ui, chosen));
        return patch_detail(ui, records, (series, current, chosen), theme);
    }
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(LIST_WIDTH);
            ui.label(RichText::new(count).size(11.0).color(theme.text_faint));
            list(ui, chosen);
        });
        let shown = ui.vertical(|ui| patch_detail(ui, records, (series, current, chosen), theme));
        shown.inner
    })
    .inner
}
