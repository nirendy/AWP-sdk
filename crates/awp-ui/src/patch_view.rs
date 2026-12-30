use crate::base_view::{Touched, UpstreamBases, is_under, patch_on_base, pinned};
use crate::facts::row;
use crate::grouping::remembered;
use crate::icons::IconKind;
use crate::lookup::Lookup;
use crate::manifest_views::{check_rules, checks_of};
use crate::markdown::markdown_preview;
use crate::overlay_records::Records;
use crate::overlay_view::OverlayState;
use crate::record::Node;
use crate::theme::{Theme, cr, with_alpha};
use crate::widgets::{badge, card, empty_state, meta, pill_button, section_header};
use crate::workflow_text::body;
use crate::{UiEvent, tr_views};
use awp_core::{FileId, Overlay, PatchEntry, PatchSeriesRecord, Scope, patch_target_paths};
use egui::{Color32, FontId, Pos2, Rect, RichText, Role, ScrollArea, Sense, Ui, Vec2, WidgetInfo};
use std::borrow::Cow;
use std::collections::BTreeSet;

const LINE_HEIGHT: f32 = 16.0;
const LIST_WIDTH: f32 = 280.0;
const FEW_PATCHES: usize = 6;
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

pub(crate) fn unified_diff(
    ui: &mut Ui,
    (file, content): (&FileId, &str),
    theme: &Theme,
) -> Option<UiEvent> {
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
    (series, patch, state): (&PatchSeriesRecord, &PatchEntry, &mut OverlayState),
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
                        state.choose(&sibling.id);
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

fn assertions(
    ui: &mut Ui,
    records: &Records<'_>,
    (patch, content): (&PatchEntry, &str),
    theme: &Theme,
) -> Option<UiEvent> {
    let parsed = remembered(ui, "checks", content, || Node::parse(content));
    let checks = checks_of(parsed.as_ref().as_ref()?);
    let lookup = Lookup::new(records.snapshot, Scope::Global);
    let mut event = None;
    for name in &patch.behavior_checks {
        let check = checks.get(name);
        if !check.is_empty() {
            ui.separator();
            ui.label(meta(name, theme).strong());
            event = check_rules(ui, &lookup, check, theme).or(event);
        }
    }
    event
}

fn patch_detail(
    ui: &mut Ui,
    records: &Records<'_>,
    (series, patch, overlay): (&PatchSeriesRecord, &PatchEntry, Option<&Overlay>),
    (state, bases): (&mut OverlayState, &mut UpstreamBases),
    theme: &Theme,
) -> Option<UiEvent> {
    let event = card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 24.0;
        ui.horizontal_wrapped(|ui| {
            section_header(ui, IconKind::Overlay, &patch.id, None, theme);
            badge(ui, &series.artifact, theme.accent, theme);
        });
        let mut event = requires(ui, records, (series, patch, state), theme);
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
            });
            let content = checks.and_then(|file| text_of(records, file));
            if let Some(content) = content {
                event = assertions(ui, records, (patch, content), theme).or(event);
            }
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
    let raw = |ui: &mut Ui| {
        let mut event = None;
        for file in &patch.patch_files {
            if let Some(content) = text_of(records, file) {
                event = unified_diff(ui, (file, content), theme).or(event);
            }
        }
        event
    };
    let texts: Vec<_> = series
        .patches
        .iter()
        .map(|entry| joined(records, entry))
        .collect();
    let texts: Vec<_> = texts.iter().map(Cow::as_ref).collect();
    let place = series.patches.iter().position(|item| item.id == patch.id);
    let place = place.unwrap_or_default();
    let salt = ("targets", series.index_file.as_str());
    let all = remembered(ui, salt, &texts, || {
        let paths = texts.iter().map(|text| patch_target_paths(text));
        paths.collect::<Vec<_>>()
    });
    let targets = all.get(place).map_or(&[][..], Vec::as_slice);
    let own = |paths: &mut dyn Iterator<Item = &String>| -> Vec<String> {
        let is_own = |path: &&String| overlay.is_none_or(|item| is_under(path, &item.path));
        paths.filter(is_own).cloned().collect()
    };
    let reached: BTreeSet<_> = all.iter().take(place + 1).flatten().cloned().collect();
    let reached: Vec<_> = reached.into_iter().collect();
    let own_reached = own(&mut reached.iter());
    let own = own(&mut targets.iter());
    let url = series.upstream_url.as_deref();
    let pin = series.upstream_pin.as_deref();
    let source = pinned(url, pin).or_else(|| {
        let overlay = overlay?;
        pinned(Some(&overlay.upstream), Some(&overlay.pin))
    });
    let Some(source) = source.filter(|_| !targets.is_empty()) else {
        let text = match targets.is_empty() {
            true => tr_views!(no_targets),
            false => tr_views!(no_upstream),
        };
        badge(ui, text, theme.neutral, theme);
        return raw(ui).or(event);
    };
    if own.is_empty() {
        badge(ui, tr_views!(other_targets), theme.warn, theme);
    }
    let touched = Touched {
        pinned: &source,
        patches: &texts,
        place,
        paths: if own.is_empty() { targets } else { &own },
        cumulative: match own_reached.is_empty() {
            true => &reached,
            false => &own_reached,
        },
    };
    let state = (&mut state.base, bases);
    patch_on_base(ui, &touched, state, theme, raw).or(event)
}

fn joined<'a>(records: &Records<'a>, entry: &PatchEntry) -> Cow<'a, str> {
    let mut files = entry.patch_files.iter();
    let texts = files.by_ref().filter_map(|file| text_of(records, file));
    let texts: Vec<_> = texts.collect();
    match texts[..] {
        [text] => Cow::Borrowed(text),
        _ => Cow::Owned(texts.join("\n")),
    }
}

pub(crate) type Listed<'a> = (
    &'a PatchSeriesRecord,
    &'a [&'a PatchEntry],
    Option<&'a Overlay>,
);

pub(crate) fn series_view(
    ui: &mut Ui,
    records: &Records<'_>,
    (series, entries, overlay): Listed<'_>,
    (state, bases): (&mut OverlayState, &mut UpstreamBases),
    theme: &Theme,
) -> Option<UiEvent> {
    let Some(first) = entries.first() else {
        let (title, hint) = (tr_views!(no_patches), tr_views!(no_patches_hint));
        empty_state(ui, IconKind::Overlay, title, hint, theme);
        return None;
    };
    let current = entries
        .iter()
        .find(|patch| Some(&patch.id) == state.patch.as_ref())
        .unwrap_or(first);
    let list = |ui: &mut Ui, state: &mut OverlayState| {
        for (place, patch) in entries.iter().enumerate() {
            let label = [(place + 1).to_string().as_str(), &patch.id].join(" · ");
            let is_open = patch.id == current.id;
            let icon = Some(IconKind::Overlay);
            if pill_button(ui, icon, &label, is_open, theme).clicked() {
                state.choose(&patch.id);
            }
        }
    };
    let item = (series, *current, overlay);
    let count = format!(tr_views!(patches_fmt), count = entries.len());
    if entries.len() <= FEW_PATCHES || ui.available_width() < 760.0 {
        ui.label(meta(count, theme));
        ui.horizontal_wrapped(|ui| list(ui, state));
        return patch_detail(ui, records, item, (state, bases), theme);
    }
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(LIST_WIDTH);
            ui.label(RichText::new(count).size(11.0).color(theme.text_faint));
            list(ui, state);
        });
        let shown = ui.vertical(|ui| patch_detail(ui, records, item, (state, bases), theme));
        shown.inner
    })
    .inner
}
