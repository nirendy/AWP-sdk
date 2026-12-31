use crate::icons::{IconKind, icon_button};
use crate::studio_parts::hinted_badge;
use crate::theme::{Theme, ThemeKind};
use crate::widgets::{badge, card, meta, pill_button, section_header};
use crate::{Locale, tr_studio};
use egui::{Align, Color32, Label, Layout, RichText, ScrollArea, Ui, Vec2};

pub const TEXT_SIZES: std::ops::RangeInclusive<u16> = 50..=300;

const NAME: f32 = 280.0;
const ORIGIN: f32 = 180.0;
const WIDE: f32 = 760.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueSource {
    Default,
    User,
    Workspace,
    LocalSession,
}

impl ValueSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => tr_studio!(from_default),
            Self::User => tr_studio!(from_user),
            Self::Workspace => tr_studio!(from_workspace),
            Self::LocalSession => tr_studio!(from_session),
        }
    }

    fn look(self, theme: &Theme) -> (Color32, &'static str) {
        match self {
            Self::Default => (theme.neutral, tr_studio!(from_default_hint)),
            Self::User => (theme.accent, tr_studio!(from_user_hint)),
            Self::Workspace => (theme.ok, tr_studio!(from_workspace_hint)),
            Self::LocalSession => (theme.accent2, tr_studio!(from_session_hint)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Theme,
    TextSize,
    Keymap,
    RestoreSession,
    OutputTarget,
    Tutorial,
}

impl Setting {
    fn title(self, locale: Locale) -> (&'static str, &'static str) {
        match self {
            Self::Theme => (tr_studio!(setting_theme), tr_studio!(setting_theme_hint)),
            Self::TextSize => (tr_studio!(setting_text), tr_studio!(setting_text_hint)),
            Self::Keymap => (tr_studio!(setting_keys), tr_studio!(setting_keys_hint)),
            Self::RestoreSession => (
                tr_studio!(setting_restore),
                tr_studio!(setting_restore_hint),
            ),
            Self::OutputTarget => (tr_studio!(setting_output), tr_studio!(setting_output_hint)),
            Self::Tutorial => (locale.setting(), locale.setting_hint()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsAction {
    Theme(ThemeKind),
    TextSize(u16),
    Vim(bool),
    Restore(bool),
    Output(String),
    StartTutorial,
    Reset(Setting),
}

pub struct OutputChoice<'a> {
    pub targets: Vec<(&'a str, &'a str)>,
    pub chosen: Option<&'a str>,
    pub path: String,
    pub source: ValueSource,
}

pub struct SettingsPage<'a> {
    pub locale: Locale,
    pub theme: (ThemeKind, ValueSource),
    pub text_size: (u16, ValueSource),
    pub vim: (bool, ValueSource),
    pub restore: (bool, ValueSource),
    pub tutorial: (bool, ValueSource),
    pub output: Option<OutputChoice<'a>>,
    pub files: Vec<(&'static str, Option<String>)>,
}

fn setting(
    ui: &mut Ui,
    (setting, source): (Setting, ValueSource),
    locale: Locale,
    theme: &Theme,
    control: impl FnOnce(&mut Ui) -> Option<SettingsAction>,
) -> Option<SettingsAction> {
    let (title, hint) = setting.title(locale);
    let is_wide = ui.available_width() >= WIDE;
    let mut action = None;
    let name = |ui: &mut Ui, width: f32| {
        ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(width);
            let title = RichText::new(title).size(13.5).color(theme.text);
            ui.add(Label::new(title).wrap());
            ui.add(Label::new(meta(hint, theme)).wrap());
        });
    };
    let origin = |ui: &mut Ui| {
        let (color, hint) = source.look(theme);
        hinted_badge(ui, (source.label(), color), hint, theme);
        let reset = source != ValueSource::Default && source != ValueSource::Workspace;
        let label = tr_studio!(reset);
        let is_reset = reset
            && pill_button(ui, Some(IconKind::Refresh), label, false, theme)
                .on_hover_text(tr_studio!(reset_hint))
                .clicked();
        is_reset.then_some(SettingsAction::Reset(setting))
    };
    if is_wide {
        ui.horizontal_top(|ui| {
            name(ui, NAME);
            ui.add_space(12.0);
            let width = ui.available_width() - ORIGIN - 12.0;
            ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(width);
                action = ui.horizontal_wrapped(control).inner;
            });
            action = ui.horizontal(origin).inner.or(action.take());
        });
    } else {
        let width = ui.available_width();
        name(ui, width);
        action = ui.horizontal_wrapped(control).inner;
        action = ui.horizontal(origin).inner.or(action.take());
    }
    ui.separator();
    action
}

fn text_size(ui: &mut Ui, size: u16, theme: &Theme) -> Option<SettingsAction> {
    let smaller = tr_studio!(setting_smaller);
    let larger = tr_studio!(setting_larger);
    let mut chosen = None;
    if pill_button(ui, None, "−", false, theme)
        .on_hover_text(smaller)
        .clicked()
    {
        chosen = Some(size.saturating_sub(10));
    }
    let percent = [&size.to_string(), "%"].join("");
    ui.label(RichText::new(percent).size(14.0).color(theme.text));
    if pill_button(ui, None, "+", false, theme)
        .on_hover_text(larger)
        .clicked()
    {
        chosen = Some(size + 10);
    }
    ui.add_space(8.0);
    for preset in [90, 100, 110, 125, 150] {
        let label = [&preset.to_string(), "%"].join("");
        if pill_button(ui, None, &label, size == preset, theme).clicked() {
            chosen = Some(preset);
        }
    }
    let chosen = chosen?.clamp(*TEXT_SIZES.start(), *TEXT_SIZES.end());
    Some(SettingsAction::TextSize(chosen))
}

fn choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    items: &[(T, &str)],
    chosen: T,
    theme: &Theme,
) -> Option<T> {
    let mut picked = None;
    for (value, label) in items {
        if pill_button(ui, None, label, *value == chosen, theme).clicked() {
            picked = Some(*value);
        }
    }
    picked
}

pub fn settings_view(
    ui: &mut Ui,
    page: &SettingsPage<'_>,
    theme: &Theme,
) -> Option<SettingsAction> {
    ScrollArea::vertical()
        .id_salt("awp-settings")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.label(meta(tr_studio!(settings_hint), theme));
            ui.add_space(6.0);
            let action = card(ui, theme, |ui| {
                ui.set_width(ui.available_width());
                rows(ui, page, theme)
            });
            ui.add_space(8.0);
            card(ui, theme, |ui| {
                ui.set_width(ui.available_width());
                files(ui, &page.files, theme);
            });
            action
        })
        .inner
}

fn rows(ui: &mut Ui, page: &SettingsPage<'_>, theme: &Theme) -> Option<SettingsAction> {
    let locale = page.locale;
    let kinds = ThemeKind::ALL.map(|kind| (kind, kind.label()));
    let mut action = setting(ui, (Setting::Theme, page.theme.1), locale, theme, |ui| {
        choice(ui, &kinds, page.theme.0, theme).map(SettingsAction::Theme)
    });
    let size = setting(
        ui,
        (Setting::TextSize, page.text_size.1),
        locale,
        theme,
        |ui| text_size(ui, page.text_size.0, theme),
    );
    let keymaps = [
        (false, tr_studio!(keys_default)),
        (true, tr_studio!(keys_vim)),
    ];
    let keymap = setting(ui, (Setting::Keymap, page.vim.1), locale, theme, |ui| {
        choice(ui, &keymaps, page.vim.0, theme).map(SettingsAction::Vim)
    });
    let switch = [
        (true, tr_studio!(switch_on)),
        (false, tr_studio!(switch_off)),
    ];
    let restore = (Setting::RestoreSession, page.restore.1);
    let restore = setting(ui, restore, locale, theme, |ui| {
        choice(ui, &switch, page.restore.0, theme).map(SettingsAction::Restore)
    });
    let tutorial = setting(
        ui,
        (Setting::Tutorial, page.tutorial.1),
        locale,
        theme,
        |ui| {
            let (status, color) = match page.tutorial.0 {
                true => (page.locale.completed(), theme.ok),
                false => (page.locale.not_completed(), theme.neutral),
            };
            badge(ui, status, color, theme);
            let icon = Some(IconKind::Help);
            let label = page.locale.setting_start();
            let is_started = pill_button(ui, icon, label, false, theme).clicked();
            is_started.then_some(SettingsAction::StartTutorial)
        },
    );
    action = action.or(size).or(keymap).or(restore).or(tutorial);
    let Some(output) = &page.output else {
        return action;
    };
    let chosen = setting(
        ui,
        (Setting::OutputTarget, output.source),
        locale,
        theme,
        |ui| {
            let picked = choice(
                ui,
                &output.targets,
                output.chosen.unwrap_or_default(),
                theme,
            );
            ui.label(meta(&output.path, theme).monospace());
            picked.map(|id| SettingsAction::Output(id.to_owned()))
        },
    );
    action.or(chosen)
}

fn files(ui: &mut Ui, files: &[(&'static str, Option<String>)], theme: &Theme) {
    section_header(ui, IconKind::Folder, tr_studio!(files_kept), None, theme);
    for (name, path) in files {
        ui.horizontal(|ui| {
            let place = ui.cursor().left();
            ui.label(RichText::new(*name).color(theme.text_dim));
            ui.add_space((place + 130.0 - ui.cursor().left()).max(0.0));
            let Some(path) = path else {
                ui.label(meta(tr_studio!(file_none), theme));
                return;
            };
            if icon_button(ui, IconKind::Document, 22.0, false, tr_studio!(copy), theme).clicked() {
                ui.ctx().copy_text(path.clone());
            }
            let text = RichText::new(path).monospace().size(12.0);
            ui.add(Label::new(text.color(theme.text)).truncate())
                .on_hover_text(path);
        });
    }
}
