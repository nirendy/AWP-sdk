use crate::commands::Bindings;
use crate::place::{CenterTab, Pane};
use crate::state::{Action, Studio};
use awp_ui::{NavKey, TabAction, tutorial_card_id};
use egui::{Context, Event, FocusDirection, Key, Modifiers, Popup};

const ARROWS: [Key; 4] = [
    Key::ArrowUp,
    Key::ArrowDown,
    Key::ArrowLeft,
    Key::ArrowRight,
];

pub const VIM: &str = "vim";

pub const VIM_KEYS: [(Key, Key); 4] = [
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
        let (focused, via) = ctx.memory(|memory| (memory.focused(), memory.focused_via()));
        let tabbed = matches!(via, Some(FocusDirection::Next | FocusDirection::Previous));
        let in_guide = was_blocked
            && focused
                .and_then(|id| ctx.read_response(id))
                .is_some_and(|widget| widget.layer_id.id == tutorial_card_id());
        let was_pane = Pane::ALL.iter().any(|pane| focused == Some(pane.id()));
        let is_free = focused.is_none() || (was_pane && !tabbed) || (was_blocked && !in_guide);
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
    let pressed = Bindings::active(ctx, studio).pressed(ctx, studio);
    let switches = |action: &Action| matches!(action, Action::Tabs(TabAction::Next(_)));
    if pressed.iter().any(switches) {
        ctx.memory_mut(|memory| memory.move_focus(FocusDirection::None));
    }
    pressed
}

pub fn neighbours(studio: &Studio) -> Option<(CenterTab, CenterTab)> {
    let tabs = studio.tabs();
    if studio.is_page() || tabs.len() < 2 {
        return None;
    }
    let place = tabs.iter().position(|tab| *tab == studio.shown_tab())?;
    let count = tabs.len();
    Some((tabs[(place + 1) % count], tabs[(place + count - 1) % count]))
}
