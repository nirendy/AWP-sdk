use crate::keyboard::{VIM_KEYS, neighbours};
use crate::place::{Pane, Place, Section};
use crate::state::{Action, Studio};
use awp_ui::{IconKind, Keys, Locale, NavKey, TabAction, TutorialAction, TutorialStep, UiEvent};
use egui::{Context, Key, KeyboardShortcut, Modifiers, os::OperatingSystem};

const CMD: Modifiers = Modifiers::COMMAND;
const BOTH: Modifiers = CMD.plus(Modifiers::SHIFT);
const CTRL: Modifiers = Modifiers::CTRL;
const SHIFT: Modifiers = Modifiers::SHIFT;
const ALT: Modifiers = Modifiers::ALT;
const NONE: Modifiers = Modifiers::NONE;
const CTRL_SHIFT: Modifiers = CTRL.plus(SHIFT);

macro_rules! commands {
    ($($name:ident $coverage:ident $(($step:ident))? $label:ident [$($mods:ident $key:ident),*] => $action:expr;)+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Command { $($name),+ }

        impl Command {
            pub const ALL: &[Self] = &[$(Self::$name),+];

            pub fn lesson(self) -> Option<TutorialStep> {
                match self { $(Self::$name => commands!(@$coverage $($step)?)),+ }
            }

            pub fn label(self, locale: Locale) -> &'static str {
                match self { $(Self::$name => locale.$label()),+ }
            }

            pub fn shortcuts(self) -> &'static [KeyboardShortcut] {
                match self { $(Self::$name => const { &[$(KeyboardShortcut::new($mods, Key::$key)),*] }),+ }
            }

            fn action(self) -> Option<Action> {
                match self { $(Self::$name => $action),+ }
            }
        }
    };
    (@Essential $step:ident) => { Some(TutorialStep::$step) };
    (@Reference) => { None };
}

commands! {
    Search Essential(Search) key_search [BOTH F] => Some(Action::Section(Section::Search));
    Reopen Reference key_reopen [BOTH T] => Some(Action::Tabs(TabAction::Reopen));
    PreviousTab Reference key_previous_tab [CTRL_SHIFT Tab] => Some(Action::Tabs(TabAction::Next(false)));
    NextTab Essential(Tabs) key_next_tab [CTRL Tab] => Some(Action::Tabs(TabAction::Next(true)));
    Close Reference key_close_tab [CMD W] => Some(Action::Tabs(TabAction::CloseActive));
    Compare Essential(Tabs) key_compare [CMD Backslash] => Some(Action::Tabs(TabAction::ToggleCompare));
    Settings Reference key_settings [CMD Comma] => Some(Action::Section(Section::Settings));
    SaveAll Reference key_save_all [BOTH S] => Some(Action::SaveAll);
    ChooseView Essential(ViewAs) key_view [BOTH L] => Some(Action::ChooseView);
    Save Reference key_save [CMD S] => Some(Action::Save);
    Palette Essential(Search) key_palette [BOTH P, CMD P, CMD K] => Some(Action::Palette);
    Sidebar Reference key_sidebar [CMD B] => Some(Action::Toggle(Pane::Sidebar));
    Details Essential(Details) key_details [CMD I] => Some(Action::Toggle(Pane::Inspector));
    Back Reference key_back [CMD OpenBracket, ALT ArrowLeft] => Some(Action::Back);
    Forward Reference key_forward [CMD CloseBracket, ALT ArrowRight] => Some(Action::Forward);
    PreviousPane Reference key_previous_pane [SHIFT F6] => Some(Action::Cycle(false));
    Pane Reference key_pane [NONE F6] => Some(Action::Cycle(true));
    PreviousDifference Reference key_previous_difference [SHIFT F8] => Some(Action::Jump(false));
    Difference Reference key_difference [NONE F8] => Some(Action::Jump(true));
    Tour Reference key_tour [NONE F1] => Some(Action::Tutorial(TutorialAction::Toggle));
    Uses Reference key_uses [SHIFT F12] => Some(Action::Usages);
    PeekUses Reference key_peek_uses [ALT F12] => Some(Action::PeekUsages);
    Source Reference key_source [NONE F12] => Some(Action::Definition);
    Delivery Essential(Places) key_delivery [CMD Num1] => Some(Action::Place(Place::Delivery));
    Instructions Essential(Places) key_instructions [CMD Num2] => Some(Action::Place(Place::Instructions));
    Reasons Essential(Places) key_reasons [CMD Num3] => Some(Action::Place(Place::Reasons));
    Projects Essential(Places) key_projects [CMD Num4] => Some(Action::Place(Place::Projects));
    Findings Essential(Places) key_findings [CMD Num5] => Some(Action::Place(Place::Findings));
    Changes Essential(Places) key_changes [CMD Num6] => Some(Action::Place(Place::Changes));
    PreviousMode Reference key_previous_mode [BOTH E] => None;
    Mode Reference key_mode [CMD E] => None;
    Move Essential(Delivery) key_move [] => None;
    Peek Essential(Details) key_peek [] => None;
    Open Essential(Projects) key_open [] => None;
    Add Reference key_add [CMD Enter] => None;
    Compile Reference key_compile [] => Some(Action::Compile);
    Import Reference key_import [] => Some(Action::Ui(UiEvent::BeginImport));
    Refresh Reference key_refresh [] => Some(Action::Refresh);
}

pub fn workspace_commands(
    remote: bool,
    locale: Locale,
) -> impl Iterator<Item = (IconKind, &'static str, Action)> {
    [
        (Command::SaveAll, IconKind::Save),
        (Command::Compile, IconKind::Compile),
        (Command::Refresh, IconKind::Refresh),
        (Command::Import, IconKind::Import),
    ]
    .into_iter()
    .filter(move |(command, _)| *command != Command::Refresh || remote)
    .map(move |(command, icon)| {
        (
            icon,
            command.label(locale),
            command.action().expect("Action"),
        )
    })
}

#[derive(Default)]
pub struct Bindings {
    pub vim: bool,
    editing: bool,
    edits_words: bool,
    no_tabs: bool,
}

impl Bindings {
    pub fn reference(vim: bool) -> Self {
        Self {
            vim,
            ..Self::default()
        }
    }

    pub fn active(ctx: &Context, studio: &Studio) -> Self {
        let editing = ctx.text_edit_focused();
        Self {
            vim: studio.shown.preferences.keymap_preset == crate::keyboard::VIM,
            editing,
            edits_words: editing && ctx.os() == OperatingSystem::Mac,
            no_tabs: neighbours(studio).is_none(),
        }
    }

    fn bound(&self, command: Command) -> impl Iterator<Item = KeyboardShortcut> {
        let enabled = match command {
            Command::Mode | Command::PreviousMode => !self.no_tabs,
            Command::Tour | Command::Source | Command::Uses | Command::PeekUses => !self.editing,
            _ => true,
        };
        let words = self.edits_words && matches!(command, Command::Back | Command::Forward);
        command
            .shortcuts()
            .iter()
            .copied()
            .filter(move |key| enabled && !(words && key.modifiers.alt))
    }

    pub fn keys(&self, command: Command, locale: Locale) -> Keys {
        let nav: &[NavKey] = match command {
            Command::Move => &[NavKey::Up, NavKey::Down],
            Command::Peek => &[NavKey::Peek],
            Command::Open => &[NavKey::Open],
            _ => &[],
        };
        let mut caps: Vec<_> = self.bound(command).collect();
        if !self.editing {
            for key in nav {
                let key = key.key();
                let alias = VIM_KEYS.iter().find(|(_, arrow)| *arrow == key && self.vim);
                let key = alias.map_or(key, |(letter, _)| *letter);
                caps.push(KeyboardShortcut::new(NONE, key));
            }
        }
        Keys {
            caps,
            label: command.label(locale),
        }
    }

    pub fn pressed(&self, ctx: &Context, studio: &Studio) -> Vec<Action> {
        ctx.input_mut(|input| {
            Command::ALL
                .iter()
                .filter_map(|&command| {
                    if command == Command::Add
                        || !self.bound(command).any(|key| input.consume_shortcut(&key))
                    {
                        return None;
                    }
                    match command {
                        Command::Mode => neighbours(studio).map(|(next, _)| Action::Tab(next)),
                        Command::PreviousMode => {
                            neighbours(studio).map(|(_, prev)| Action::Tab(prev))
                        }
                        _ => command.action(),
                    }
                })
                .collect()
        })
    }
}
