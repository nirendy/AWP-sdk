use crate::keyboard::{VIM_KEYS, neighbours};
use crate::place::{Pane, Place, Section};
use crate::state::{Action, Studio};
use awp_ui::{
    IconKind, Keys, NavKey, TabAction, TutorialAction, TutorialStep, UiEvent, tr, tr_delivery,
    tr_remote, tr_studio, tr_tutorial, tr_views,
};
use egui::{Context, Event, Key, KeyboardShortcut, Modifiers, os::OperatingSystem};

const CMD: Modifiers = Modifiers::COMMAND;
const BOTH: Modifiers = CMD.plus(Modifiers::SHIFT);
const CTRL: Modifiers = Modifiers::CTRL;
const SHIFT: Modifiers = Modifiers::SHIFT;
const ALT: Modifiers = Modifiers::ALT;
const NONE: Modifiers = Modifiers::NONE;
const CTRL_SHIFT: Modifiers = CTRL.plus(SHIFT);

macro_rules! commands {
    ($($name:ident $coverage:ident $(($step:ident))? $catalog:ident!($label:ident) [$($mods:ident $key:ident),*] => $action:expr;)+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Command { $($name),+ }

        impl Command {
            pub const ALL: &[Self] = &[$(Self::$name),+];

            pub fn lesson(self) -> Option<TutorialStep> {
                match self { $(Self::$name => commands!(@$coverage $($step)?)),+ }
            }

            pub fn label(self) -> &'static str {
                match self { $(Self::$name => $catalog!($label)),+ }
            }

            pub fn shortcuts(self) -> &'static [KeyboardShortcut] {
                match self { $(Self::$name => const { &[$(KeyboardShortcut::new($mods, Key::$key)),*] }),+ }
            }

            pub fn action(self) -> Option<Action> {
                match self { $(Self::$name => $action),+ }
            }
        }
    };
    (@Essential $step:ident) => { Some(TutorialStep::$step) };
    (@Reference) => { None };
}

commands! {
    Search Essential(Search) tr_studio!(search_text) [BOTH F] => Some(Action::Section(Section::Search));
    Reopen Reference tr_tutorial!(key_reopen) [BOTH T] => Some(Action::Tabs(TabAction::Reopen));
    PreviousTab Reference tr_tutorial!(key_previous_tab) [CTRL_SHIFT Tab] => Some(Action::Tabs(TabAction::Next(false)));
    NextTab Essential(Tabs) tr_tutorial!(key_next_tab) [CTRL Tab] => Some(Action::Tabs(TabAction::Next(true)));
    Close Reference tr_remote!(close) [CMD W] => Some(Action::Tabs(TabAction::CloseActive));
    Compare Essential(Tabs) tr_tutorial!(key_compare) [CMD Backslash] => Some(Action::Tabs(TabAction::ToggleCompare));
    Settings Reference tr_studio!(settings) [CMD Comma] => Some(Action::Section(Section::Settings));
    SaveAll Reference tr!(save_all) [BOTH S] => Some(Action::SaveAll);
    ChooseView Essential(ViewAs) tr_delivery!(view_as) [BOTH L] => Some(Action::ChooseView);
    Save Reference tr!(save) [CMD S] => Some(Action::Save);
    Palette Essential(Search) tr_tutorial!(key_palette) [BOTH P, CMD P, CMD K] => Some(Action::Palette);
    Sidebar Reference tr_tutorial!(key_sidebar) [CMD B] => Some(Action::Toggle(Pane::Sidebar));
    Details Essential(Details) tr_tutorial!(key_details) [CMD I] => Some(Action::Toggle(Pane::Inspector));
    Back Reference tr_tutorial!(key_back) [CMD OpenBracket, ALT ArrowLeft] => Some(Action::Back);
    Forward Reference tr_tutorial!(key_forward) [CMD CloseBracket, ALT ArrowRight] => Some(Action::Forward);
    PreviousPane Reference tr_tutorial!(key_previous_pane) [SHIFT F6] => Some(Action::Cycle(false));
    Pane Reference tr_tutorial!(key_pane) [NONE F6] => Some(Action::Cycle(true));
    PreviousDifference Reference tr_tutorial!(key_previous_difference) [SHIFT F8] => Some(Action::Jump(false));
    Difference Reference tr_tutorial!(key_difference) [NONE F8] => Some(Action::Jump(true));
    PreviousLesson Reference tr_tutorial!(key_previous_lesson) [SHIFT F7] => Some(Action::Tutorial(TutorialAction::Back));
    NextLesson Reference tr_tutorial!(key_next_lesson) [NONE F7] => Some(Action::Tutorial(TutorialAction::Next));
    Tour Reference tr_tutorial!(key_tour) [NONE F1] => Some(Action::Tutorial(TutorialAction::Toggle));
    Uses Reference tr_tutorial!(key_uses) [SHIFT F12] => Some(Action::Usages);
    PeekUses Reference tr_tutorial!(key_peek_uses) [ALT F12] => Some(Action::PeekUsages);
    Source Reference tr_delivery!(open_source) [NONE F12] => Some(Action::Definition);
    Delivery Essential(Places) tr_delivery!(place_delivery) [CMD Num1] => Some(Action::Place(Place::Delivery));
    Instructions Essential(Places) tr_delivery!(place_instructions) [CMD Num2] => Some(Action::Place(Place::Instructions));
    Reasons Essential(Places) tr_delivery!(place_reasons) [CMD Num3] => Some(Action::Place(Place::Reasons));
    Projects Essential(Places) tr_delivery!(place_projects) [CMD Num4] => Some(Action::Place(Place::Projects));
    Findings Essential(Places) tr_delivery!(place_findings) [CMD Num5] => Some(Action::Place(Place::Findings));
    Changes Essential(Places) tr_delivery!(place_changes) [CMD Num6] => Some(Action::Place(Place::Changes));
    PreviousMode Reference tr_tutorial!(key_previous_mode) [BOTH E] => None;
    Mode Reference tr_tutorial!(key_mode) [CMD E] => None;
    Move Essential(Delivery) tr_tutorial!(key_move) [] => None;
    Peek Essential(Details) tr_tutorial!(key_peek) [] => None;
    Open Essential(Projects) tr!(open) [] => None;
    Add Reference tr_tutorial!(key_add) [CMD Enter] => None;
    Compile Reference tr!(compile) [] => Some(Action::Compile);
    Import Reference tr_views!(import_skill) [] => Some(Action::Ui(UiEvent::BeginImport));
    Refresh Reference tr_delivery!(sync) [] => Some(Action::Refresh);
}

impl Command {
    pub const PAGE: [Self; 2] = [Self::PreviousLesson, Self::NextLesson];
}

pub fn workspace_commands(remote: bool) -> impl Iterator<Item = (IconKind, &'static str, Action)> {
    [
        (Command::SaveAll, IconKind::Save),
        (Command::Compile, IconKind::Compile),
        (Command::Refresh, IconKind::Refresh),
        (Command::Import, IconKind::Import),
    ]
    .into_iter()
    .filter(move |(command, _)| *command != Command::Refresh || remote)
    .map(move |(command, icon)| (icon, command.label(), command.action().expect("Action")))
}

#[derive(Default)]
pub struct Bindings {
    vim: bool,
    remote: bool,
    lookup_open: bool,
    editing: bool,
    edits_words: bool,
    no_tabs: bool,
    no_page: [bool; 2],
}

impl Bindings {
    pub fn reference(vim: bool) -> Self {
        Self {
            vim,
            remote: true,
            ..Self::default()
        }
    }

    pub fn active(ctx: &Context, studio: &Studio) -> Self {
        let editing = ctx.text_edit_focused();
        Self {
            vim: studio.shown.preferences.keymap_preset == crate::keyboard::VIM,
            remote: studio
                .session
                .as_ref()
                .is_some_and(|s| s.manifest().is_some()),
            lookup_open: studio.tutorial.is_open && studio.tutorial.lookup,
            editing,
            edits_words: editing && ctx.os() == OperatingSystem::Mac,
            no_tabs: neighbours(studio).is_none(),
            no_page: studio.tutorial.neighbours().map(|step| step.is_none()),
        }
    }

    pub fn for_lookup(ctx: &Context, studio: &Studio) -> Self {
        Self {
            editing: false,
            edits_words: false,
            lookup_open: true,
            ..Self::active(ctx, studio)
        }
    }

    pub fn available(&self, command: Command) -> bool {
        match command {
            Command::Refresh => self.remote,
            Command::Close => !self.lookup_open,
            Command::Tour => self.lookup_open || !self.editing,
            Command::Mode | Command::PreviousMode => !self.no_tabs,
            Command::PreviousLesson => !self.no_page[0],
            Command::NextLesson => !self.no_page[1],
            Command::Source | Command::Uses | Command::PeekUses => !self.editing,
            _ => true,
        }
    }

    fn bound(&self, command: Command) -> impl Iterator<Item = KeyboardShortcut> {
        let enabled = self.available(command);
        let words = self.edits_words && matches!(command, Command::Back | Command::Forward);
        command
            .shortcuts()
            .iter()
            .copied()
            .filter(move |key| enabled && !(words && key.modifiers.alt))
    }

    pub fn keys(&self, command: Command) -> Keys {
        let nav: &[NavKey] = match command {
            Command::Move => &[NavKey::Up, NavKey::Down],
            Command::Peek => &[NavKey::Peek],
            Command::Open => &[NavKey::Open],
            _ => &[],
        };
        let mut caps: Vec<_> = self.bound(command).collect();
        if !self.editing {
            for key in nav {
                caps.push(KeyboardShortcut::new(NONE, key.key()));
            }
            if self.vim {
                for key in nav {
                    if let Some((letter, _)) =
                        VIM_KEYS.iter().find(|(_, arrow)| *arrow == key.key())
                    {
                        caps.push(KeyboardShortcut::new(NONE, *letter));
                    }
                }
            }
        }
        Keys {
            caps,
            label: command.label(),
        }
    }

    pub fn hint(&self, ctx: &Context, command: Command) -> Option<String> {
        self.keys(command)
            .caps
            .first()
            .map(|cap| awp_ui::cap_text(ctx, cap))
    }

    pub fn resolve(&self, command: Command, studio: &Studio) -> Option<Action> {
        if !self.available(command) {
            return None;
        }
        match command {
            Command::Mode => neighbours(studio).map(|(next, _)| Action::Tab(next)),
            Command::PreviousMode => neighbours(studio).map(|(_, prev)| Action::Tab(prev)),
            _ => command.action(),
        }
    }

    pub fn pressed(&self, ctx: &Context, studio: &Studio) -> Vec<Action> {
        ctx.input_mut(|input| {
            Command::ALL
                .iter()
                .copied()
                .filter_map(|command| {
                    if command == Command::Add || Command::PAGE.contains(&command) {
                        return None;
                    }
                    let before = input.events.len();
                    input.events.retain(|event| {
                        let Event::Key {
                            key,
                            pressed: true,
                            modifiers,
                            ..
                        } = *event
                        else {
                            return true;
                        };
                        !self
                            .bound(command)
                            .any(|cap| matches_key(cap, key, modifiers))
                    });
                    if input.events.len() == before {
                        return None;
                    }
                    self.resolve(command, studio)
                })
                .collect()
        })
    }
}

pub fn matches_key(cap: KeyboardShortcut, key: Key, held: Modifiers) -> bool {
    cap.logical_key == key && held.matches_exact(cap.modifiers) && !(held.mac_cmd && held.ctrl)
}
