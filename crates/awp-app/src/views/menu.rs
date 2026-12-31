use crate::commands::{Command, matches_key};
use awp_ui::{IconKind, Theme, TreeItem, tree_row};
use egui::{Event, Id, Key, Modifiers, RichText, Ui};

pub enum Entry<T> {
    Label(&'static str),
    Choice(IconKind, String, T),
}

pub fn arrows(ui: &Ui) -> (isize, bool, bool) {
    ui.input_mut(|input| {
        let mut step = 0;
        let mut enter = false;
        let mut adds = false;
        input.events.retain(|event| {
            let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            match (key, *modifiers) {
                (Key::ArrowDown, Modifiers::NONE) => step += 1,
                (Key::ArrowUp, Modifiers::NONE) => step -= 1,
                (Key::Enter, Modifiers::NONE) => enter = true,
                (key, held)
                    if Command::Add
                        .shortcuts()
                        .iter()
                        .any(|cap| matches_key(*cap, *key, held)) =>
                {
                    adds = true
                }
                _ => return true,
            }
            false
        });
        (step, enter, adds)
    })
}

pub fn menu<T: Clone>(ui: &mut Ui, name: &str, entries: &[Entry<T>], theme: &Theme) -> Option<T> {
    let memory = Id::unique(("awp-menu", name));
    let choices = entries.iter();
    let choices = choices.filter(|entry| matches!(entry, Entry::Choice(..)));
    let count = choices.count();
    let (step, enter, _) = arrows(ui);
    let here: usize = ui.data(|data| data.get_temp(memory)).unwrap_or_default();
    let here = (here as isize + step).rem_euclid(count.max(1) as isize) as usize;
    ui.data_mut(|data| data.insert_temp(memory, here));
    ui.spacing_mut().item_spacing.y = 1.0;
    let mut chosen = None;
    let mut place = 0;
    for entry in entries {
        match entry {
            Entry::Label(text) => {
                ui.add_space(4.0);
                ui.label(RichText::new(*text).size(11.0).color(theme.text_faint));
            }
            Entry::Choice(icon, label, value) => {
                let is_here = place == here;
                let item = TreeItem {
                    icon: *icon,
                    label,
                    trailing: None,
                    depth: 0,
                    is_open: None,
                    is_active: false,
                    is_focused: is_here,
                    is_strong: is_here,
                };
                let id = memory.with(place);
                let is_clicked = tree_row(ui, id, item, theme).response.clicked();
                if is_clicked || (is_here && enter) {
                    chosen = Some(value.clone());
                }
                place += 1;
            }
        }
    }
    if chosen.is_some() {
        ui.data_mut(|data| data.remove::<usize>(memory));
        ui.close();
    }
    chosen
}
