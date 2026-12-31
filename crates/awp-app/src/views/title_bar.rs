use super::menu::{Entry, menu};
use super::view_as::view_as;
use crate::commands::{Bindings, Command, workspace_commands};
use crate::state::{Action, Notice, Pane, Section, Studio, Tone};
use awp_ui::{
    Anchor, IconKind, Theme, ThemeKind, TutorialAction, chrome_button, icon_button, paint_icon,
    pill_button, remote_status_pill, tr, tr_delivery, tr_remote, tr_studio,
};
use egui::{Align, Key, Label, Layout, Popup, PopupCloseBehavior, RichText, Sense, TextEdit};
use egui::{Id, Rect, Ui, Vec2};
use std::path::PathBuf;

const ICON_SIZE: f32 = 26.0;
const ROOMY: f32 = 1000.0;

fn typed_path(input: &str) -> PathBuf {
    let input = input.trim();
    match (input.strip_prefix('~'), dirs::home_dir()) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
            home.join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(input),
    }
}

pub fn title_bar(ui: &mut Ui, studio: &mut Studio, theme: &Theme, actions: &mut Vec<Action>) {
    ui.spacing_mut().interact_size.y = ICON_SIZE;
    let width = ui.available_width();
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let place = more(ui, studio, theme, actions);
        studio.anchors.mark(Anchor::MoreMenu, place);
        help(ui, studio, theme, actions);
        let place = search(ui, width, theme, actions);
        studio.anchors.mark(Anchor::SearchButton, place);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let label = tr_delivery!(toggle_sidebar);
            if icon_button(ui, IconKind::Menu, ICON_SIZE, false, label, theme).clicked() {
                actions.push(Action::Toggle(Pane::Sidebar));
            }
            workspace(
                ui,
                studio,
                (width * 0.18).clamp(90.0, 240.0),
                theme,
                actions,
            );
            let room = (width * 0.5 - 150.0).clamp(80.0, 300.0);
            view_as(ui, studio, room, theme, actions);
        });
    });
}

fn help(ui: &mut Ui, studio: &Studio, theme: &Theme, actions: &mut Vec<Action>) {
    ui.add_enabled_ui(studio.session.is_some(), |ui| {
        let is_open = studio.tutorial.is_open;
        let locale = studio.shown.preferences.guide_locale;
        let caps = Bindings::active(ui.ctx(), studio)
            .keys(Command::Tour, locale)
            .caps;
        let mut label = locale.help_hint().to_owned();
        if let Some(key) = caps.first() {
            label.push_str(&format!(" ({})", ui.ctx().format_shortcut(key)));
        }
        if icon_button(ui, IconKind::Help, ICON_SIZE, is_open, &label, theme).clicked() {
            actions.push(Action::Tutorial(TutorialAction::Toggle));
        }
    });
}

fn search(ui: &mut Ui, width: f32, theme: &Theme, actions: &mut Vec<Action>) -> Rect {
    let label = tr_delivery!(search_commands);
    let button = if width < ROOMY {
        icon_button(ui, IconKind::Search, ICON_SIZE, false, label, theme)
    } else {
        chrome_button(ui, (Some(IconKind::Search), label), (false, 260.0), theme).on_hover_text(
            Command::Palette
                .shortcuts()
                .iter()
                .map(|key| ui.ctx().format_shortcut(key))
                .collect::<Vec<_>>()
                .join(" / "),
        )
    };
    if button.clicked() {
        actions.push(Action::Palette);
    }
    button.rect
}

fn workspace_name(studio: &Studio) -> String {
    let Some(session) = &studio.session else {
        return tr_delivery!(workspace).to_owned();
    };
    if let Some(manifest) = session.manifest() {
        return manifest.name.clone();
    }
    let folder = session.location().file_name();
    folder.map_or_else(
        || session.location().display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn workspace(
    ui: &mut Ui,
    studio: &mut Studio,
    width: f32,
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let name = workspace_name(studio);
    let opened = chrome_button(ui, (Some(IconKind::Folder), &name), (false, width), theme);
    let place = opened.rect;
    if opened.on_hover_text(tr_studio!(sources_open)).clicked() {
        actions.push(Action::Section(Section::Sources));
    }
    let label = tr_studio!(workspace_switch);
    let button = icon_button(ui, IconKind::ChevronDown, 20.0, false, label, theme);
    let place = place.union(button.rect);
    studio.anchors.mark(Anchor::WorkspaceButton, place);
    Popup::menu(&button)
        .id(Id::unique("awp-workspace-menu"))
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(tr_delivery!(open_other)).color(theme.text_dim));
            path_field(ui, studio, theme, actions);
            let is_syncing = studio.is_syncing();
            let Some(session) = &studio.session else {
                return;
            };
            if session.manifest().is_none() {
                return;
            }
            ui.add_space(6.0);
            ui.label(RichText::new(tr_delivery!(sources)).color(theme.text_dim));
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                for status in session.statuses(is_syncing) {
                    remote_status_pill(ui, &status, theme);
                }
            });
        });
}

fn path_field(ui: &mut Ui, studio: &mut Studio, theme: &Theme, actions: &mut Vec<Action>) {
    let field = ui.add(
        TextEdit::singleline(&mut studio.path_input)
            .hint_text(tr!(workspace_path))
            .desired_width(f32::INFINITY),
    );
    let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    let path = typed_path(&studio.path_input);
    let open = studio.session.as_ref();
    let open = open.filter(|session| path == session.location());
    let refreshes = open.is_some_and(|session| session.manifest().is_some());
    let (icon, label) = if open.is_some() {
        (IconKind::Refresh, tr!(reload))
    } else {
        (IconKind::Folder, tr!(open))
    };
    let clicked = pill_button(ui, Some(icon), label, false, theme).clicked();
    if (entered || clicked) && !studio.path_input.trim().is_empty() {
        actions.push(if refreshes {
            Action::Refresh
        } else {
            Action::Open(path)
        });
        ui.close();
    }
}

fn more(ui: &mut Ui, studio: &Studio, theme: &Theme, actions: &mut Vec<Action>) -> Rect {
    let label = tr_delivery!(more_actions);
    let button = icon_button(ui, IconKind::More, ICON_SIZE, false, label, theme);
    Popup::menu(&button)
        .id(Id::unique("awp-more-menu"))
        .show(|ui| {
            ui.set_width(240.0);
            let mut entries = Vec::new();
            let mut add = |icon, label: &str, action| {
                entries.push(Entry::Choice(icon, label.to_owned(), action));
            };
            if let Some(session) = &studio.session {
                let locale = studio.shown.preferences.guide_locale;
                let source = session.active_source();
                if source.is_some_and(awp_workspace::is_editable) {
                    let is_remote = source.is_some_and(|file| !file.origin.is_local());
                    let save = match is_remote {
                        true => tr_remote!(publish),
                        false => Command::Save.label(locale),
                    };
                    add(IconKind::Save, save, Action::Save);
                }
                for (icon, label, action) in
                    workspace_commands(session.manifest().is_some(), locale)
                {
                    add(icon, label, action);
                }
                let output = session.output().map(|item| item.label.as_str());
                if output.is_some() {
                    let label = format!(
                        tr_studio!(compile_to_fmt),
                        name = output.unwrap_or_default()
                    );
                    add(IconKind::Folder, &label, Action::Section(Section::Sources));
                }
                let details = Action::Toggle(Pane::Inspector);
                add(IconKind::Panel, tr_delivery!(toggle_inspector), details);
            }
            for section in [Section::Search, Section::Sources, Section::Settings] {
                let label = section.title().to_owned();
                entries.push(Entry::Choice(
                    section.icon(),
                    label,
                    Action::Section(section),
                ));
            }
            if studio.session.is_some() {
                let label = studio.shown.preferences.guide_locale.menu().to_owned();
                let start = Action::Tutorial(TutorialAction::Start);
                entries.push(Entry::Choice(IconKind::Help, label, start));
            }
            entries.push(Entry::Label(tr!(theme)));
            for kind in ThemeKind::ALL {
                let icon = match kind == theme.kind {
                    true => IconKind::Check,
                    false => IconKind::Palette,
                };
                let choice = Entry::Choice(icon, kind.label().to_owned(), Action::Theme(kind));
                entries.push(choice);
            }
            actions.extend(menu(ui, "more", &entries, theme));
        });
    button.rect
}

pub fn notice_bar(ui: &mut Ui, notice: &Notice, theme: &Theme, actions: &mut Vec<Action>) {
    let (icon, color) = match notice.tone() {
        Tone::Done => (IconKind::Check, theme.ok),
        Tone::Question => (IconKind::Warning, theme.warn),
        Tone::Failure => (IconKind::Error, theme.danger),
    };
    ui.spacing_mut().interact_size.y = ICON_SIZE;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
        paint_icon(ui.painter(), rect, icon, color, 1.5);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, IconKind::Close, ICON_SIZE, false, tr!(dismiss), theme).clicked() {
                actions.push(Action::Dismiss);
            }
            if let Some(label) = notice.confirmation()
                && pill_button(ui, None, label, false, theme).clicked()
            {
                actions.push(Action::Confirm);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let text = RichText::new(notice.text()).color(theme.text);
                ui.add(Label::new(text).truncate());
            });
        });
    });
}
