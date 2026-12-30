use crate::place::{CenterTab, Pane, Place};
use crate::state::{Action, Studio};
use awp_ui::NavKey;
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

#[derive(Default)]
pub struct Keyboard {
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
    let mut bound = vec![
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
    ctx.input_mut(|input| {
        let pressed = bound.into_iter();
        let pressed = pressed.filter(|(modifiers, key, _)| input.consume_key(*modifiers, *key));
        pressed.map(|(_, _, action)| action).collect()
    })
}

fn neighbours(studio: &Studio) -> Option<(CenterTab, CenterTab)> {
    let tabs = studio.tabs();
    let place = tabs.iter().position(|tab| *tab == studio.shown_tab())?;
    let count = tabs.len();
    Some((tabs[(place + 1) % count], tabs[(place + count - 1) % count]))
}
