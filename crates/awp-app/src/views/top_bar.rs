use crate::state::{Action, DockTab, Notice, Studio, Tone};
use awp_core::WorkspaceStats;
use awp_ui::{IconKind, Theme, ThemeKind, badge, icon_button, paint_icon, pill_button, tr};
use egui::{Align, Key, Label, Layout, RichText, Sense, TextEdit, Ui, Vec2};
use std::path::PathBuf;

const ICON_SIZE: f32 = 26.0;

fn typed_path(input: &str) -> PathBuf {
    let input = input.trim();
    match (input.strip_prefix('~'), dirs::home_dir()) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
            home.join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(input),
    }
}

pub fn top_bar(ui: &mut Ui, studio: &mut Studio, theme: &Theme, actions: &mut Vec<Action>) {
    ui.spacing_mut().interact_size.y = ICON_SIZE;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            theme_menu(ui, theme, actions);
            if icon_button(
                ui,
                IconKind::Search,
                ICON_SIZE,
                false,
                tr!(command_palette),
                theme,
            )
            .clicked()
            {
                actions.push(Action::Palette);
            }
            if let Some(session) = &studio.session {
                let unsaved = session.dirty();
                let active_unsaved = session
                    .active_source()
                    .is_some_and(|source| unsaved.contains(&source.id));
                for (icon, label, highlighted, action) in [
                    (IconKind::Compile, tr!(compile), false, Action::Compile),
                    (
                        IconKind::Save,
                        tr!(save_all),
                        !unsaved.is_empty(),
                        Action::SaveAll,
                    ),
                    (IconKind::Save, tr!(save), active_unsaved, Action::Save),
                ] {
                    if pill_button(ui, Some(icon), label, highlighted, theme).clicked() {
                        actions.push(action);
                    }
                }
                ui.separator();
                status(
                    ui,
                    session.snapshot.skills.len(),
                    session.snapshot.stats,
                    theme,
                    actions,
                );
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                path_field(ui, studio, theme, actions);
            });
        });
    });
}

fn status(
    ui: &mut Ui,
    skills: usize,
    stats: WorkspaceStats,
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let tokens = format!(tr!(trigger_tokens_fmt), count = stats.total_trigger_tokens);
    badge(ui, &tokens, theme.accent, theme);
    for (count, text, color) in [
        (
            stats.warning_count,
            format!(tr!(warnings_fmt), count = stats.warning_count),
            theme.warn,
        ),
        (
            stats.error_count,
            format!(tr!(errors_fmt), count = stats.error_count),
            theme.danger,
        ),
    ] {
        let color = if count == 0 { theme.ok } else { color };
        let place = ui.scope(|ui| badge(ui, &text, color, theme)).response;
        if place.interact(Sense::click()).clicked() {
            actions.push(Action::ShowDock(DockTab::Problems));
        }
    }
    let skills = format!(tr!(skills_count_fmt), count = skills);
    badge(ui, &skills, theme.neutral, theme);
}

fn path_field(ui: &mut Ui, studio: &mut Studio, theme: &Theme, actions: &mut Vec<Action>) {
    let width = (ui.available_width() - 100.0).max(80.0);
    let field = ui.add(
        TextEdit::singleline(&mut studio.path_input)
            .hint_text(tr!(workspace_path))
            .desired_width(width),
    );
    let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    let path = typed_path(&studio.path_input);
    let current = studio
        .session
        .as_ref()
        .and_then(|session| session.snapshot.root_path.as_deref())
        .is_some_and(|root| path.as_os_str() == root);
    let (icon, label) = if current {
        (IconKind::Refresh, tr!(reload))
    } else {
        (IconKind::Folder, tr!(open))
    };
    let clicked = pill_button(ui, Some(icon), label, false, theme).clicked();
    if (entered || clicked) && !studio.path_input.trim().is_empty() {
        actions.push(Action::Open(path));
    }
}

fn theme_menu(ui: &mut Ui, theme: &Theme, actions: &mut Vec<Action>) {
    let button = icon_button(ui, IconKind::Palette, ICON_SIZE, false, tr!(theme), theme);
    egui::Popup::menu(&button).show(|ui| {
        for kind in ThemeKind::ALL {
            if pill_button(ui, None, kind.label(), kind == theme.kind, theme).clicked() {
                actions.push(Action::Theme(kind));
            }
        }
    });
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
