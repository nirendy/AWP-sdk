use crate::settings::Settings;
use crate::state::{Action, Leave, Notice, Studio};
use crate::views;
use awp_ui::{
    IconKind, PaletteEntry, PaletteState, Theme, ThemeKind, UiEvent, apply_theme,
    command_palette_modal, configure_fonts, document_entries, empty_state, import_modal,
    import_targets, paint_backdrop, publish_modal, symbol_entries, tr, tr_remote, tr_views,
    with_alpha,
};
use egui::{Frame, Key, Margin, Modifiers, Panel, Stroke, Ui, ViewportCommand};
use std::path::PathBuf;

pub struct StudioApp {
    pub studio: Studio,
    settings: Settings,
    settings_path: Option<PathBuf>,
    theme: Theme,
    palette: PaletteState,
}

impl StudioApp {
    pub fn new(
        ctx: &egui::Context,
        root: PathBuf,
        settings: Settings,
        settings_path: Option<PathBuf>,
    ) -> Self {
        configure_fonts(ctx);
        let theme = apply_theme(ctx, settings.theme);
        let mut studio = Studio::default();
        studio.request_open(root, ctx);
        Self {
            studio,
            settings,
            settings_path,
            theme,
            palette: PaletteState::default(),
        }
    }

    pub fn show(&mut self, root: &mut Ui) {
        let ctx = root.ctx().clone();
        if let Some(workspace) = self.studio.poll(&ctx) {
            self.settings.workspace = Some(workspace);
            self.save_settings();
        }
        if ctx.input(|input| input.viewport().close_requested()) && !self.studio.request_close() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        let mut actions = Vec::new();
        if !self.studio.publish.open && !self.studio.import.open {
            actions.extend(shortcuts(&ctx));
        }
        paint_backdrop(
            &ctx.layer_painter(egui::LayerId::background()),
            ctx.viewport_rect(),
            &self.theme,
        );
        self.panels(root, &mut actions);
        if self.palette.open {
            let entries = palette_entries(&self.studio);
            actions.extend(command_palette_modal(
                &ctx,
                &mut self.palette,
                &entries,
                &self.theme,
            ));
        }
        let publish = publish_modal(&ctx, &mut self.studio.publish, &self.theme);
        actions.extend(publish.map(Action::Publish));
        if self.studio.import.open
            && let Some(session) = &self.studio.session
        {
            let targets = import_targets(&session.snapshot);
            let import = import_modal(&ctx, &mut self.studio.import, &targets, &self.theme);
            actions.extend(import.map(Action::Import));
        }
        if !actions.is_empty() {
            ctx.request_repaint();
        }
        for action in actions {
            self.run(action, &ctx);
        }
        self.studio.fetch_upstream(&ctx);
    }

    fn panels(&mut self, root: &mut Ui, actions: &mut Vec<Action>) {
        let theme = self.theme;
        let studio = &mut self.studio;
        let bar = |margin| {
            Frame::new()
                .fill(with_alpha(theme.surface, 0.78))
                .stroke(Stroke::new(1.0_f32, with_alpha(theme.stroke, 0.7)))
                .inner_margin(margin)
        };
        Panel::top("awp_top")
            .frame(bar(Margin::symmetric(10, 8)))
            .show(root, |ui| views::top_bar(ui, studio, &theme, actions));
        if let Some(notice) = &studio.notice {
            Panel::top("awp_notice")
                .frame(bar(Margin::symmetric(12, 5)))
                .show(root, |ui| views::notice_bar(ui, notice, &theme, actions));
        }
        let page = Frame::new().inner_margin(Margin::same(8));
        if studio.opening().is_some() || studio.session.is_none() {
            egui::CentralPanel::default()
                .frame(page)
                .show(root, |ui| start_page(ui, studio, &theme));
            return;
        }
        Panel::left("awp_rail")
            .resizable(false)
            .exact_size(50.0)
            .frame(bar(Margin::same(7)))
            .show(root, |ui| views::section_rail(ui, studio, &theme));
        if let Some(session) = &mut studio.session {
            Panel::left("awp_explorer")
                .resizable(true)
                .default_size(236.0)
                .size_range(180.0..=320.0)
                .frame(bar(Margin::same(9)))
                .show(root, |ui| {
                    let scope = (studio.section, &studio.filter);
                    views::explorer(ui, session, scope, &theme, actions);
                });
        }
        let dock = if studio.dock_open {
            Panel::bottom("awp_dock")
                .resizable(true)
                .default_size(230.0)
                .size_range(130.0..=380.0)
        } else {
            Panel::bottom("awp_dock_closed").resizable(false)
        };
        dock.frame(bar(Margin::symmetric(10, 7)))
            .show(root, |ui| views::dock(ui, studio, &theme, actions));
        egui::CentralPanel::default()
            .frame(page)
            .show(root, |ui| views::center(ui, studio, &theme, actions));
    }

    pub fn run(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Open(path) => self.studio.request_open(path, ctx),
            Action::Save => self.studio.save_active(ctx),
            Action::SaveAll => self.studio.save_all(ctx),
            Action::Compile => self.studio.compile(),
            Action::Theme(kind) => {
                self.theme = apply_theme(ctx, kind);
                self.settings.theme = kind;
                self.save_settings();
            }
            Action::Palette => self.palette.toggle(),
            Action::ShowDock(tab) => {
                self.studio.dock = tab;
                self.studio.dock_open = true;
            }
            Action::ClearSelection => {
                if let Some(session) = &mut self.studio.session {
                    session.clear_selection();
                }
            }
            Action::Confirm => {
                self.studio.confirm(ctx);
                if self.studio.closing {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Action::Dismiss => self.studio.notice = None,
            Action::Refresh => self.studio.refresh(ctx),
            Action::Scope(filter) => self.studio.show_scope(filter),
            Action::Filter(filter) => self.studio.filter = filter,
            Action::Import(action) => self.studio.act_on_import(action, ctx),
            Action::DropProposal(proposal) => {
                if let Some(session) = &mut self.studio.session {
                    session.dismiss(&proposal);
                }
            }
            Action::AskDiscard(file) => {
                let leave = Leave::Discard(file.clone());
                self.studio.notice = Some(Notice::Unsaved(leave, vec![file]));
            }
            Action::Publish(action) => self.studio.act_on_publish(action, ctx),
            Action::Ui(event) => self.studio.apply(event),
        }
    }

    fn save_settings(&mut self) {
        if let Some(path) = &self.settings_path
            && let Err(error) = self.settings.save(path)
        {
            self.studio.notice = Some(Notice::SettingsFailed(format!("{error:#}")));
        }
    }
}

impl eframe::App for StudioApp {
    fn ui(&mut self, root: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(root);
    }
}

fn start_page(ui: &mut Ui, studio: &Studio, theme: &Theme) {
    ui.add_space(ui.available_height() * 0.3);
    if let Some(path) = studio.opening() {
        let title = format!(tr!(opening_fmt), path = path.display());
        empty_state(ui, IconKind::Folder, &title, "", theme);
        ui.vertical_centered(|ui| ui.spinner());
    } else if let Some(problem) = &studio.problem {
        let hint = tr!(open_workspace_hint);
        empty_state(ui, IconKind::Error, &problem.text(), hint, theme);
    } else {
        let hint = tr!(open_workspace_hint);
        empty_state(ui, IconKind::Folder, tr!(open_workspace), hint, theme);
    }
}

fn shortcuts(ctx: &egui::Context) -> Vec<Action> {
    ctx.input_mut(|input| {
        [
            (Modifiers::COMMAND, Key::K, Action::Palette),
            (
                Modifiers::COMMAND | Modifiers::SHIFT,
                Key::S,
                Action::SaveAll,
            ),
            (Modifiers::COMMAND, Key::S, Action::Save),
        ]
        .into_iter()
        .filter_map(|(modifiers, key, action)| input.consume_key(modifiers, key).then_some(action))
        .collect()
    })
}

fn palette_entries(studio: &Studio) -> Vec<PaletteEntry<Action>> {
    let Some(session) = &studio.session else {
        return ThemeKind::ALL.map(theme_entry).into();
    };
    let symbols = symbol_entries(&session.snapshot)
        .into_iter()
        .map(|entry| PaletteEntry {
            value: Action::Ui(UiEvent::Select(entry.value)),
            title: entry.title,
            detail: entry.detail,
            icon: entry.icon,
        });
    let documents = document_entries(&session.snapshot)
        .into_iter()
        .map(|entry| PaletteEntry {
            value: Action::Ui(UiEvent::OpenDocument(entry.value)),
            title: entry.title,
            detail: entry.detail,
            icon: entry.icon,
        });
    let is_remote = session.manifest().is_some();
    let refresh = (Action::Refresh, tr_remote!(refresh), IconKind::Refresh);
    let import = Action::Ui(UiEvent::BeginImport);
    let commands = [
        (import, tr_views!(import_skill), IconKind::Import),
        (Action::Compile, tr!(compile), IconKind::Compile),
        (Action::SaveAll, tr!(save_all), IconKind::Save),
    ]
    .into_iter()
    .chain(is_remote.then_some(refresh))
    .map(|(value, title, icon)| PaletteEntry {
        value,
        title: title.to_owned(),
        detail: String::new(),
        icon,
    });
    symbols
        .chain(documents)
        .chain(commands)
        .chain(ThemeKind::ALL.map(theme_entry))
        .collect()
}

fn theme_entry(kind: ThemeKind) -> PaletteEntry<Action> {
    PaletteEntry {
        value: Action::Theme(kind),
        title: kind.label().to_owned(),
        detail: tr!(theme).to_owned(),
        icon: IconKind::Palette,
    }
}
