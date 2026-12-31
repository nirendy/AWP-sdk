use crate::diff_rows::{Shown, changes, diff_lines};
use crate::facts::lazily;
use crate::grouping::remembered;
use crate::highlight::{highlight_kind_for_path, highlighted};
use crate::icons::IconKind;
use crate::markdown::markdown_preview;
use crate::remote::short_revision;
use crate::theme::{Theme, cr};
use crate::widgets::{badge, card, elided, meta, paint_left, pill_button, section_header};
use crate::workflow_text::body;
use crate::{UiEvent, tr_remote, tr_views};
use awp_core::{
    AppliedFilePatch, DiffLine, DiffLineKind, Overlay, apply_patch_series, upstream_repo_label,
};
use egui::{Align, FontId, Label, Layout, Pos2, Rect, ScrollArea, Sense, Ui, UiBuilder, Vec2};
use std::collections::{BTreeMap, BTreeSet};

const HEAD_HEIGHT: f32 = 32.0;
const REMOTES: [&str; 5] = ["https://", "http://", "ssh://", "git@", "file://"];

type Pinned = (String, String);
type PinnedFile = (String, String, String);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BaseMode {
    #[default]
    Base,
    Cumulative,
    Preview,
    Raw,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BaseState {
    pub mode: BaseMode,
    pub is_whole: bool,
    pub is_source: bool,
    opened: BTreeSet<(String, usize)>,
    changes: BTreeMap<String, usize>,
    jump: Option<String>,
}

impl BaseState {
    pub(crate) fn rewind(&mut self) {
        self.opened.clear();
        self.changes.clear();
        self.jump = None;
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpstreamBases {
    pub upstream_bases: BTreeMap<PinnedFile, String>,
    pub upstream_errors: BTreeMap<Pinned, String>,
    pub absent: BTreeSet<PinnedFile>,
    pub wanted: BTreeMap<Pinned, BTreeSet<String>>,
}

impl UpstreamBases {
    pub(crate) fn is_known(&self, (url, pin): &Pinned, path: &str) -> bool {
        let key = (url.clone(), pin.clone(), path.to_owned());
        self.upstream_bases.contains_key(&key) || self.absent.contains(&key)
    }

    pub(crate) fn text(&self, (url, pin): &Pinned, path: &str) -> Option<&str> {
        let key = (url.clone(), pin.clone(), path.to_owned());
        self.upstream_bases.get(&key).map(String::as_str)
    }

    pub(crate) fn want<'a>(&mut self, pinned: &Pinned, paths: impl Iterator<Item = &'a String>) {
        if self.upstream_errors.contains_key(pinned) {
            return;
        }
        let missing: Vec<_> = paths
            .filter(|path| !self.is_known(pinned, path))
            .cloned()
            .collect();
        if !missing.is_empty() {
            let wanted = self.wanted.entry(pinned.clone()).or_default();
            wanted.extend(missing);
        }
    }

    pub fn arrive(
        &mut self,
        (url, pin): &(String, String),
        asked: &[String],
        found: BTreeMap<String, String>,
    ) {
        let key = |path: &String| (url.clone(), pin.clone(), path.clone());
        let missing = asked.iter().filter(|path| !found.contains_key(*path));
        self.absent.extend(missing.map(key));
        for (path, text) in found {
            self.upstream_bases.insert(key(&path), text);
        }
    }
}

pub(crate) fn pinned(url: Option<&str>, pin: Option<&str>) -> Option<(String, String)> {
    let (url, pin) = (url?.trim(), pin?.trim());
    let is_remote = REMOTES.iter().any(|start| url.starts_with(start));
    (is_remote && !pin.is_empty()).then(|| (url.to_owned(), pin.to_owned()))
}

pub(crate) fn is_under(path: &str, folder: &str) -> bool {
    let folder = folder.trim_start_matches("./").trim_end_matches('/');
    let folder = folder.strip_suffix("SKILL.md").unwrap_or(folder);
    let folder = folder.trim_end_matches('/');
    matches!(folder, "" | ".")
        || path
            .strip_prefix(folder)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

pub(crate) fn is_created(patches: &[&str], path: &str) -> bool {
    patches.iter().any(|patch| {
        let mut before = "";
        patch.lines().any(|line| {
            let was_empty = before.starts_with("--- /dev/null");
            before = line;
            let target = line.strip_prefix("+++ ").map(|name| {
                let name = name.split('\t').next().unwrap_or_default();
                name.strip_prefix("b/").unwrap_or(name)
            });
            was_empty && target == Some(path)
        })
    })
}

pub(crate) struct Touched<'a> {
    pub pinned: &'a (String, String),
    pub patches: &'a [&'a str],
    pub place: usize,
    pub paths: &'a [String],
    pub cumulative: &'a [String],
}

fn origin(ui: &mut Ui, (url, pin): &Pinned, theme: &Theme) {
    ui.scope(|ui| badge(ui, &upstream_repo_label(url), theme.accent2, theme))
        .response
        .on_hover_text(url);
    ui.scope(|ui| badge(ui, &short_revision(pin), theme.accent, theme))
        .response
        .on_hover_text(pin);
}

pub(crate) fn progress(ui: &mut Ui, pinned: &Pinned, bases: &mut UpstreamBases, theme: &Theme) {
    let Some(error) = bases.upstream_errors.get(pinned) else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(meta(tr_views!(base_loading), theme));
        });
        return;
    };
    let text = format!(tr_views!(base_failed_fmt), detail = error);
    let is_again = ui.horizontal_wrapped(|ui| {
        let icon = Some(IconKind::Refresh);
        let is_again = pill_button(ui, icon, tr_views!(retry), true, theme).clicked();
        ui.label(meta(text, theme).color(theme.warn));
        is_again
    });
    if is_again.inner {
        bases.upstream_errors.remove(pinned);
    }
}

fn toolbar(ui: &mut Ui, touched: &Touched<'_>, state: &mut BaseState, theme: &Theme) -> BaseMode {
    let mode = match state.mode {
        BaseMode::Cumulative if touched.place == 0 => BaseMode::Base,
        mode => mode,
    };
    ui.horizontal_wrapped(|ui| {
        for (kind, label, hint) in [
            (BaseMode::Base, tr_views!(on_base), tr_views!(on_base_hint)),
            (
                BaseMode::Cumulative,
                tr_views!(cumulative),
                tr_views!(cumulative_hint),
            ),
            (
                BaseMode::Preview,
                tr_views!(patched_preview),
                tr_views!(patched_preview_hint),
            ),
            (BaseMode::Raw, tr_views!(raw_diff), tr_views!(raw_diff_hint)),
        ] {
            if kind == BaseMode::Cumulative && touched.place == 0 {
                continue;
            }
            let button = pill_button(ui, None, label, mode == kind, theme);
            if button.on_hover_text(hint).clicked() {
                state.mode = kind;
                state.rewind();
            }
        }
        if matches!(mode, BaseMode::Base | BaseMode::Cumulative) {
            ui.separator();
            let label = tr_views!(all_context);
            let icon = Some(IconKind::Document);
            if pill_button(ui, icon, label, state.is_whole, theme).clicked() {
                state.is_whole = !state.is_whole;
                state.opened.clear();
            }
        }
        origin(ui, touched.pinned, theme);
    });
    mode
}

pub(crate) fn patch_on_base(
    ui: &mut Ui,
    touched: &Touched<'_>,
    (state, bases): (&mut BaseState, &mut UpstreamBases),
    theme: &Theme,
    raw: impl FnOnce(&mut Ui) -> Option<UiEvent>,
) -> Option<UiEvent> {
    let mode = toolbar(ui, touched, state, theme);
    let paths = match mode {
        BaseMode::Cumulative => touched.cumulative,
        _ => touched.paths,
    };
    bases.want(touched.pinned, paths.iter());
    if !paths
        .iter()
        .all(|path| bases.is_known(touched.pinned, path))
    {
        progress(ui, touched.pinned, bases, theme);
        return raw(ui);
    }
    if mode == BaseMode::Raw {
        return raw(ui);
    }
    for path in paths {
        lazily(ui, path, |ui| {
            file(ui, (touched, path), (state, bases), mode, theme);
            None
        });
    }
    None
}

fn file(
    ui: &mut Ui,
    (touched, path): (&Touched<'_>, &str),
    (state, bases): (&mut BaseState, &UpstreamBases),
    mode: BaseMode,
    theme: &Theme,
) {
    let patches = &touched.patches[..=touched.place];
    let known = bases.text(touched.pinned, path);
    let is_new = known.is_none();
    if is_new && !is_created(patches, path) {
        card(ui, theme, |ui| {
            ui.set_width(ui.available_width());
            ui.label(meta(path, theme).monospace().color(theme.text));
            ui.label(meta(tr_views!(base_absent), theme).color(theme.warn));
            let icon = Some(IconKind::Code);
            if pill_button(ui, icon, tr_views!(raw_diff), false, theme).clicked() {
                state.mode = BaseMode::Raw;
            }
        });
        return;
    }
    let base = known.unwrap_or_default();
    let applied = remembered(ui, ("applied", path), (base, patches), || {
        apply_patch_series(path, base, patches, touched.place)
    });
    match mode {
        BaseMode::Preview => preview(ui, path, &applied, theme),
        BaseMode::Cumulative => {
            if applied.cumulative_approximate {
                ui.label(meta(tr_views!(approximate_comparison), theme));
            }
            let lines = &applied.cumulative_lines;
            panel(ui, (path, is_new), (&applied, lines), state, theme);
        }
        _ => {
            let lines = &applied.selected_lines;
            panel(ui, (path, is_new), (&applied, lines), state, theme);
        }
    }
}

fn panel(
    ui: &mut Ui,
    (path, is_new): (&str, bool),
    (applied, lines): (&AppliedFilePatch, &[DiffLine]),
    state: &mut BaseState,
    theme: &Theme,
) {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        let size = Vec2::new(ui.available_width(), HEAD_HEIGHT);
        let head = ui.allocate_exact_size(size, Sense::hover()).0;
        let is_target = state.jump.as_deref() == Some(path);
        let jump = is_target.then(|| state.changes.get(path).copied());
        let shown = Shown {
            path,
            lines,
            is_whole: state.is_whole,
            jump: jump.flatten(),
        };
        diff_lines(ui, &shown, &mut state.opened, theme);
        if is_target {
            state.jump = None;
        }
        let lowest = (ui.min_rect().bottom() - HEAD_HEIGHT).max(head.top());
        let top = ui.clip_rect().top().clamp(head.top(), lowest);
        let place = Rect::from_min_size(Pos2::new(head.left(), top), size);
        let cover = place.expand2(Vec2::new(4.0, 0.0));
        ui.painter().rect_filled(cover, cr(0.0), theme.surface);
        let layout = Layout::right_to_left(Align::Center);
        let mut bar = ui.new_child(UiBuilder::new().max_rect(place).layout(layout));
        head_bar(&mut bar, (path, is_new), (applied, lines), state, theme);
    });
}

fn failure(ui: &mut Ui, applied: &AppliedFilePatch, theme: &Theme) {
    if applied.failed_hunks > 0 {
        let text = format!(tr_views!(failed_hunks_fmt), count = applied.failed_hunks);
        badge(ui, &text, theme.warn, theme);
    }
}

fn head_bar(
    ui: &mut Ui,
    (path, is_new): (&str, bool),
    (applied, lines): (&AppliedFilePatch, &[DiffLine]),
    state: &mut BaseState,
    theme: &Theme,
) {
    let count = |kind| lines.iter().filter(|line| line.kind == kind).count();
    let total = changes(lines).len();
    if total > 0 {
        let current = state.changes.get(path).copied();
        let next = current.map_or(0, |at| (at + 1) % total);
        let before = current.map_or(total - 1, |at| (at + total - 1) % total);
        for (label, target) in [
            (tr_views!(next_change), next),
            (tr_views!(previous_change), before),
        ] {
            if pill_button(ui, None, label, false, theme).clicked() {
                state.changes.insert(path.to_owned(), target);
                state.jump = Some(path.to_owned());
                ui.ctx().request_repaint();
            }
        }
        let text = match current {
            Some(at) => format!(tr_views!(change_of_fmt), place = at + 1, count = total),
            None => format!(tr_views!(changes_fmt), count = total),
        };
        ui.label(meta(text, theme));
    }
    let removed = ["-", &count(DiffLineKind::Removed).to_string()].concat();
    let added = ["+", &count(DiffLineKind::Added).to_string()].concat();
    badge(ui, &removed, theme.danger, theme);
    badge(ui, &added, theme.ok, theme);
    failure(ui, applied, theme);
    if is_new {
        badge(ui, tr_views!(new_file), theme.ok, theme);
    }
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let font = FontId::monospace(12.0);
    let galley = elided(ui.painter(), path, font, theme.text, rect.width() - 4.0);
    paint_left(ui.painter(), rect.left_center(), galley);
    response.on_hover_text(path);
}

fn rendered(ui: &mut Ui, path: &str, text: &str, is_source: bool, theme: &Theme) {
    let is_markdown = path.ends_with(".md");
    if is_markdown && !is_source {
        ui.push_id(path, |ui| markdown_preview(ui, body(text), theme));
        return;
    }
    let kind = highlight_kind_for_path(path);
    ScrollArea::horizontal()
        .id_salt(("whole", path))
        .show(ui, |ui| {
            ui.add(Label::new(highlighted(text, kind, theme)).extend());
        });
}

fn preview(ui: &mut Ui, path: &str, applied: &AppliedFilePatch, theme: &Theme) {
    let text = &applied.after_selected;
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(meta(path, theme).monospace().color(theme.text));
            if applied.failed_hunks > 0 {
                badge(ui, tr_views!(incomplete_preview), theme.warn, theme);
                failure(ui, applied, theme);
            }
        });
        ui.separator();
        if text.trim().is_empty() {
            ui.label(meta(tr_views!(empty_file), theme));
        } else {
            rendered(ui, path, text, false, theme);
        }
    });
}

pub(crate) fn upstream_page(
    ui: &mut Ui,
    overlay: &Overlay,
    (state, bases): (&mut BaseState, &mut UpstreamBases),
    theme: &Theme,
) {
    let Some(pinned) = pinned(Some(&overlay.upstream), Some(&overlay.pin)) else {
        return;
    };
    let folder = overlay.path.trim_start_matches("./").trim_end_matches('/');
    let path = match folder {
        "" | "." => "SKILL.md".to_owned(),
        file if file.ends_with(".md") => file.to_owned(),
        folder => [folder, "SKILL.md"].join("/"),
    };
    bases.want(&pinned, std::iter::once(&path));
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            let title = tr_views!(upstream_file);
            section_header(ui, IconKind::Globe, title, None, theme);
            origin(ui, &pinned, theme);
            let icon = Some(IconKind::Code);
            let label = tr_remote!(open_source);
            if pill_button(ui, icon, label, state.is_source, theme).clicked() {
                state.is_source = !state.is_source;
            }
        });
        ui.label(meta(&path, theme).monospace());
        if !bases.is_known(&pinned, &path) {
            progress(ui, &pinned, bases, theme);
            return;
        }
        ui.separator();
        match bases.text(&pinned, &path) {
            Some(text) => rendered(ui, &path, text, state.is_source, theme),
            None => {
                ui.label(meta(tr_views!(base_absent), theme).color(theme.warn));
            }
        }
    });
}
