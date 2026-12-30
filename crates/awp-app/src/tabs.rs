use crate::place::{CenterTab, Section};
use crate::session::Held;
use awp_core::{GroupTarget, NavigationTarget, Scope};
use awp_ui::Cursor;

const REMEMBERED: usize = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    Target(NavigationTarget),
    Section(Section),
}

impl Page {
    pub fn target(&self) -> Option<&NavigationTarget> {
        match self {
            Self::Target(target) => Some(target),
            Self::Section(_) => None,
        }
    }

    pub fn is_tool(&self) -> bool {
        matches!(
            self,
            Self::Target(
                NavigationTarget::WorkspaceSources
                    | NavigationTarget::Search
                    | NavigationTarget::Settings
            )
        )
    }

    fn subject(&self) -> Self {
        let named = |id: &str| {
            Self::Target(NavigationTarget::DeliveryReceiver {
                receiver: id.to_owned(),
                harness: None,
            })
        };
        let Self::Target(target) = self else {
            return self.clone();
        };
        match target {
            NavigationTarget::Entity(id) => named(id.as_str()),
            NavigationTarget::DeliveryReceiver { receiver, .. } => named(receiver),
            NavigationTarget::Group(
                GroupTarget::Project(id) | GroupTarget::Scope(Scope::Project(id)),
            ) => named(id.as_str()),
            NavigationTarget::Group(
                GroupTarget::Loadout(id) | GroupTarget::Scope(Scope::Loadout(id)),
            ) => named(id.as_str()),
            NavigationTarget::Group(GroupTarget::Scope(Scope::Adviser(id))) => named(id.as_str()),
            NavigationTarget::Group(group) => {
                Section::of_group(group).map_or_else(|| self.clone(), Self::Section)
            }
            _ => self.clone(),
        }
    }

    pub fn is_about(&self, other: &Self) -> bool {
        self.subject() == other.subject()
    }
}

#[derive(Clone)]
pub struct TabView {
    pub section: Section,
    pub tab: CenterTab,
    pub split_compiled: bool,
    pub list: Cursor,
    pub uses: Cursor,
    pub held: Held,
}

pub struct Tab {
    pub id: u64,
    pub page: Page,
    pub is_kept: bool,
    pub view: Option<TabView>,
}

pub struct Tabs {
    pub all: Vec<Tab>,
    pub active: u64,
    pub beside: Option<u64>,
    pub is_right: bool,
    pub ratio: f32,
    closed: Vec<Tab>,
    next: u64,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            all: Vec::new(),
            active: 0,
            beside: None,
            is_right: false,
            ratio: 0.5,
            closed: Vec::new(),
            next: 1,
        }
    }
}

impl Tabs {
    pub fn place(&self, id: u64) -> Option<usize> {
        self.all.iter().position(|tab| tab.id == id)
    }

    pub fn get(&mut self, id: u64) -> Option<&mut Tab> {
        self.all.iter_mut().find(|tab| tab.id == id)
    }

    pub fn current(&self) -> Option<&Tab> {
        self.all.iter().find(|tab| tab.id == self.active)
    }

    pub fn showing(&self, page: &Page) -> Option<u64> {
        let is_current = |tab: &&Tab| tab.id == self.active;
        let mut same = self.all.iter().filter(|tab| tab.page == *page);
        let current = same.clone().find(is_current);
        current.or_else(|| same.next()).map(|tab| tab.id)
    }

    pub fn about(&self, page: &Page) -> Option<u64> {
        self.showing(page).or_else(|| {
            let mut same = self.all.iter().filter(|tab| tab.page.is_about(page));
            same.next().map(|tab| tab.id)
        })
    }

    pub fn preview(&self) -> Option<u64> {
        let is_free = |tab: &&Tab| !tab.is_kept && Some(tab.id) != self.beside;
        self.all.iter().find(is_free).map(|tab| tab.id)
    }

    pub fn add(&mut self, page: Page, is_kept: bool, view: Option<TabView>) -> u64 {
        let id = self.next;
        self.next += 1;
        let place = self
            .place(self.active)
            .map_or(self.all.len(), |place| place + 1);
        let tab = Tab {
            id,
            page,
            is_kept,
            view,
        };
        self.all.insert(place, tab);
        id
    }

    pub fn beside_of(&self, id: u64) -> Option<u64> {
        let place = self.place(id)?;
        let next = self.all.get(place + 1);
        let next = next.or_else(|| self.all.get(place.checked_sub(1)?));
        next.map(|tab| tab.id)
    }

    pub fn step(&self, is_forward: bool) -> Option<u64> {
        let place = self.place(self.active)?;
        let count = self.all.len();
        let step = if is_forward { 1 } else { count - 1 };
        Some(self.all[(place + step) % count].id)
    }

    pub fn remove(&mut self, id: u64) {
        if let Some(place) = self.place(id) {
            let tab = self.all.remove(place);
            self.closed.push(tab);
            if self.closed.len() > REMEMBERED {
                self.closed.remove(0);
            }
        }
        if self.beside == Some(id) {
            self.beside = None;
        }
    }

    pub fn last_closed(&mut self) -> Option<Tab> {
        self.closed.pop()
    }
}
