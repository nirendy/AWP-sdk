use crate::UiEvent;
use egui::{Context, EventFilter, Id, Key, Modifiers, Rect, Role, Sense, Ui, WidgetInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavKey {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Peek,
    Open,
    Escape,
}

impl NavKey {
    const BOUND: [(Key, Self); 9] = [
        (Key::ArrowUp, Self::Up),
        (Key::ArrowDown, Self::Down),
        (Key::ArrowLeft, Self::Left),
        (Key::ArrowRight, Self::Right),
        (Key::Home, Self::Home),
        (Key::End, Self::End),
        (Key::Space, Self::Peek),
        (Key::Enter, Self::Open),
        (Key::Escape, Self::Escape),
    ];

    pub fn key(self) -> Key {
        Self::BOUND
            .iter()
            .find(|(_, nav)| *nav == self)
            .expect("NavKey")
            .0
    }

    pub fn take(ctx: &Context) -> Vec<Self> {
        let mut taken = Vec::new();
        ctx.input_mut(|input| {
            input.events.retain(|event| {
                let egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                    ..
                } = event
                else {
                    return true;
                };
                let bound = Self::BOUND.iter().find(|(bound, _)| bound == key);
                taken.extend(bound.map(|(_, action)| *action));
                bound.is_none()
            });
        });
        taken
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop {
    pub key: String,
    pub depth: u8,
    pub is_open: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Fold(String, bool),
    Open(String),
    Peek,
    Above,
    Into(String),
    Out,
    Escape,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cursor {
    key: Option<String>,
    index: usize,
    follow: bool,
}

impl Cursor {
    pub fn key(&self) -> Option<&str> {
        self.key.as_deref()
    }

    pub fn is_at(&self, key: &str) -> bool {
        self.key() == Some(key)
    }

    pub fn put(&mut self, key: impl Into<String>) {
        self.key = Some(key.into());
        self.follow = true;
    }

    pub fn take_follow(&mut self) -> bool {
        std::mem::take(&mut self.follow)
    }

    fn put_at(&mut self, index: usize, stops: &[Stop]) {
        if let Some(stop) = stops.get(index) {
            self.index = index;
            self.put(stop.key.clone());
        }
    }

    pub fn settle(&mut self, stops: &[Stop]) {
        let place = stops.iter().position(|stop| self.is_at(&stop.key));
        if let Some(index) = place {
            self.index = index;
        } else if let Some(last) = stops.len().checked_sub(1) {
            self.index = self.index.min(last);
            self.key = Some(stops[self.index].key.clone());
        }
    }

    pub fn step(&mut self, key: NavKey, stops: &[Stop]) -> Option<Step> {
        self.settle(stops);
        let Some(here) = stops.get(self.index) else {
            return (key == NavKey::Escape).then_some(Step::Escape);
        };
        let below = stops.get(self.index + 1);
        match key {
            NavKey::Up if self.index == 0 => return Some(Step::Above),
            NavKey::Up => self.put_at(self.index - 1, stops),
            NavKey::Down => self.put_at(self.index + 1, stops),
            NavKey::Home => self.put_at(0, stops),
            NavKey::End => self.put_at(stops.len() - 1, stops),
            NavKey::Left if here.is_open == Some(true) => {
                return Some(Step::Fold(here.key.clone(), false));
            }
            NavKey::Left => {
                let mut above = stops[..self.index].iter();
                match above.rposition(|stop| stop.depth < here.depth) {
                    Some(parent) => self.put_at(parent, stops),
                    None => return Some(Step::Out),
                }
            }
            NavKey::Right if here.is_open == Some(false) => {
                return Some(Step::Fold(here.key.clone(), true));
            }
            NavKey::Right if below.is_some_and(|stop| stop.depth > here.depth) => {
                self.put_at(self.index + 1, stops);
            }
            NavKey::Right => return Some(Step::Into(here.key.clone())),
            NavKey::Peek => return Some(Step::Peek),
            NavKey::Open => return Some(Step::Open(here.key.clone())),
            NavKey::Escape => return Some(Step::Escape),
        }
        None
    }
}

#[derive(Debug, Default)]
pub struct PageOutput {
    pub event: Option<UiEvent>,
    pub keeps: bool,
    pub peek: bool,
    pub explain: bool,
    pub escape: bool,
    pub focused: Option<(Rect, String)>,
}

impl PageOutput {
    pub(crate) fn walk(
        &mut self,
        cursor: &mut Cursor,
        keys: &[NavKey],
        stops: &[Stop],
    ) -> Option<String> {
        let mut opened = None;
        for key in keys {
            match cursor.step(*key, stops) {
                Some(Step::Open(key)) => opened = Some(key),
                Some(Step::Peek) => self.peek = true,
                Some(Step::Escape) => self.escape = true,
                _ => {}
            }
        }
        cursor.settle(stops);
        opened
    }
}

pub(crate) fn flat(key: impl Into<String>) -> Stop {
    Stop {
        key: key.into(),
        depth: 0,
        is_open: None,
    }
}

pub fn claim_pane(ui: &mut Ui, id: Id, rect: Rect, name: &str) {
    let response = ui.interact(rect, id, Sense::focusable_noninteractive());
    response.widget_info(|| WidgetInfo::labeled(Role::Group, true, name));
    let filter = EventFilter {
        tab: false,
        horizontal_arrows: true,
        vertical_arrows: true,
        escape: true,
    };
    ui.memory_mut(|memory| memory.set_focus_lock_filter(id, filter));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stop(key: &str, depth: u8, is_open: Option<bool>) -> Stop {
        Stop {
            key: key.into(),
            depth,
            is_open,
        }
    }

    #[test]
    fn arrows_walk_a_tree_without_opening_anything() {
        let stops = [
            stop("hosts", 0, Some(true)),
            stop("laptop", 1, None),
            stop("server", 1, None),
            stop("advisers", 0, Some(false)),
        ];
        let mut cursor = Cursor::default();
        assert_eq!(cursor.step(NavKey::Up, &stops), Some(Step::Above));
        for expected in ["laptop", "server", "advisers", "advisers"] {
            assert_eq!(cursor.step(NavKey::Down, &stops), None);
            assert_eq!(cursor.key(), Some(expected));
        }
        let unfold = Step::Fold("advisers".into(), true);
        assert_eq!(cursor.step(NavKey::Right, &stops), Some(unfold));
        cursor.put("server");
        assert_eq!(cursor.step(NavKey::Left, &stops), None);
        assert!(cursor.is_at("hosts"));
        assert_eq!(cursor.step(NavKey::Right, &stops), None);
        assert!(cursor.is_at("laptop"));
        cursor.put("hosts");
        let fold = Step::Fold("hosts".into(), false);
        assert_eq!(cursor.step(NavKey::Left, &stops), Some(fold));
    }

    #[test]
    fn a_vanished_row_leaves_the_cursor_beside_its_old_place() {
        let stops = ["a", "b", "c"].map(|key| stop(key, 0, None));
        let mut cursor = Cursor::default();
        cursor.put("b");
        cursor.settle(&stops);
        cursor.settle(&[stops[0].clone(), stops[2].clone()]);
        assert!(cursor.is_at("c"));
        cursor.settle(&stops[..1]);
        assert!(cursor.is_at("a"));
    }
}
