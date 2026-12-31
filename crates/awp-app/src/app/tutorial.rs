use super::StudioApp;
use crate::commands::{Bindings, Command, matches_key};
use crate::guidance::{self, HelpAction};
use crate::layout::Showing;
use crate::scope::Filter;
use crate::state::{Action, CenterTab, Pane, Place, Section, Studio};
use crate::tutorial::Seen;
use crate::views;
use awp_core::{Scope, SymbolKind};
use awp_ui::{TabAction, TutorialAction, TutorialStep, UiEvent};
use egui::{Context, Event, Key, Modifiers, Popup};

#[derive(Clone, Copy)]
pub(super) struct Input {
    is_user: bool,
    has_enter: bool,
}

pub(super) fn input(ctx: &Context) -> Input {
    ctx.input(|input| Input {
        is_user: input.events.iter().any(|event| {
            matches!(
                event,
                Event::Key { pressed: true, .. } | Event::PointerButton { .. } | Event::Text(_)
            )
        }),
        has_enter: input.key_pressed(Key::Enter),
    })
}

const RECEIVERS: [SymbolKind; 3] = [
    SymbolKind::Profile,
    SymbolKind::Loadout,
    SymbolKind::Adviser,
];

fn is_kept(studio: &Studio, event: &UiEvent) -> bool {
    let snapshot = studio.session.as_ref().map(|session| &session.snapshot);
    match event {
        UiEvent::Select(id) => {
            let symbol = snapshot.and_then(|all| all.symbol(id));
            symbol.is_some_and(|symbol| studio.filter.holds_symbol(symbol))
        }
        UiEvent::OpenHarness(id) => studio.filter.holds(id, &Scope::Workspace),
        _ => true,
    }
}

fn delivery_to_show(studio: &Studio) -> Option<UiEvent> {
    let snapshot = studio.session.as_ref().map(|session| &session.snapshot)?;
    let named = RECEIVERS.iter().flat_map(|kind| {
        let symbols = snapshot.symbols.iter();
        let symbols = symbols.filter(move |symbol| symbol.kind == *kind);
        symbols.map(|symbol| UiEvent::Select(symbol.id.clone()))
    });
    let harnesses = snapshot.harnesses.iter();
    let harnesses = harnesses.map(|item| UiEvent::OpenHarness(item.id.clone()));
    let events: Vec<_> = named.chain(harnesses).collect();
    let kept = events.iter().find(|event| is_kept(studio, event));
    kept.or(events.first()).cloned()
}

fn open_delivery(studio: &Studio) -> Vec<Action> {
    let focus = Action::Focus(Pane::Workbench);
    if studio.shows_delivery() {
        return vec![focus];
    }
    match delivery_to_show(studio) {
        Some(event) => vec![Action::Ui(event), Action::Tab(CenterTab::Effective), focus],
        None => vec![Action::Section(Section::Profiles), focus],
    }
}

fn is_hidden(step: TutorialStep, studio: &Studio) -> bool {
    let section = match step {
        TutorialStep::Delivery | TutorialStep::Details => {
            let shown = delivery_to_show(studio).filter(|_| !studio.shows_delivery());
            return shown.is_some_and(|event| !is_kept(studio, &event));
        }
        TutorialStep::Surfaces => Section::Surfaces,
        TutorialStep::Patches => Section::SoftwarePatches,
        TutorialStep::Policies => Section::Policies,
        TutorialStep::Reasons => Section::Tenets,
        TutorialStep::Projects => Section::Projects,
        _ => return false,
    };
    let session = studio.session.as_ref();
    let counts = session.map(|session| views::listed_count(session, section, &studio.filter));
    matches!(counts, Some((0, 1..)))
}

fn is_scarce(step: TutorialStep, studio: &Studio) -> bool {
    let Some(session) = &studio.session else {
        return false;
    };
    let shown = |section| views::listed_count(session, section, &studio.filter).0;
    match step {
        TutorialStep::Delivery if studio.shows_delivery() => {
            session.delivered().is_some_and(|report| {
                let rows = report.as_ref().map_or(0, |report| {
                    let omitted = report.left_out_not_approved.len();
                    report.items.len() + omitted + omitted.min(1)
                });
                rows < 2
            })
        }
        TutorialStep::Delivery => delivery_to_show(studio).is_none(),
        TutorialStep::Surfaces => shown(Section::Surfaces) < 2,
        TutorialStep::Policies => shown(Section::Policies) == 0,
        TutorialStep::Projects => shown(Section::Projects) == 0,
        _ => false,
    }
}

fn open_page(section: Section, tab: CenterTab) -> Vec<Action> {
    vec![
        Action::Section(section),
        Action::Tab(tab),
        Action::Focus(Pane::Workbench),
    ]
}

fn open_split(studio: &Studio) -> Vec<Action> {
    let mut actions = vec![Action::Keep];
    if studio.tabs.all.len() < 2 {
        actions.push(Action::Section(match studio.section {
            Section::Skills => Section::Glossary,
            _ => Section::Skills,
        }));
    }
    let is_split = studio.tabs.beside.is_some();
    actions.extend((!is_split).then_some(Action::Tabs(TabAction::ToggleCompare)));
    actions
}

fn demonstration(step: TutorialStep, studio: &Studio) -> Vec<Action> {
    let mut actions = Vec::new();
    if !studio.filter.is_open() && is_hidden(step, studio) {
        actions.push(Action::Filter(Filter::default()));
    }
    actions.extend(match step {
        TutorialStep::Places => {
            let place = studio.browsed().place();
            let here = Place::ALL.iter().position(|item| *item == place);
            let next = here.map_or(0, |here| (here + 1) % Place::ALL.len());
            vec![Action::Place(Place::ALL[next])]
        }
        TutorialStep::Delivery => {
            let mut actions = open_delivery(studio);
            actions.push(Action::Jump(true));
            actions
        }
        TutorialStep::Details => open_delivery(studio),
        TutorialStep::ViewAs => vec![Action::ChooseView],
        TutorialStep::Surfaces => open_page(Section::Surfaces, CenterTab::Visual),
        TutorialStep::Patches => open_page(Section::SoftwarePatches, CenterTab::Visual),
        TutorialStep::Policies => open_page(Section::Policies, CenterTab::Visual),
        TutorialStep::Reasons => open_page(Section::Tenets, CenterTab::Visual),
        TutorialStep::Projects => open_page(Section::Projects, CenterTab::Group),
        TutorialStep::Tabs => open_split(studio),
        TutorialStep::Search => vec![Action::Section(Section::Search)],
        TutorialStep::Workspace => vec![Action::Section(Section::Sources)],
    });
    actions
}

fn reveal(studio: &mut Studio, is_shown: bool) {
    let pane = match studio.tutorial.step {
        TutorialStep::Places => Pane::Sidebar,
        TutorialStep::Patches | TutorialStep::Policies if is_shown => {
            studio.pane = Pane::Sidebar;
            Pane::Sidebar
        }
        TutorialStep::Details => {
            let is_drawer = studio.layout.showing(Pane::Inspector) == Showing::Drawer;
            if studio.shows_delivery() && !is_drawer {
                studio.pane = Pane::Workbench;
            }
            if !studio.layout.can_dock(Pane::Inspector) {
                return;
            }
            Pane::Inspector
        }
        _ => return,
    };
    if studio.layout.showing(pane) != Showing::Hidden {
        return;
    }
    studio.layout.show(pane);
    let showing = studio.layout.showing(pane);
    if showing == Showing::Drawer {
        studio.pane = pane;
    }
    studio.tutorial.opened = Some((pane, showing));
}

fn put_back(studio: &mut Studio) {
    let Some((pane, showing)) = studio.tutorial.opened.take() else {
        return;
    };
    if studio.layout.showing(pane) != showing {
        return;
    }
    studio.layout.hide(pane);
    if studio.pane == pane {
        studio.pane = Pane::Workbench;
    }
}

impl StudioApp {
    pub(super) fn guide(&mut self, action: TutorialAction, ctx: &Context) {
        if self.studio.session.is_none() {
            return;
        }
        let tutorial = &mut self.studio.tutorial;
        match action {
            TutorialAction::Toggle if tutorial.is_open => self.leave_tutorial(),
            TutorialAction::Toggle | TutorialAction::Start => {
                let step = tutorial.step;
                self.go(step);
            }
            TutorialAction::Restart => {
                put_back(&mut self.studio);
                self.studio.tutorial.reset();
                self.go(TutorialStep::default());
            }
            TutorialAction::Lookup if tutorial.is_open && tutorial.lookup => {
                tutorial.lookup = false;
                tutorial.forget();
            }
            TutorialAction::Lookup | TutorialAction::Find => tutorial.find(),
            TutorialAction::ChooseHelp(key) => self.choose_help(&key, ctx),
            TutorialAction::OpenPalette => self.leave_lookup([Action::Palette], ctx),
            TutorialAction::Go(step) => self.jump_to(step),
            TutorialAction::Back | TutorialAction::Next => {
                let step = match action {
                    TutorialAction::Back => tutorial.back(),
                    _ => tutorial.next(),
                };
                if let Some(step) = step {
                    self.go(step);
                }
            }
            TutorialAction::Show => {
                tutorial.lookup = false;
                self.demonstrate(ctx);
            }
            TutorialAction::Finish => {
                self.leave_tutorial();
                self.studio.tutorial.reset();
                self.settings.preferences.tutorial_completed = true;
                self.save_settings();
            }
            TutorialAction::Close => self.leave_tutorial(),
        }
        ctx.request_repaint();
    }

    fn go(&mut self, step: TutorialStep) {
        put_back(&mut self.studio);
        self.studio.tutorial.go(step);
        reveal(&mut self.studio, false);
    }

    fn jump_to(&mut self, step: TutorialStep) {
        self.studio.tutorial.jump(step);
        self.go(step);
    }

    fn leave_lookup(&mut self, actions: impl IntoIterator<Item = Action>, ctx: &Context) {
        self.studio.tutorial.lookup = false;
        for action in actions {
            self.run(action, ctx);
        }
        self.studio.tutorial.forget();
    }

    fn choose_help(&mut self, key: &str, ctx: &Context) {
        let bindings = Bindings::for_lookup(ctx, &self.studio);
        match guidance::target(&bindings, key) {
            Some(HelpAction::Section(section)) => {
                let focus = Action::Focus(Pane::Workbench);
                self.leave_lookup([Action::Section(section), focus], ctx);
            }
            Some(HelpAction::Command(command)) => {
                if let Some(action) = bindings.resolve(command, &self.studio) {
                    self.leave_lookup([action], ctx);
                } else if let Some(step) = guidance::command_guide(command) {
                    self.jump_to(step);
                }
            }
            None => {}
        }
    }

    fn leave_tutorial(&mut self) {
        put_back(&mut self.studio);
        self.studio.tutorial.is_open = false;
        self.studio.tutorial.forget();
    }

    fn demonstrate(&mut self, ctx: &Context) {
        let step = self.studio.tutorial.step;
        for action in demonstration(step, &self.studio) {
            self.run(action, ctx);
        }
        if step == TutorialStep::Reasons
            && let Some(session) = &mut self.studio.session
        {
            session.panes.reasons.shows_map = false;
        }
        reveal(&mut self.studio, true);
        self.studio.tutorial.forget();
    }

    pub(super) fn tutorial_keys(&self, ctx: &Context) -> [Option<egui::KeyboardShortcut>; 2] {
        let tutorial = &self.studio.tutorial;
        if tutorial.lookup
            || self.tutorial_busy(ctx)
            || self.studio.opening().is_some()
            || self.studio.session.is_none()
        {
            return [None; 2];
        }
        let [back, next] = tutorial.neighbours();
        let [prev_key, next_key] = Command::PAGE.map(|cmd| cmd.shortcuts().first().copied());
        [back.and(prev_key), next.and(next_key)]
    }

    fn tutorial_busy(&self, ctx: &Context) -> bool {
        let studio = &self.studio;
        self.palette.open
            || studio.publish.open
            || studio.import.open
            || studio.tutorial.was_typing
            || (!studio.tutorial.lookup && (studio.peek || studio.peeks_uses))
            || ctx.text_edit_focused()
            || Popup::is_any_open(ctx)
    }

    pub(super) fn tutorial_key(&self, ctx: &Context) -> Option<Action> {
        let studio = &self.studio;
        if !studio.tutorial.is_open || self.tutorial_busy(ctx) {
            return None;
        }
        let has_drawer = [Pane::Sidebar, Pane::Inspector]
            .into_iter()
            .any(|pane| studio.layout.showing(pane) == Showing::Drawer);
        let leaves = studio.tutorial.lookup || !has_drawer;
        if leaves && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
            return Some(Action::Tutorial(if studio.tutorial.lookup {
                TutorialAction::Lookup
            } else {
                TutorialAction::Close
            }));
        }
        let shortcuts = self.tutorial_keys(ctx);
        ctx.input_mut(|input| {
            for (cmd, shortcut) in Command::PAGE.into_iter().zip(shortcuts) {
                let Some(shortcut) = shortcut else { continue };
                let pressed = input.events.iter().position(|event| {
                    matches!(event, Event::Key { key, modifiers, pressed: true, repeat: false, .. }
                        if matches_key(shortcut, *key, *modifiers))
                });
                if let Some(index) = pressed {
                    input.events.remove(index);
                    return cmd.action();
                }
            }
            None
        })
    }

    pub(super) fn watch_tutorial(&mut self, input: Input, ctx: &Context) {
        if !self.studio.tutorial.is_open {
            return;
        }
        self.studio.tutorial.was_typing = ctx.text_edit_focused();
        if self.studio.tutorial.lookup {
            return;
        }
        let is_scarce = is_scarce(self.studio.tutorial.step, &self.studio);
        let now = Seen::of(
            &self.studio,
            (self.palette.open, input.has_enter, is_scarce),
        );
        let tutorial = &mut self.studio.tutorial;
        let was_scarce = std::mem::replace(&mut tutorial.is_scarce, is_scarce);
        if tutorial.watch(now, input.is_user) || was_scarce != is_scarce {
            ctx.request_repaint();
        }
    }
}
