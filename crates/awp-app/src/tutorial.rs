use crate::guidance::TOUR;
use crate::layout::Showing;
use crate::place::{CenterTab, Pane, Place, Section};
use crate::scope::Filter;
use crate::state::{Action, Studio};
use crate::tabs::Page;
use awp_core::{GroupTarget, NavigationTarget};
use awp_ui::{LookupState, ReasonSort, TutorialStep, UiEvent};

#[derive(Debug, Clone, PartialEq, Eq)]
struct Spot {
    section: Section,
    tab: CenterTab,
    page: Option<Page>,
}

impl Spot {
    fn shows_a_project(&self) -> bool {
        let list = NavigationTarget::Group(GroupTarget::AllProjects);
        self.section == Section::Projects && self.page != Some(Page::Target(list))
    }

    fn shows_a_group(&self) -> bool {
        matches!(self.page, Some(Page::Target(NavigationTarget::Group(_))))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    spot: Spot,
    filter: Filter,
    row: Option<String>,
    surface: Option<String>,
    sort: ReasonSort,
    is_peeking: bool,
    details: Showing,
    active: u64,
    beside: Option<u64>,
    count: usize,
    has_palette: bool,
    has_asked: bool,
    is_scarce: bool,
}

impl Seen {
    pub fn of(
        studio: &Studio,
        (has_palette, has_enter, is_scarce): (bool, bool, bool),
    ) -> Option<Self> {
        let session = studio.session.as_ref()?;
        let has_query = !session.panes.search.query.trim().is_empty();
        let tabs = &studio.tabs;
        Some(Self {
            spot: Spot {
                section: studio.section,
                tab: studio.shown_tab(),
                page: studio.page(),
            },
            filter: studio.filter.clone(),
            row: session.delivery.cursor.key().map(str::to_owned),
            surface: session.panes.surfaces.cursor.key().map(str::to_owned),
            sort: session.panes.reasons.sort,
            is_peeking: studio.peek || studio.peeks_uses,
            details: studio.layout.showing(Pane::Inspector),
            active: tabs.active,
            beside: tabs.beside,
            count: tabs.all.len(),
            has_palette,
            has_asked: has_enter && has_query && studio.section == Section::Search,
            is_scarce,
        })
    }

    fn completes(&self, step: TutorialStep, before: &Self) -> bool {
        let (now, then) = (&self.spot, &before.spot);
        let has_moved = now != then;
        let differs = |old: &Option<String>, new: &Option<String>| {
            !has_moved && old.is_some() && new.is_some() && old != new
        };
        match step {
            TutorialStep::Places => {
                let place = now.section.place();
                place != then.section.place() && place != Place::Tools
            }
            TutorialStep::Delivery => {
                let is_there = [now, then].map(|spot| spot.tab == CenterTab::Effective);
                let has_changed = has_moved || differs(&before.row, &self.row);
                let is_near = now.section.place() == Place::Delivery;
                (is_there == [true; 2] && has_changed) || (self.is_scarce && has_moved && is_near)
            }
            TutorialStep::Details => {
                let peeks = self.is_peeking && !before.is_peeking;
                peeks
                    || match (before.details, self.details) {
                        (Showing::Hidden, now) => now != Showing::Hidden,
                        (was, Showing::Hidden) => was == Showing::Docked,
                        _ => false,
                    }
            }
            TutorialStep::ViewAs => {
                self.filter.subjects() != before.filter.subjects() && !self.filter.is_open()
            }
            TutorialStep::Surfaces => {
                let is_table = now.tab == CenterTab::Visual;
                let has_changed = is_table && differs(&before.surface, &self.surface);
                let has_opened = self.is_scarce && has_moved;
                now.section == Section::Surfaces && (has_changed || has_opened)
            }
            TutorialStep::Patches => {
                let pages = [Section::SoftwarePatches, Section::Overlays];
                has_moved && pages.contains(&now.section)
            }
            TutorialStep::Policies => has_moved && now.section == Section::Policies,
            TutorialStep::Reasons => {
                let is_there = [now, then].map(|spot| spot.section.place() == Place::Reasons);
                is_there == [true; 2] && (has_moved || self.sort != before.sort)
            }
            TutorialStep::Projects => {
                has_moved && (now.shows_a_project() || self.is_scarce && now.shows_a_group())
            }
            TutorialStep::Tabs => {
                let is_split = self.beside.is_some() && self.beside != before.beside;
                is_split || (self.count == before.count && self.active != before.active)
            }
            TutorialStep::Search => {
                let has_opened = self.has_palette && !before.has_palette;
                has_opened || self.has_asked || (has_moved && now.section == Section::Search)
            }
            TutorialStep::Workspace => {
                let pages = [
                    Section::Sources,
                    Section::Findings,
                    Section::Changes,
                    Section::Settings,
                ];
                has_moved && pages.contains(&now.section)
            }
        }
    }
}

#[derive(Default)]
pub struct Tutorial {
    pub is_open: bool,
    pub lookup: bool,
    pub search: LookupState,
    pub step: TutorialStep,
    pub done: std::collections::HashSet<TutorialStep>,
    pub was_typing: bool,
    pub is_scarce: bool,
    pub opened: Option<(Pane, Showing)>,
    back: Vec<TutorialStep>,
    forward: Vec<TutorialStep>,
    before: Option<Seen>,
    has_answer: bool,
    chose_filter: bool,
}

impl Tutorial {
    pub fn is_on_page(&self, studio: &Studio) -> bool {
        let section = studio.section;
        let is_overview = studio.shown_tab() == CenterTab::Visual;
        match self.step {
            TutorialStep::Delivery => studio.shows_delivery(),
            TutorialStep::Surfaces => section == Section::Surfaces && is_overview,
            TutorialStep::Patches => {
                [Section::SoftwarePatches, Section::Overlays].contains(&section)
            }
            TutorialStep::Policies => section == Section::Policies,
            TutorialStep::Reasons => section.place() == Place::Reasons,
            TutorialStep::Projects => section == Section::Projects,
            TutorialStep::Search => section == Section::Search,
            TutorialStep::Workspace => studio.is_page(),
            _ => true,
        }
    }

    pub fn neighbours(&self) -> [Option<TutorialStep>; 2] {
        let index = TOUR.iter().position(|step| *step == self.step).unwrap_or(0);
        let previous = self
            .back
            .last()
            .copied()
            .or_else(|| index.checked_sub(1).map(|i| TOUR[i]));
        let next = self.forward.last().or_else(|| TOUR.get(index + 1)).copied();
        [previous, next]
    }

    pub fn back(&mut self) -> Option<TutorialStep> {
        let step = self.neighbours()[0]?;
        self.back.pop();
        self.forward.push(self.step);
        Some(step)
    }

    pub fn next(&mut self) -> Option<TutorialStep> {
        let step = self.neighbours()[1]?;
        self.forward.pop();
        self.back.push(self.step);
        Some(step)
    }

    pub fn jump(&mut self, step: TutorialStep) {
        if step != self.step {
            self.forward.clear();
            if self.lookup {
                self.back.push(self.step);
            } else {
                self.back.clear();
            }
        }
    }

    pub fn reset(&mut self) {
        self.search.reset();
        *self = Self {
            search: std::mem::take(&mut self.search),
            ..Self::default()
        };
    }

    pub fn find(&mut self) {
        self.is_open = true;
        self.lookup = true;
        self.search.focus = true;
        self.forget();
    }

    pub fn go(&mut self, step: TutorialStep) {
        self.lookup = false;
        self.is_open = true;
        self.step = step;
        self.forget();
    }

    pub fn forget(&mut self) {
        self.before = None;
        self.has_answer = false;
        self.chose_filter = false;
    }

    pub fn hear(&mut self, action: &Action, here: Section) {
        self.chose_filter |= matches!(action, Action::Filter(_));
        self.has_answer |= match (self.step, action) {
            (TutorialStep::Policies, Action::Section(Section::Policies)) => true,
            (TutorialStep::Surfaces, Action::Section(Section::Surfaces))
            | (
                TutorialStep::Projects,
                Action::Section(Section::Projects) | Action::Place(Place::Projects),
            ) => self.is_scarce,
            (TutorialStep::Search, Action::Ui(UiEvent::OpenSource { .. })) => {
                here == Section::Search
            }
            _ => false,
        };
    }

    pub fn watch(&mut self, now: Option<Seen>, is_user: bool) -> bool {
        let before = std::mem::replace(&mut self.before, now);
        let pair = self.before.as_ref().zip(before.as_ref());

        let has_answer = std::mem::take(&mut self.has_answer);
        let has_changed = pair.is_some_and(|(now, before)| now.completes(self.step, before));
        let chose_filter = std::mem::take(&mut self.chose_filter);
        let answered = match self.step {
            TutorialStep::ViewAs => chose_filter && has_changed,
            _ => has_answer || has_changed,
        };
        is_user && answered && self.done.insert(self.step)
    }
}
