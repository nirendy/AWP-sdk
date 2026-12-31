use crate::place::{CenterTab, Pane, Place, Section};
use crate::state::{Action, Studio};
use awp_ui::{NavKey, TabAction, TutorialAction};
use egui::{Context, Event, FocusDirection, Key, Modifiers, Popup, os::OperatingSystem};

const PLACES: [Key; 6] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
];
const ARROWS: [Key; 4] = [
    Key::ArrowUp,
    Key::ArrowDown,
    Key::ArrowLeft,
    Key::ArrowRight,
];

pub const VIM: &str = "vim";

const VIM_KEYS: [(Key, Key); 4] = [
    (Key::H, Key::ArrowLeft),
    (Key::J, Key::ArrowDown),
    (Key::K, Key::ArrowUp),
    (Key::L, Key::ArrowRight),
];

#[derive(Default)]
pub struct Keyboard {
    pub is_vim: bool,
    pane: Pane,
    is_ours: bool,
    is_blocked: bool,
}

fn has_arrow(ctx: &Context) -> bool {
    ctx.input(|input| {
        input.events.iter().any(
            |event| matches!(event, Event::Key { key, pressed: true, .. } if ARROWS.contains(key)),
        )
    })
}

fn letters_to_arrows(ctx: &Context) {
    ctx.input_mut(|input| {
        for event in &mut input.events {
            let Event::Key {
                key,
                modifiers: Modifiers::NONE,
                ..
            } = event
            else {
                continue;
            };
            let bound = VIM_KEYS.iter().find(|(letter, _)| letter == key);
            *key = bound.map_or(*key, |(_, arrow)| *arrow);
        }
    });
}

impl Keyboard {
    pub fn read(&mut self, ctx: &Context, pane: Pane, is_blocked: bool) -> Vec<NavKey> {
        let was_blocked = self.is_blocked;
        self.is_blocked = is_blocked || Popup::is_any_open(ctx);
        if self.is_blocked {
            self.is_ours = false;
            return Vec::new();
        }
        let focused = ctx.memory(|memory| memory.focused());
        let was_pane = Pane::ALL.iter().any(|pane| focused == Some(pane.id()));
        let is_free = focused.is_none() || was_pane || was_blocked;
        let has_moved = std::mem::replace(&mut self.pane, pane) != pane;
        let had_keys = self.is_ours || was_pane || was_blocked;
        self.is_ours = has_moved || is_free;
        if self.is_ours && focused != Some(pane.id()) {
            ctx.memory_mut(|memory| memory.request_focus(pane.id()));
        }
        if !is_free || !had_keys {
            return Vec::new();
        }
        if self.is_vim {
            letters_to_arrows(ctx);
        }
        if has_arrow(ctx) {
            ctx.memory_mut(|memory| memory.move_focus(FocusDirection::None));
        }
        NavKey::take(ctx)
    }
}

pub fn shortcuts(ctx: &Context, studio: &Studio) -> Vec<Action> {
    let shift = Modifiers::SHIFT;
    let command = Modifiers::COMMAND;
    let edits_words = ctx.os() == OperatingSystem::Mac && ctx.text_edit_focused();
    let tabs = Modifiers::CTRL;
    let mut bound = vec![
        (command | shift, Key::F, Action::Section(Section::Search)),
        (command | shift, Key::T, Action::Tabs(TabAction::Reopen)),
        (tabs | shift, Key::Tab, Action::Tabs(TabAction::Next(false))),
        (tabs, Key::Tab, Action::Tabs(TabAction::Next(true))),
        (command, Key::W, Action::Tabs(TabAction::CloseActive)),
        (
            command,
            Key::Backslash,
            Action::Tabs(TabAction::ToggleCompare),
        ),
        (command, Key::Comma, Action::Section(Section::Settings)),
        (command | shift, Key::S, Action::SaveAll),
        (command | shift, Key::L, Action::ChooseView),
        (command | shift, Key::P, Action::Palette),
        (command, Key::S, Action::Save),
        (command, Key::P, Action::Palette),
        (command, Key::K, Action::Palette),
        (command, Key::B, Action::Toggle(Pane::Sidebar)),
        (command, Key::I, Action::Toggle(Pane::Inspector)),
        (command, Key::OpenBracket, Action::Back),
        (command, Key::CloseBracket, Action::Forward),
        (shift, Key::F6, Action::Cycle(false)),
        (Modifiers::NONE, Key::F6, Action::Cycle(true)),
        (shift, Key::F8, Action::Jump(false)),
        (Modifiers::NONE, Key::F8, Action::Jump(true)),
    ];
    if !ctx.text_edit_focused() {
        let tutorial = Action::Tutorial(TutorialAction::Toggle);
        bound.push((Modifiers::NONE, Key::F1, tutorial));
        bound.push((shift, Key::F12, Action::Usages));
        bound.push((Modifiers::ALT, Key::F12, Action::PeekUsages));
        bound.push((Modifiers::NONE, Key::F12, Action::Definition));
    }
    if !edits_words {
        bound.push((Modifiers::ALT, Key::ArrowLeft, Action::Back));
        bound.push((Modifiers::ALT, Key::ArrowRight, Action::Forward));
    }
    for (key, place) in PLACES.into_iter().zip(Place::ALL) {
        bound.push((command, key, Action::Place(place)));
    }
    if let Some((next, previous)) = neighbours(studio) {
        bound.push((command | shift, Key::E, Action::Tab(previous)));
        bound.push((command, Key::E, Action::Tab(next)));
    }
    let pressed: Vec<_> = ctx.input_mut(|input| {
        let pressed = bound.into_iter();
        let pressed = pressed.filter(|(modifiers, key, _)| input.consume_key(*modifiers, *key));
        pressed.map(|(_, _, action)| action).collect()
    });
    let switches = |action: &Action| matches!(action, Action::Tabs(TabAction::Next(_)));
    if pressed.iter().any(switches) {
        ctx.memory_mut(|memory| memory.move_focus(FocusDirection::None));
    }
    pressed
}

fn neighbours(studio: &Studio) -> Option<(CenterTab, CenterTab)> {
    let tabs = studio.tabs();
    let place = tabs.iter().position(|tab| *tab == studio.shown_tab())?;
    let count = tabs.len();
    Some((tabs[(place + 1) % count], tabs[(place + count - 1) % count]))
}
