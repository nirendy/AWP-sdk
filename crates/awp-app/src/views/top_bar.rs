use super::proposals::proposal_menu;
use super::scope_picker::{chosen_chips, scope_picker};
use crate::scope::{Filter, ScopeFilter};
use crate::session::Session;
use crate::state::{Action, DockTab, Notice, Studio, Tone};
use awp_core::{WorkspaceSnapshot, WorkspaceStats};
use awp_ui::{
    IconKind, Theme, ThemeKind, badge, icon_button, paint_icon, pill_button, remote_status_pill,
    tr, tr_remote, tr_views,
};
use egui::{Align, Key, Label, Layout, RichText, ScrollArea, Sense, TextEdit, Ui, Vec2};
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
                let is_remote = session
                    .active_source()
                    .is_some_and(|source| !source.origin.is_local());
                let is_locked = session
                    .active_source()
                    .is_some_and(|source| !awp_workspace::is_editable(source));
                let save = if is_remote {
                    tr_remote!(publish)
                } else {
                    tr!(save)
                };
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
                    (IconKind::Save, save, active_unsaved, Action::Save),
                ] {
                    let is_enabled = action != Action::Save || !is_locked;
                    let button = ui.add_enabled_ui(is_enabled, |ui| {
                        pill_button(ui, Some(icon), label, highlighted, theme)
                    });
                    if button.inner.clicked() {
                        actions.push(action);
                    }
                }
                ui.separator();
                status(
                    ui,
                    &session.snapshot,
                    studio.filter.stats(&session.snapshot),
                    theme,
                    actions,
                );
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                path_field(ui, studio, theme, actions);
            });
        });
    });
    if studio.opening().is_none()
        && let Some(session) = studio.session.as_ref().filter(|s| s.manifest().is_some())
    {
        let is_syncing = studio.is_syncing();
        let filter = &studio.filter;
        let search = &mut studio.picker;
        ui.horizontal(|ui| {
            categories(ui, filter, theme, actions);
            scope_picker(ui, (&session.snapshot, filter), search, theme, actions);
            sources(ui, session, is_syncing, theme, actions);
        });
        chosen_chips(ui, &session.snapshot, filter, theme, actions);
    }
}

fn categories(ui: &mut Ui, held: &Filter, theme: &Theme, actions: &mut Vec<Action>) {
    for filter in ScopeFilter::ALL {
        let is_replaced = filter == ScopeFilter::All && !held.picked.is_empty();
        let active = held.category == filter && !is_replaced;
        if pill_button(ui, filter.icon(), filter.title(), active, theme).clicked() {
            actions.push(Action::Scope(filter));
        }
    }
}

fn sources(
    ui: &mut Ui,
    session: &Session,
    is_syncing: bool,
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.add_enabled_ui(!is_syncing, |ui| {
            let label = if is_syncing {
                tr_remote!(state_syncing)
            } else {
                tr_remote!(refresh)
            };
            if pill_button(ui, Some(IconKind::Refresh), label, is_syncing, theme)
                .on_hover_text(tr_remote!(refresh_hint))
                .clicked()
            {
                actions.push(Action::Refresh);
            }
        });
        proposal_menu(ui, session, theme, actions);
        ScrollArea::horizontal()
            .id_salt("sources")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    for status in session.statuses(is_syncing) {
                        remote_status_pill(ui, &status, theme);
                    }
                });
            });
    });
}

fn status(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    stats: WorkspaceStats,
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let visible = |filtered: usize, total: usize| {
        if filtered == total {
            total.to_string()
        } else {
            format!(
                tr_views!(filtered_count_fmt),
                filtered = filtered,
                total = total
            )
        }
    };
    let total = snapshot.stats;
    let tokens = format!(tr!(trigger_tokens_fmt), count = total.total_trigger_tokens);
    badge(ui, &tokens, theme.accent, theme);
    for (count, text, color) in [
        (
            total.warning_count,
            format!(
                tr!(warnings_fmt),
                count = visible(stats.warning_count, total.warning_count)
            ),
            theme.warn,
        ),
        (
            total.error_count,
            format!(
                tr!(errors_fmt),
                count = visible(stats.error_count, total.error_count)
            ),
            theme.danger,
        ),
    ] {
        let color = if count == 0 { theme.ok } else { color };
        let place = ui.scope(|ui| badge(ui, &text, color, theme)).response;
        if place.interact(Sense::click()).clicked() {
            actions.push(Action::ShowDock(DockTab::Problems));
        }
    }
    let skills = format!(tr!(skills_count_fmt), count = snapshot.skills.len());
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
    let open = studio.session.as_ref();
    let open = open.filter(|session| path == session.location());
    let current = open.is_some();
    let refreshes = open.is_some_and(|session| session.manifest().is_some());
    let (icon, label) = if current {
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
