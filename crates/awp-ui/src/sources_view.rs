use crate::editor::{EditorOptions, awp_editor_for};
use crate::facts::{fact, names, row};
use crate::highlight::highlight_kind_for_path;
use crate::icons::IconKind;
use crate::remote::{lock_badge, remote_status_pill};
use crate::studio_parts::{cell, columns_row, split_row};
use crate::theme::Theme;
use crate::tr_studio;
use crate::widgets::{badge, card, empty_state, meta, pill_button, section_header};
use awp_core::{OutputTarget, RemoteSourceStatus};
use egui::{Rect, RichText, ScrollArea, Sense, Ui, Vec2};

const WIDE: f32 = 980.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRow {
    pub status: RemoteSourceStatus,
    pub root: String,
    pub layout: Vec<String>,
    pub read_only: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedRow {
    pub source: String,
    pub path: String,
    pub reason: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcesData {
    pub path: String,
    pub text: String,
    pub cache: String,
    pub sources: Vec<SourceRow>,
    pub skipped: Vec<SkippedRow>,
    pub targets: Vec<OutputTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourcesAction {
    Choose(String),
    Compile,
}

pub struct SourcesPage<'a> {
    pub data: Option<Result<&'a SourcesData, &'a str>>,
    pub is_folder: bool,
    pub chosen: Option<&'a str>,
}

pub fn sources_view(ui: &mut Ui, page: &SourcesPage<'_>, theme: &Theme) -> Option<SourcesAction> {
    if page.is_folder {
        let (title, hint) = (tr_studio!(sources_none), tr_studio!(sources_none_hint));
        empty_state(ui, IconKind::Folder, title, hint, theme);
        return None;
    }
    let data = match page.data {
        None => {
            ui.spinner();
            return None;
        }
        Some(Err(problem)) => {
            let title = tr_studio!(sources_failed);
            empty_state(ui, IconKind::Error, title, problem, theme);
            return None;
        }
        Some(Ok(data)) => data,
    };
    let width = ui.available_width();
    if width < WIDE {
        return ScrollArea::vertical()
            .id_salt("awp-sources")
            .auto_shrink(false)
            .show(ui, |ui| {
                let action = left(ui, data, page.chosen, theme);
                manifest(ui, data, 360.0, theme);
                action
            })
            .inner;
    }
    let height = ui.available_height();
    let mut action = None;
    columns_row(ui, &[width * 0.56, width * 0.44], |ui, place| {
        if place == 1 {
            return manifest(ui, data, height, theme);
        }
        action = ScrollArea::vertical()
            .id_salt("awp-sources")
            .max_height(height)
            .auto_shrink(false)
            .show(ui, |ui| left(ui, data, page.chosen, theme))
            .inner;
    });
    action
}

fn left(
    ui: &mut Ui,
    data: &SourcesData,
    chosen: Option<&str>,
    theme: &Theme,
) -> Option<SourcesAction> {
    ui.label(meta(tr_studio!(sources_page_hint), theme));
    for source in &data.sources {
        source_card(ui, source, theme);
    }
    let action = targets(ui, &data.targets, chosen, theme);
    skipped(ui, &data.skipped, theme);
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        fact(ui, tr_studio!(cache_dir), &data.cache, theme);
    });
    action
}

fn source_card(ui: &mut Ui, source: &SourceRow, theme: &Theme) {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            remote_status_pill(ui, &source.status, theme);
        });
        fact(ui, tr_studio!(source_root), &source.root, theme);
        names(ui, tr_studio!(source_layout), &source.layout, theme);
        row(ui, tr_studio!(source_rules), theme, |ui| {
            ui.horizontal_wrapped(|ui| {
                if source.read_only.is_empty() {
                    ui.label(meta(tr_studio!(source_rules_none), theme));
                    return;
                }
                lock_badge(ui, theme);
                for rule in &source.read_only {
                    badge(ui, rule, theme.warn, theme);
                }
            });
        });
    });
}

fn targets(
    ui: &mut Ui,
    targets: &[OutputTarget],
    chosen: Option<&str>,
    theme: &Theme,
) -> Option<SourcesAction> {
    let mut action = None;
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        let count = Some(targets.len());
        section_header(ui, IconKind::Compile, tr_studio!(targets), count, theme);
        if targets.is_empty() {
            ui.label(meta(tr_studio!(targets_none), theme));
        }
        for target in targets {
            let is_chosen = chosen == Some(&*target.id);
            ui.horizontal_wrapped(|ui| {
                let icon = match is_chosen {
                    true => IconKind::Check,
                    false => IconKind::Folder,
                };
                let button = pill_button(ui, Some(icon), &target.label, is_chosen, theme);
                let hint = match is_chosen {
                    true => tr_studio!(target_chosen),
                    false => tr_studio!(target_choose),
                };
                if button.on_hover_text(hint).clicked() {
                    action = Some(SourcesAction::Choose(target.id.clone()));
                }
                ui.label(meta(target.path.display().to_string(), theme).monospace());
                if target.default {
                    badge(ui, tr_studio!(from_default), theme.neutral, theme);
                }
                badge(ui, &target.format, theme.neutral, theme);
                if is_chosen {
                    badge(ui, tr_studio!(target_chosen), theme.ok, theme);
                }
            });
        }
        let name = targets.iter().find(|item| chosen == Some(&*item.id));
        let name = name.map_or(tr_studio!(output_plain), |item| &item.label);
        let label = format!(tr_studio!(compile_to_fmt), name = name);
        ui.add_space(4.0);
        if pill_button(ui, Some(IconKind::Compile), &label, false, theme).clicked() {
            action = Some(SourcesAction::Compile);
        }
    });
    action
}

fn skipped(ui: &mut Ui, rows: &[SkippedRow], theme: &Theme) {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        let count = Some(rows.len());
        section_header(ui, IconKind::Filter, tr_studio!(skipped), count, theme);
        if rows.is_empty() {
            ui.label(meta(tr_studio!(skipped_none), theme));
            return;
        }
        let width = ui.available_width();
        ScrollArea::vertical()
            .id_salt("awp-skipped")
            .max_height(220.0)
            .auto_shrink([false, true])
            .show_rows(ui, 20.0, rows.len(), |ui, range| {
                for item in &rows[range] {
                    let size = Vec2::new(ui.available_width(), 20.0);
                    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
                    let widths = [width * 0.5, width * 0.32, width * 0.18];
                    let cells: Vec<Rect> = split_row(rect, &widths);
                    cell(ui, cells[0], &item.path, theme.text);
                    cell(ui, cells[1], item.reason, theme.text_dim);
                    cell(ui, cells[2], &item.source, theme.text_faint);
                    response.on_hover_text(&item.path);
                }
            });
    });
}

fn manifest(ui: &mut Ui, data: &SourcesData, height: f32, theme: &Theme) {
    ui.horizontal(|ui| {
        let name = RichText::new(tr_studio!(manifest)).strong();
        ui.label(name.color(theme.text))
            .on_hover_text(tr_studio!(manifest_hint));
        let path = RichText::new(&data.path).monospace().size(11.5);
        ui.add(egui::Label::new(path.color(theme.text_dim)).truncate())
            .on_hover_text(&data.path);
    });
    let mut text = data.text.clone();
    let options = EditorOptions {
        kind: highlight_kind_for_path(&data.path),
        read_only: true,
        focus: false,
        view: 0,
    };
    let size = Vec2::new(ui.available_width(), (height - 34.0).max(160.0));
    ui.allocate_ui(size, |ui| {
        ui.set_min_size(size);
        awp_editor_for(ui, "awp-manifest", &mut text, &[], None, options, theme);
    });
}
