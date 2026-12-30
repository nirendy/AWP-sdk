use crate::cursor::{Cursor, NavKey, PageOutput, flat};
use crate::icons::IconKind;
use crate::reasons_view::list_row;
use crate::theme::{Theme, with_alpha};
use crate::widgets::{empty_state, meta, paint_left, pill_button, search_field};
use crate::{UiEvent, tr_delivery, tr_studio};
use awp_core::{FileId, SourceId, Span};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    ComboBox, FontId, Id, Key, Modifiers, Pos2, Rect, Role, ScrollArea, Sense, Ui, Vec2, WidgetInfo,
};
use std::ops::Range;

const ROW: f32 = 22.0;
const GUTTER: f32 = 58.0;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchState {
    pub query: String,
    pub path: String,
    pub is_case_sensitive: bool,
    pub source: Option<SourceId>,
    pub cursor: Cursor,
    pub asks_focus: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundLine {
    pub span: Span,
    pub text: String,
    pub mark: Range<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundFile {
    pub file: FileId,
    pub source: String,
    pub lines: Vec<FoundLine>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub files: Vec<FoundFile>,
    pub total: usize,
    pub is_truncated: bool,
}

pub struct SearchPage<'a> {
    pub found: Option<&'a Found>,
    pub is_pending: bool,
    pub sources: &'a [(SourceId, String)],
    pub is_focused: bool,
}

fn key_of(file: &FileId, place: usize) -> String {
    [file.as_str(), &place.to_string()].join("#")
}

fn typed_keys(ui: &Ui, box_id: Id) -> Vec<NavKey> {
    if !ui.memory(|memory| memory.has_focus(box_id)) {
        return Vec::new();
    }
    ui.input_mut(|input| {
        let bound = [
            (Key::ArrowUp, NavKey::Up),
            (Key::ArrowDown, NavKey::Down),
            (Key::Enter, NavKey::Open),
        ];
        let pressed = bound
            .into_iter()
            .filter(|(key, _)| input.consume_key(Modifiers::NONE, *key));
        pressed.map(|(_, key)| key).collect()
    })
}

fn controls(ui: &mut Ui, page: &SearchPage<'_>, state: &mut SearchState, theme: &Theme) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        let room = ui.available_width();
        let width = (room * 0.42).clamp(180.0, 460.0);
        let hint = tr_studio!(search_box);
        let field = search_field(ui, &mut state.query, hint, width, theme);
        if std::mem::take(&mut state.asks_focus) {
            field.request_focus();
        }
        ui.data_mut(|data| data.insert_temp(Id::unique("awp-search-box"), field.id));
        let case = tr_studio!(search_case);
        let case = pill_button(ui, None, case, state.is_case_sensitive, theme);
        if case.on_hover_text(tr_studio!(search_case_hint)).clicked() {
            state.is_case_sensitive = !state.is_case_sensitive;
        }
        if page.sources.len() > 1 {
            let chosen = page.sources.iter();
            let chosen = chosen
                .clone()
                .find(|(id, _)| Some(id) == state.source.as_ref());
            let every = tr_studio!(search_every);
            ComboBox::from_id_salt("awp-search-source")
                .selected_text(chosen.map_or(every, |(_, label)| label))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.source, None, every);
                    for (id, label) in page.sources {
                        ui.selectable_value(&mut state.source, Some(id.clone()), label);
                    }
                });
        }
        let hint = tr_studio!(search_path);
        search_field(ui, &mut state.path, hint, width * 0.6, theme);
    });
}

fn snippet(ui: &Ui, line: &FoundLine, width: f32, theme: &Theme) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::default();
    let plain = TextFormat::simple(FontId::monospace(12.0), theme.text_dim);
    let marked = TextFormat {
        color: theme.text,
        background: with_alpha(theme.warn, 0.28),
        ..plain.clone()
    };
    let mark = line.mark.clone();
    match (
        line.text.get(..mark.start),
        line.text.get(mark.clone()),
        line.text.get(mark.end..),
    ) {
        (Some(before), Some(inside), Some(after)) => {
            job.append(before, 0.0, plain.clone());
            job.append(inside, 0.0, marked);
            job.append(after, 0.0, plain);
        }
        _ => job.append(&line.text, 0.0, plain),
    }
    job.wrap = TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

type Asked = (String, String, bool, Option<SourceId>);

fn asked(state: &SearchState) -> Asked {
    let SearchState {
        query,
        path,
        is_case_sensitive,
        source,
        ..
    } = state;
    (
        query.clone(),
        path.clone(),
        *is_case_sensitive,
        source.clone(),
    )
}

fn totals(ui: &mut Ui, found: &Found, theme: &Theme) {
    let shown: usize = found.files.iter().map(|file| file.lines.len()).sum();
    let files = found.files.len();
    let counts = format!(
        tr_studio!(search_counts_fmt),
        hits = found.total,
        files = files
    );
    ui.label(meta(counts, theme));
    if found.is_truncated {
        let text = format!(
            tr_studio!(search_truncated_fmt),
            shown = shown,
            hits = found.total
        );
        ui.colored_label(theme.warn, text);
    }
}

pub fn search_view(
    ui: &mut Ui,
    page: &SearchPage<'_>,
    keys: &[NavKey],
    state: &mut SearchState,
    theme: &Theme,
) -> PageOutput {
    let mut output = PageOutput::default();
    let box_id: Option<Id> = ui.data(|data| data.get_temp(Id::unique("awp-search-box")));
    let typed = box_id.map_or_else(Vec::new, |id| typed_keys(ui, id));
    let before = asked(state);
    controls(ui, page, state, theme);
    let is_pending = page.is_pending || before != asked(state);
    if before != asked(state) {
        state.cursor = Cursor::default();
    }
    if state.query.is_empty() {
        let (title, hint) = (tr_studio!(search_start), tr_studio!(search_start_hint));
        empty_state(ui, IconKind::Search, title, hint, theme);
        return output;
    }
    if is_pending {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(meta(tr_studio!(search_wait), theme));
        });
    }
    let Some(found) = page.found else {
        return output;
    };
    if !is_pending {
        totals(ui, found, theme);
    }
    if found.files.is_empty() {
        if !is_pending {
            let (title, hint) = (tr_studio!(search_none), tr_studio!(search_none_hint));
            empty_state(ui, IconKind::Search, title, hint, theme);
        }
        return output;
    }
    let mut opened = None;
    if !is_pending {
        let stops = found.files.iter().flat_map(|file| {
            let lines = 0..file.lines.len();
            lines.map(|place| flat(key_of(&file.file, place)))
        });
        let stops: Vec<_> = stops.collect();
        let every: Vec<_> = typed.iter().chain(keys).copied().collect();
        opened = output.walk(&mut state.cursor, &every, &stops);
    }
    let follow = state.cursor.take_follow();
    let mut chosen = None;
    ui.add_enabled_ui(!is_pending, |ui| {
        ScrollArea::vertical()
            .id_salt("awp-search")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for file in &found.files {
                    title(ui, file, theme);
                    for (place, line) in file.lines.iter().enumerate() {
                        let key = key_of(&file.file, place);
                        let is_here = state.cursor.is_at(&key);
                        let size = Vec2::new(ui.available_width(), ROW);
                        let rect = Rect::from_min_size(ui.cursor().min, size);
                        if is_here && follow {
                            ui.scroll_to_rect(rect, None);
                        }
                        if opened.as_ref() == Some(&key) {
                            chosen = Some(line.span.clone());
                        }
                        let id = ui.make_persistent_id(("hit", &key));
                        ui.advance_cursor_after_rect(rect);
                        if ui.is_rect_visible(rect)
                            && hit(ui, (rect, id), line, (is_here, page.is_focused), theme)
                        {
                            state.cursor.put(key);
                            state.cursor.take_follow();
                            chosen = Some(line.span.clone());
                        }
                    }
                    ui.add_space(6.0);
                }
            });
    });
    output.event = chosen.map(|span| UiEvent::OpenSource {
        id: String::new(),
        span,
    });
    output
}

fn title(ui: &mut Ui, file: &FoundFile, theme: &Theme) {
    ui.horizontal(|ui| {
        let path = egui::RichText::new(file.file.as_str()).monospace();
        ui.add(egui::Label::new(path.color(theme.text)).truncate());
        ui.label(meta(file.lines.len().to_string(), theme));
        if !file.source.is_empty() {
            ui.label(meta(&file.source, theme))
                .on_hover_text(tr_delivery!(source));
        }
    });
}

fn hit(
    ui: &Ui,
    (rect, id): (Rect, Id),
    line: &FoundLine,
    (is_here, is_focused): (bool, bool),
    theme: &Theme,
) -> bool {
    let response = ui.interact(rect, id, Sense::CLICK);
    response.widget_info(|| WidgetInfo::selected(Role::Row, true, is_here, &line.text));
    list_row(ui, (rect, is_here, is_focused), response.hovered(), theme);
    ui.painter().text(
        Pos2::new(rect.left() + GUTTER - 14.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        line.span.start_line,
        FontId::monospace(11.0),
        theme.text_faint,
    );
    let galley = snippet(ui, line, rect.width() - GUTTER - 6.0, theme);
    let place = Pos2::new(rect.left() + GUTTER, rect.center().y);
    paint_left(ui.painter(), place, galley);
    let label = format!(tr_studio!(line_fmt), line = line.span.start_line);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text_at_pointer(label)
        .clicked()
}
