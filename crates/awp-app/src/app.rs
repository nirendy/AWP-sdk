use crate::keyboard::{Keyboard, shortcuts};
use crate::layout::Showing;
use crate::settings::Settings;
use crate::state::{Action, Leave, Notice, Pane, Place, Section, Studio};
use crate::views;
use awp_ui::{
    Anchor, IconKind, NavKey, PaletteEntry, PaletteState, SettingsAction, Theme, ThemeKind,
    TutorialAction, TutorialAnchors, UiEvent, apply_theme, command_palette_modal, configure_fonts,
    document_entries, empty_state, import_modal, import_targets, paint_backdrop, publish_modal,
    symbol_entries, tr, tr_delivery, tr_studio, tr_tutorial, with_alpha,
};
use egui::{
    Area, Color32, Frame, Id, LayerId, Margin, Order, Panel, Popup, Pos2, Rect, Sense, Stroke, Ui,
    Vec2, ViewportCommand,
};
use std::path::PathBuf;

mod memory;
mod preferences;
mod tutorial;

use memory::Memory;

const SIDEBAR: f32 = 264.0;
const INSPECTOR: f32 = 320.0;

pub struct StudioApp {
    pub studio: Studio,
    settings: Settings,
    settings_path: Option<PathBuf>,
    theme: Theme,
    palette: PaletteState,
    keyboard: Keyboard,
    memory: Memory,
}

impl StudioApp {
    pub fn new(
        ctx: &egui::Context,
        root: PathBuf,
        settings: Settings,
        settings_path: Option<PathBuf>,
    ) -> Self {
        configure_fonts(ctx);
        let theme = apply_theme(ctx, settings.preferences.theme);
        let mut studio = Studio::default();
        studio.request_open(root, ctx);
        let app = Self {
            studio,
            settings,
            settings_path,
            theme,
            palette: PaletteState::default(),
            keyboard: Keyboard::default(),
            memory: Memory::default(),
        };
        app.use_text_size(ctx);
        app
    }

    pub fn show(&mut self, root: &mut Ui) {
        let ctx = root.ctx().clone();
        if let Some(workspace) = self.studio.poll(&ctx) {
            self.recall(&workspace);
            self.settings.workspace = Some(workspace);
            self.save_settings();
        }
        if ctx.input(|input| input.viewport().close_requested()) {
            self.remember(&ctx, true);
            if !self.studio.request_close() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
        }
        self.restore_session();
        self.studio.follow(None);
        self.show_preferences(&ctx);
        self.studio.sync_view(&ctx);
        self.studio.layout.width = ctx.content_rect().width();
        if self.studio.layout.showing(self.studio.pane) == Showing::Hidden {
            self.studio.pane = Pane::Workbench;
        }
        if self.studio.pane == Pane::Workbench {
            self.studio.layout.close_drawer();
        }
        let input = tutorial::input(&ctx);
        let mut actions = Vec::new();
        let has_form = self.studio.publish.open || self.studio.import.open;
        if !has_form {
            actions.extend(shortcuts(&ctx, &self.studio));
        }
        actions.extend(self.tutorial_key(&ctx));
        let is_ready = self.studio.session.is_some() && self.studio.opening().is_none();
        let shows_tutorial =
            self.studio.tutorial.is_open && is_ready && !has_form && !self.palette.open;
        let is_searching = self.studio.tutorial.is_open && self.studio.tutorial.lookup;
        if shows_tutorial && is_searching && !Popup::is_any_open(&ctx) {
            self.studio.tutorial.search.read(&ctx);
        }
        let is_blocked =
            has_form || self.palette.open || self.studio.session.is_none() || is_searching;
        let mut keys = self.keyboard.read(&ctx, self.studio.pane, is_blocked);
        if self.studio.peeks_uses {
            let closes = |key: &NavKey| matches!(key, NavKey::Escape | NavKey::Peek);
            self.studio.peeks_uses = !keys.iter().any(closes);
            keys.retain(|key| !closes(key));
        }
        paint_backdrop(
            &ctx.layer_painter(LayerId::background()),
            ctx.viewport_rect(),
            &self.theme,
        );
        self.panels(root, &keys, &mut actions);
        if shows_tutorial {
            let page_keys = self.tutorial_keys(&ctx);
            let action = views::tutorial(&ctx, &mut self.studio, &self.theme, page_keys);
            actions.extend(action.map(Action::Tutorial));
        }
        if self.palette.open {
            let entries = palette_entries(&self.studio);
            let chosen = command_palette_modal(&ctx, &mut self.palette, &entries, &self.theme);
            let opens_item = matches!(chosen, Some(Action::Ui(_) | Action::Section(_)));
            actions.extend(chosen);
            actions.extend(opens_item.then_some(Action::Focus(Pane::Workbench)));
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
            let here = self.studio.section;
            self.studio.tutorial.hear(&action, here);
            self.run(action, &ctx);
        }
        self.watch_tutorial(input, &ctx);
        self.studio.fetch_upstream(&ctx);
        self.remember(&ctx, false);
    }

    fn panels(&mut self, root: &mut Ui, keys: &[NavKey], actions: &mut Vec<Action>) {
        let theme = self.theme;
        let studio = &mut self.studio;
        studio.anchors = TutorialAnchors::default();
        let bar = |margin| {
            Frame::new()
                .fill(with_alpha(theme.surface, 0.78))
                .stroke(Stroke::new(1.0_f32, with_alpha(theme.stroke, 0.7)))
                .inner_margin(margin)
        };
        Panel::top("awp_title")
            .exact_size(38.0)
            .frame(bar(Margin::symmetric(8, 5)))
            .show(root, |ui| views::title_bar(ui, studio, &theme, actions));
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
        let status = Panel::bottom("awp_status")
            .exact_size(26.0)
            .frame(bar(Margin::symmetric(6, 3)))
            .show(root, |ui| views::status_bar(ui, studio, &theme, actions));
        studio.anchors.mark(Anchor::StatusBar, status.response.rect);
        let keys_for = |pane: Pane| match studio.pane == pane {
            true => keys,
            false => &[],
        };
        let [side_keys, work_keys, detail_keys] = Pane::ALL.map(keys_for);
        let mut peeked = None;
        if studio.layout.showing(Pane::Sidebar) == Showing::Docked {
            let shown = Panel::left("awp_sidebar")
                .resizable(true)
                .default_size(SIDEBAR)
                .size_range(220.0..=360.0)
                .frame(bar(Margin::same(8)))
                .show(root, |ui| {
                    views::sidebar(ui, studio, side_keys, &theme, actions)
                });
            peeked = shown.inner.or(peeked);
        }
        let has_details = studio.section.tool().is_none();
        if has_details && studio.layout.showing(Pane::Inspector) == Showing::Docked {
            let shown = Panel::right("awp_inspector")
                .resizable(true)
                .default_size(INSPECTOR)
                .size_range(280.0..=420.0)
                .frame(bar(Margin::same(10)))
                .show(root, |ui| {
                    views::inspector(ui, studio, detail_keys, &theme, actions);
                });
            let place = shown.response.rect;
            studio.anchors.mark(Anchor::InspectorPane, place);
        }
        let shown = egui::CentralPanel::default().frame(page).show(root, |ui| {
            views::workbench(ui, studio, work_keys, &theme, actions)
        });
        peeked = shown.inner.or(peeked);
        let mut room = root.ctx().content_rect();
        room.set_top(shown.response.rect.top());
        room.set_bottom(status.response.rect.top());
        let space = shown.response.rect.intersect(room);
        studio.anchors.room = room;
        let shade = match studio.tutorial.is_open {
            true => Color32::TRANSPARENT,
            false => Color32::from_black_alpha(110),
        };
        for (pane, width, keys) in [
            (Pane::Sidebar, SIDEBAR, side_keys),
            (Pane::Inspector, INSPECTOR, detail_keys),
        ] {
            if studio.layout.showing(pane) != Showing::Drawer {
                continue;
            }
            let shown = drawer(
                root,
                (pane, width),
                (space, shade),
                &theme,
                |ui| match pane {
                    Pane::Sidebar => views::sidebar(ui, studio, keys, &theme, actions),
                    _ => {
                        views::inspector(ui, studio, keys, &theme, actions);
                        None
                    }
                },
            );
            match shown {
                Some((found, drawer)) => {
                    peeked = found.or(peeked);
                    studio.anchors.drawer = Some(drawer);
                    if pane == Pane::Inspector {
                        studio.anchors.mark(Anchor::InspectorPane, drawer.1);
                    }
                }
                None => {
                    studio.layout.close_drawer();
                }
            }
        }
        let peeked = match studio.peeks_uses {
            true => Some(peek_of_uses(studio, peeked, space)),
            false => peeked.filter(|_| studio.peek),
        };
        if let Some(peeked) = peeked {
            let mut around = root.ctx().content_rect();
            around.set_top(space.top());
            around.set_bottom(space.bottom());
            let event = views::peek(root.ctx(), studio, &peeked, around, &theme);
            actions.extend(event.map(Action::Ui));
        }
    }

    pub fn run(&mut self, action: Action, ctx: &egui::Context) {
        let moves_itself = matches!(action, Action::Back | Action::Forward | Action::Tutorial(_));
        let before = self.studio.here().filter(|_| !moves_itself);
        let renames = matches!(action, Action::Ui(UiEvent::ApplyQuickFix(_)));
        let active = self.studio.tabs.active;
        let left = self.studio.copy_view();
        self.perform(action, ctx);
        let has_moved = active != self.studio.tabs.active;
        if has_moved {
            release_text_focus(ctx);
        }
        self.studio.follow(left.filter(|_| !renames && !has_moved));
        if let (Some(before), Some(after)) = (before, self.studio.here()) {
            self.studio.peeks_uses &= before == after;
            self.studio.history.left(before, &after);
        }
    }

    fn perform(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Open(path) => self.studio.request_open(path, ctx),
            Action::Save => self.studio.save_active(ctx),
            Action::SaveAll => self.studio.save_all(ctx),
            Action::Compile => self.studio.compile(),
            Action::Theme(kind) => self.change_setting(SettingsAction::Theme(kind), ctx),
            Action::Settings(change) => self.change_setting(change, ctx),
            Action::Output(id) => self.choose_output(id),
            Action::Tabs(action) => self.studio.act_on_tabs(action),
            Action::CompareHarness(harness) => self.studio.compare_harness(harness),
            Action::Keep => self.studio.keep_tab(),
            Action::Tutorial(action) => self.guide(action, ctx),
            Action::Palette => self.palette.toggle(),
            Action::Place(place) => {
                self.studio.bring_place(place);
                self.studio.open_place(place);
                self.studio.layout.show(self.studio.pane);
            }
            Action::Section(section) => {
                self.studio.bring_section(section);
                self.studio.open_section(section);
            }
            Action::Tab(tab) => {
                self.studio.tab = tab;
                self.studio.peek = false;
            }
            Action::Back => self.studio.travel(false),
            Action::Forward => self.studio.travel(true),
            Action::Jump(is_forward) => self.jump(is_forward),
            Action::Definition => self.studio.open_definition(),
            Action::Usages => self.studio.open_usages(),
            Action::PeekUsages => {
                self.studio.peeks_uses = !self.studio.peeks_uses;
                self.studio.peek = false;
            }
            Action::Cycle(is_forward) => {
                let studio = &mut self.studio;
                studio.pane = studio.layout.next(studio.pane, is_forward);
            }
            Action::Toggle(pane) => self.toggle(pane),
            Action::Focus(pane) => {
                self.studio.layout.close_drawer();
                self.studio.pane = pane;
            }
            Action::CloseDrawer => {
                self.studio.layout.close_drawer();
            }
            Action::ChooseView => {
                self.studio.picker = Default::default();
                Popup::open_id(ctx, views::view_popup());
            }
            Action::Confirm => {
                self.studio.confirm(ctx);
                if self.studio.closing {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Action::Dismiss => self.studio.notice = None,
            Action::Refresh => self.studio.refresh(ctx),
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
            Action::Ui(event) => {
                self.studio.bring_event(&event);
                self.studio.apply(event);
            }
        }
    }

    fn jump(&mut self, is_forward: bool) {
        let studio = &mut self.studio;
        if !studio.shows_delivery() {
            return;
        }
        if let Some(session) = &mut studio.session
            && session.jump_to_difference(is_forward)
        {
            studio.pane = Pane::Workbench;
        }
    }

    fn toggle(&mut self, pane: Pane) {
        let studio = &mut self.studio;
        if studio.layout.showing(pane) == Showing::Hidden {
            studio.layout.show(pane);
            studio.pane = pane;
        } else {
            studio.layout.hide(pane);
            studio.pane = Pane::Workbench;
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

    fn on_exit(&mut self) {
        self.remember(&egui::Context::default(), true);
    }
}

fn peek_of_uses(studio: &Studio, peeked: Option<views::Peeked>, space: Rect) -> views::Peeked {
    let subject = match studio.pointed().id {
        Some(id) => views::PeekSubject::Relations(id),
        None => views::PeekSubject::Note(
            tr_delivery!(select_row).to_owned(),
            vec![tr_delivery!(select_row_hint).to_owned()],
        ),
    };
    let top = Rect::from_min_size(space.min, Vec2::new(space.width(), 72.0));
    views::Peeked {
        row: peeked.as_ref().map_or(top, |peeked| peeked.row),
        is_beside: peeked.is_some_and(|peeked| peeked.is_beside),
        subject,
    }
}

fn release_text_focus(ctx: &egui::Context) {
    let is_pressed = ctx.input(|input| input.pointer.any_down());
    let focused = ctx.memory(|memory| memory.focused());
    let is_pane = |id: &Id| Pane::ALL.iter().any(|pane| pane.id() == *id);
    if let Some(id) = focused.filter(|id| !is_pressed && !is_pane(id)) {
        ctx.memory_mut(|memory| memory.surrender_focus(id));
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

fn drawer<R>(
    root: &Ui,
    (pane, width): (Pane, f32),
    (space, dim): (Rect, Color32),
    theme: &Theme,
    show: impl FnOnce(&mut Ui) -> R,
) -> Option<(R, (LayerId, Rect))> {
    let ctx = root.ctx();
    let id = Id::unique(("awp-drawer", pane as u8));
    let shade = Area::new(id.with("shade"))
        .order(Order::Middle)
        .fixed_pos(space.min)
        .show(ctx, |ui| {
            let (rect, response) = ui.allocate_exact_size(space.size(), Sense::CLICK);
            ui.painter().rect_filled(rect, 0.0, dim);
            response.clicked()
        });
    if shade.inner {
        return None;
    }
    let width = width.min(space.width() - 40.0);
    let left = match pane {
        Pane::Sidebar => space.left(),
        _ => space.right() - width,
    };
    let shown = Area::new(id)
        .order(Order::Foreground)
        .fixed_pos(Pos2::new(left, space.top()))
        .show(ctx, |ui| {
            let frame = Frame::new()
                .fill(theme.surface)
                .stroke(Stroke::new(1.0_f32, theme.stroke))
                .inner_margin(Margin::same(9));
            frame
                .show(ui, |ui| {
                    let size = Vec2::new(width, space.height()) - Vec2::splat(20.0);
                    ui.set_min_size(size);
                    ui.set_max_size(size);
                    show(ui)
                })
                .inner
        });
    let place = (shown.response.layer_id, shown.response.rect);
    Some((shown.inner, place))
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
    let commands =
        crate::commands::workspace_commands(is_remote).map(|(icon, title, value)| PaletteEntry {
            value,
            title: title.to_owned(),
            detail: String::new(),
            icon,
        });
    let places = Place::ALL.map(|place| PaletteEntry {
        value: Action::Place(place),
        title: place.title().to_owned(),
        detail: place.question().to_owned(),
        icon: place.icon(),
    });
    let sections = [
        Section::Surfaces,
        Section::SoftwarePatches,
        Section::Policies,
        Section::Search,
        Section::Sources,
        Section::Settings,
    ];
    let sections = sections.map(|section| PaletteEntry {
        value: Action::Section(section),
        title: section.title().to_owned(),
        detail: section.place().title().to_owned(),
        icon: section.icon(),
    });
    let tutorial = [
        (
            TutorialAction::Start,
            tr_tutorial!(start),
            tr_tutorial!(palette_hint),
        ),
        (
            TutorialAction::Restart,
            tr_tutorial!(restart),
            tr_tutorial!(restart_hint),
        ),
        (
            TutorialAction::Find,
            tr_tutorial!(lookup),
            tr_tutorial!(search_hint),
        ),
    ];
    let tutorial = tutorial.map(|(action, title, detail)| PaletteEntry {
        value: Action::Tutorial(action),
        title: title.to_owned(),
        detail: detail.to_owned(),
        icon: IconKind::Help,
    });
    let harnesses = session.snapshot.harnesses.iter().map(|item| PaletteEntry {
        value: Action::Ui(UiEvent::OpenHarness(item.id.clone())),
        title: item.name.clone(),
        detail: tr_delivery!(harness).to_owned(),
        icon: IconKind::Bolt,
    });
    let outputs = session.outputs().iter().map(|item| PaletteEntry {
        value: Action::Output(Some(item.id.clone())),
        title: format!(tr_studio!(compile_to_fmt), name = item.label),
        detail: item.path.display().to_string(),
        icon: IconKind::Compile,
    });
    let views = studio
        .personal
        .views
        .iter()
        .map(|(name, target)| PaletteEntry {
            value: Action::Ui(UiEvent::Open(target.clone())),
            title: name.clone(),
            detail: tr_studio!(saved_views).to_owned(),
            icon: IconKind::Pin,
        });
    symbols
        .chain(documents)
        .chain(views)
        .chain(outputs)
        .chain(harnesses)
        .chain(places)
        .chain(sections)
        .chain(commands)
        .chain(tutorial)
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
