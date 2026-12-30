use super::{CenterTab, Pane, Place, Section, Studio};
use crate::session::Session;
use crate::tabs::{Page, TabView, Tabs};
use awp_core::{AnyEntityId, DeliveryReceiver, FileId, GroupTarget, NavigationTarget, Scope};
use awp_ui::{IconKind, TabAction, TabLabel, UiEvent, labels, part_name};
use std::mem::swap;

impl Studio {
    pub fn browsed(&self) -> Section {
        match self.section.tool() {
            Some(_) => self.last_browsed,
            None => self.section,
        }
    }

    pub fn group_target(&self) -> Option<GroupTarget> {
        let session = self.session.as_ref()?;
        if session.is_empty_handed() {
            return self.section.group();
        }
        Some(match session.selected()? {
            AnyEntityId::Project(id) => GroupTarget::Project(id.clone()),
            AnyEntityId::Loadout(id) => GroupTarget::Loadout(id.clone()),
            AnyEntityId::Adviser(id) => GroupTarget::Scope(Scope::Adviser(id.clone())),
            _ => return None,
        })
    }

    pub fn page(&self) -> Option<Page> {
        let session = self.session.as_ref()?;
        if let Some(tool) = self.section.tool() {
            return Some(Page::Target(tool));
        }
        if self.is_page() {
            return Some(Page::Section(self.section));
        }
        if let Some(document) = session.document() {
            return Some(Page::Target(NavigationTarget::Document(
                document.id.clone(),
            )));
        }
        let shown = self.shown_tab();
        if let (CenterTab::Effective, Some(receiver)) = (shown, session.receiver()) {
            return Some(Page::Target(NavigationTarget::DeliveryReceiver {
                receiver: receiver.id().to_owned(),
                harness: session.chosen_harness(),
            }));
        }
        let group = self.group_target();
        Some(match (session.selected(), group) {
            (Some(_), Some(group)) if shown == CenterTab::Group => {
                Page::Target(NavigationTarget::Group(group))
            }
            (Some(id), _) => Page::Target(NavigationTarget::Entity(id.clone())),
            (None, _) if self.tab == CenterTab::Source => match session.active_source() {
                Some(file) => Page::Target(NavigationTarget::Document(file.id.clone())),
                None => Page::Section(self.section),
            },
            (None, Some(group)) => Page::Target(NavigationTarget::Group(group)),
            (None, None) => Page::Section(self.section),
        })
    }

    fn view_with(&self, held: crate::session::Held) -> TabView {
        TabView {
            section: self.section,
            tab: self.tab,
            split_compiled: self.split_compiled,
            list: self.list.clone(),
            uses: self.uses.clone(),
            held,
        }
    }

    pub fn copy_view(&mut self) -> Option<TabView> {
        let held = self.session.as_mut()?.copy_view();
        Some(self.view_with(held))
    }

    fn exchange(&mut self, view: &mut TabView) {
        swap(&mut self.section, &mut view.section);
        swap(&mut self.tab, &mut view.tab);
        swap(&mut self.split_compiled, &mut view.split_compiled);
        swap(&mut self.list, &mut view.list);
        swap(&mut self.uses, &mut view.uses);
        if let Some(session) = &mut self.session {
            session.exchange_view(&mut view.held);
        }
    }

    fn enter(&mut self, id: u64) {
        let Some(tab) = self.tabs.get(id) else {
            return;
        };
        let page = tab.page.clone();
        match tab.view.take() {
            Some(mut view) => self.exchange(&mut view),
            None => {
                let mut fresh = self.view_with(Default::default());
                self.exchange(&mut fresh);
                self.open_page(&page);
            }
        }
    }

    fn park(&mut self, view: Option<TabView>) {
        if let Some(tab) = self.tabs.get(self.tabs.active) {
            tab.view = view;
        }
    }

    pub fn follow(&mut self, left: Option<TabView>) {
        self.last_browsed = self.browsed();
        let Some(page) = self.page() else {
            return;
        };
        let Some(current) = self.tabs.current() else {
            self.tabs.active = self.tabs.add(page.clone(), page.is_tool(), None);
            return;
        };
        if current.page == page {
            return;
        }
        let stays = left.is_none() || current.page.is_about(&page);
        let is_free = !current.is_kept && !page.is_tool();
        let known = self.tabs.showing(&page);
        if let Some(known) = known.filter(|_| !stays) {
            self.park(left);
            self.bring(known);
            return;
        }
        if stays || is_free {
            if let Some(tab) = self.tabs.get(self.tabs.active) {
                tab.page = page;
            }
            return;
        }
        self.park(left);
        let preview = self.tabs.preview().filter(|_| !page.is_tool());
        let id = match preview {
            Some(id) => {
                if let Some(tab) = self.tabs.get(id) {
                    tab.page = page;
                    tab.view = None;
                }
                id
            }
            None => self.tabs.add(page.clone(), page.is_tool(), None),
        };
        self.tabs.active = id;
    }

    fn bring(&mut self, id: u64) {
        if let Some(tab) = self.tabs.get(id) {
            tab.view = None;
        }
        if self.tabs.beside == Some(id) {
            self.tabs.beside = Some(self.tabs.active);
            self.tabs.is_right = !self.tabs.is_right;
        }
        self.tabs.active = id;
    }

    pub fn activate(&mut self, id: u64) {
        if id == self.tabs.active || self.tabs.place(id).is_none() {
            return;
        }
        let left = self.copy_view();
        self.park(left);
        let entered = self.tabs.get(id).and_then(|tab| tab.view.take());
        self.bring(id);
        if let Some(tab) = self.tabs.get(id) {
            tab.view = entered;
        }
        self.enter(id);
        self.settle_view();
    }

    fn settle_view(&mut self) {
        self.peek = false;
        self.peeks_uses = false;
        if let Some(session) = &mut self.session {
            session.follow_selection = true;
        }
        self.follow(None);
    }

    pub fn beside<R>(&mut self, show: impl FnOnce(&mut Self) -> R) -> Option<R> {
        let id = self.tabs.beside?;
        if self.tabs.get(id)?.view.is_none() {
            let mut active = self.copy_view()?;
            self.enter(id);
            let view = self.copy_view();
            self.exchange(&mut active);
            self.tabs.get(id)?.view = view;
        }
        let mut view = self.tabs.get(id)?.view.take()?;
        let kept = (self.peek, self.pane);
        self.exchange(&mut view);
        let result = show(self);
        self.exchange(&mut view);
        (self.peek, self.pane) = kept;
        self.tabs.get(id)?.view = Some(view);
        Some(result)
    }

    pub fn open_page(&mut self, page: &Page) {
        match page {
            Page::Section(section) => self.open_section(*section),
            Page::Target(target) => {
                self.open_target(target.clone());
                if matches!(target, NavigationTarget::Entity(_))
                    && self.page().as_ref() != Some(page)
                {
                    self.tab = CenterTab::Visual;
                }
            }
        }
    }

    fn open_raw(&mut self, id: FileId) {
        let Some(session) = &mut self.session else {
            return;
        };
        if session.snapshot.document(&id).is_some() {
            self.apply(UiEvent::OpenDocument(id));
        } else if session.snapshot.file(&id).is_some() {
            session.clear_selection();
            session.show_file(Some(id));
            self.section = Section::Documents;
            self.tab = CenterTab::Source;
        }
    }

    pub fn open_target(&mut self, target: NavigationTarget) {
        let id = match target {
            NavigationTarget::WorkspaceSources => return self.open_section(Section::Sources),
            NavigationTarget::Search => return self.open_section(Section::Search),
            NavigationTarget::Settings => return self.open_section(Section::Settings),
            NavigationTarget::Document(id) => return self.open_raw(id),
            NavigationTarget::Entity(id) => return self.apply(UiEvent::Select(id)),
            NavigationTarget::DeliveryReceiver { receiver, harness } => {
                return self.open_receiver(&receiver, harness);
            }
            NavigationTarget::Group(group) => match group {
                GroupTarget::Project(id) | GroupTarget::Scope(Scope::Project(id)) => {
                    AnyEntityId::from(id)
                }
                GroupTarget::Loadout(id) | GroupTarget::Scope(Scope::Loadout(id)) => id.into(),
                GroupTarget::Scope(Scope::Adviser(id)) => id.into(),
                group => {
                    let section = Section::of_group(&group);
                    return self.open_section(section.unwrap_or(self.browsed()));
                }
            },
        };
        self.apply(UiEvent::Select(id));
        self.tab = CenterTab::Group;
    }

    fn open_receiver(&mut self, id: &str, harness: Option<String>) {
        let Some(session) = &self.session else {
            return;
        };
        let receivers = session.snapshot.delivery_receivers();
        let receiver = receivers.into_iter().find(|item| item.id() == id);
        let id = match receiver {
            Some(DeliveryReceiver::Harness(id)) => return self.apply(UiEvent::OpenHarness(id)),
            Some(DeliveryReceiver::Profile(id)) => AnyEntityId::from(id),
            Some(DeliveryReceiver::Loadout(id)) => id.into(),
            Some(DeliveryReceiver::Project(id)) => id.into(),
            Some(DeliveryReceiver::Adviser(id)) => id.into(),
            None => return self.open_section(Section::Profiles),
        };
        self.apply(UiEvent::Select(id));
        if let Some(session) = &mut self.session {
            session.choose_harness(harness);
        }
        self.tab = CenterTab::Effective;
    }

    pub fn bring_event(&mut self, event: &UiEvent) {
        let entity = |id: &AnyEntityId| Page::Target(NavigationTarget::Entity(id.clone()));
        let page = match event {
            UiEvent::Select(id) => entity(id),
            UiEvent::Open(target) => Page::Target(target.clone()),
            UiEvent::OpenDocument(id) => Page::Target(NavigationTarget::Document(id.clone())),
            UiEvent::OpenHarness(id) => Page::Target(NavigationTarget::DeliveryReceiver {
                receiver: id.clone(),
                harness: Some(id.clone()),
            }),
            _ => return,
        };
        if let Some(id) = self.tabs.about(&page) {
            self.activate(id);
        }
    }

    pub fn bring_section(&mut self, section: Section) {
        let group = section.group().map(NavigationTarget::Group);
        let page = section.tool().or(group);
        let page = page.map_or(Page::Section(section), Page::Target);
        if let Some(id) = self.tabs.showing(&page) {
            self.activate(id);
        }
    }

    pub fn bring_place(&mut self, place: Place) {
        if self.section.place() != place {
            self.bring_section(place.sections()[0]);
        }
    }

    pub fn keep_tab(&mut self) {
        if let Some(tab) = self.tabs.get(self.tabs.active) {
            tab.is_kept = true;
        }
    }

    pub fn act_on_tabs(&mut self, action: TabAction) {
        match action {
            TabAction::Open(id) => {
                self.activate(id);
                self.pane = Pane::Workbench;
            }
            TabAction::Keep(id) => {
                self.activate(id);
                self.keep_tab();
            }
            TabAction::Close(id) => self.close_tab(id),
            TabAction::CloseActive => self.close_tab(self.tabs.active),
            TabAction::CloseOthers(id) => {
                self.activate(id);
                let others: Vec<_> = self.tabs.all.iter().map(|tab| tab.id).collect();
                for other in others.into_iter().filter(|other| *other != id) {
                    self.close_tab(other);
                }
            }
            TabAction::Reopen => self.reopen(),
            TabAction::Next(is_forward) => {
                if let Some(id) = self.tabs.step(is_forward) {
                    self.activate(id);
                }
            }
            TabAction::Compare(id) => {
                self.tabs.beside = (id != self.tabs.active).then_some(id);
                self.tabs.is_right = false;
            }
            TabAction::EndCompare => self.tabs.beside = None,
            TabAction::ToggleCompare => {
                self.tabs.beside = match self.tabs.beside {
                    Some(_) => None,
                    None => self.tabs.beside_of(self.tabs.active),
                };
                self.tabs.is_right = false;
            }
            TabAction::SaveView(id) => self.save_view(id),
        }
    }

    pub fn compare_harness(&mut self, harness: Option<String>) {
        let page = self.tabs.current().map(|tab| tab.page.clone());
        let Some(Page::Target(NavigationTarget::DeliveryReceiver { receiver, .. })) = page else {
            return;
        };
        let Some(session) = &mut self.session else {
            return;
        };
        let chosen = session.chosen_harness();
        session.choose_harness(harness.clone());
        let view = self.copy_view();
        if let Some(session) = &mut self.session {
            session.choose_harness(chosen);
        }
        self.keep_tab();
        let page = Page::Target(NavigationTarget::DeliveryReceiver { receiver, harness });
        let known = self.tabs.showing(&page);
        let id = known.unwrap_or_else(|| self.tabs.add(page, true, view));
        self.act_on_tabs(TabAction::Compare(id));
    }

    fn close_tab(&mut self, id: u64) {
        if self.tabs.all.len() == 1 {
            let section = self.browsed();
            self.tabs.remove(id);
            self.open_section(section);
            self.follow(None);
            return;
        }
        if id == self.tabs.active {
            let heir = self.tabs.beside.or_else(|| self.tabs.beside_of(id));
            if let Some(heir) = heir {
                self.activate(heir);
            }
        }
        self.tabs.remove(id);
        if self.tabs.beside.is_none() {
            self.tabs.is_right = false;
        }
    }

    fn reopen(&mut self) {
        while let Some(tab) = self.tabs.last_closed() {
            if !self.exists(&tab.page) {
                continue;
            }
            let id = match self.tabs.showing(&tab.page) {
                Some(id) => id,
                None => self.tabs.add(tab.page, true, tab.view),
            };
            self.activate(id);
            return;
        }
    }

    pub fn exists(&self, page: &Page) -> bool {
        let Some(Session { snapshot, .. }) = &self.session else {
            return false;
        };
        let has = |id: &AnyEntityId| snapshot.symbol(id).is_some();
        let Page::Target(target) = page else {
            return true;
        };
        match target {
            NavigationTarget::Entity(id) => has(id),
            NavigationTarget::Document(id) => snapshot.file(id).is_some(),
            NavigationTarget::DeliveryReceiver { receiver, .. } => {
                let receivers = snapshot.delivery_receivers();
                receivers.iter().any(|item| item.id() == receiver)
            }
            NavigationTarget::Group(group) => match group {
                GroupTarget::Project(id) | GroupTarget::Scope(Scope::Project(id)) => {
                    has(&id.clone().into())
                }
                GroupTarget::Loadout(id) | GroupTarget::Scope(Scope::Loadout(id)) => {
                    has(&id.clone().into())
                }
                GroupTarget::Scope(Scope::Adviser(id)) => has(&id.clone().into()),
                _ => true,
            },
            _ => true,
        }
    }

    pub fn restore_tabs(
        &mut self,
        pages: Vec<(Option<Page>, bool)>,
        (active, beside, ratio): (Option<usize>, Option<usize>, f32),
    ) {
        let mut tabs = Tabs::default();
        tabs.ratio = ratio;
        let mut ids = Vec::new();
        for (page, is_kept) in pages {
            let page = page.filter(|page| self.exists(page));
            let id = page.map(|page| {
                let id = tabs.showing(&page);
                id.unwrap_or_else(|| tabs.add(page, is_kept, None))
            });
            tabs.active = id.unwrap_or(tabs.active);
            ids.push(id);
        }
        let find = |place: Option<usize>| ids.get(place?).copied().flatten();
        let Some(first) = find(active).or_else(|| ids.iter().copied().flatten().next()) else {
            return;
        };
        tabs.active = first;
        tabs.beside = find(beside).filter(|id| *id != first);
        self.tabs = tabs;
        self.enter(first);
        self.settle_view();
        self.sidebar.put(crate::views::section_key(self.browsed()));
    }

    pub fn tab_labels(&self) -> Vec<TabLabel> {
        let Some(session) = &self.session else {
            return Vec::new();
        };
        let tabs = self.tabs.all.iter();
        let labels = tabs.map(|tab| {
            let (icon, title, hint) = self.title_of(session, &tab.page);
            TabLabel {
                id: tab.id,
                icon,
                title,
                hint,
                is_kept: tab.is_kept,
                is_dirty: file_of(session, &tab.page)
                    .is_some_and(|file| session.dirty().contains(&file)),
                can_save_view: tab.page.target().is_some_and(|_| !tab.page.is_tool()),
            }
        });
        labels.collect()
    }

    pub fn title_of(&self, session: &Session, page: &Page) -> (IconKind, String, String) {
        let snapshot = &session.snapshot;
        let entity = |id: &AnyEntityId| {
            let kind = labels::symbol_kind(id.kind()).to_owned();
            let symbol = snapshot.symbol(id);
            let title = symbol.map_or(id.as_str(), |item| item.label()).to_owned();
            (IconKind::for_symbol(id.kind()), title, kind)
        };
        let section = |section: Section| {
            let place = section.place().title().to_owned();
            (section.icon(), section.title().to_owned(), place)
        };
        let target = match page {
            Page::Section(shown) => return section(*shown),
            Page::Target(target) => target,
        };
        match target {
            NavigationTarget::Entity(id) => entity(id),
            NavigationTarget::Document(id) => {
                let title = snapshot.document(id).map(|item| item.title.clone());
                let name = id.as_str().rsplit('/').next().unwrap_or_default();
                let title = title.unwrap_or_else(|| name.to_owned());
                (IconKind::Document, title, id.to_string())
            }
            NavigationTarget::DeliveryReceiver { receiver, harness } => {
                let name = part_name(snapshot, receiver);
                let harness = harness.as_ref().filter(|id| *id != receiver);
                let harness = harness.map(|id| part_name(snapshot, id));
                let title = [Some(name), harness].into_iter().flatten();
                let title = title.collect::<Vec<_>>().join(" · ");
                let hint = CenterTab::Effective.title().to_owned();
                (IconKind::Route, title, hint)
            }
            NavigationTarget::Group(group) => match group {
                GroupTarget::Project(id) | GroupTarget::Scope(Scope::Project(id)) => {
                    entity(&id.clone().into())
                }
                GroupTarget::Loadout(id) | GroupTarget::Scope(Scope::Loadout(id)) => {
                    entity(&id.clone().into())
                }
                GroupTarget::Scope(Scope::Adviser(id)) => entity(&id.clone().into()),
                group => section(Section::of_group(group).unwrap_or(self.browsed())),
            },
            NavigationTarget::WorkspaceSources => section(Section::Sources),
            NavigationTarget::Search => section(Section::Search),
            NavigationTarget::Settings => section(Section::Settings),
        }
    }

    pub fn other_harnesses(&self) -> Vec<Option<String>> {
        let Some(session) = &self.session else {
            return Vec::new();
        };
        if !self.shows_delivery() || session.opened_harness().is_some() {
            return Vec::new();
        }
        let mut choices = session.harness_choices_of_view();
        let chosen = session.chosen_harness();
        choices.retain(|choice| *choice != chosen);
        choices
    }
}

fn file_of(session: &Session, page: &Page) -> Option<FileId> {
    let id = match page.target()? {
        NavigationTarget::Document(id) => return Some(id.clone()),
        NavigationTarget::Entity(id) => id.clone(),
        NavigationTarget::Group(GroupTarget::Project(id)) => id.clone().into(),
        NavigationTarget::Group(GroupTarget::Loadout(id)) => id.clone().into(),
        NavigationTarget::Group(GroupTarget::Scope(Scope::Adviser(id))) => id.clone().into(),
        NavigationTarget::DeliveryReceiver { receiver, .. } => {
            let mut symbols = session.snapshot.symbols.iter();
            symbols
                .find(|item| item.id.as_str() == receiver)?
                .id
                .clone()
        }
        _ => return None,
    };
    let symbol = session.snapshot.symbol(&id)?;
    symbol.span.as_ref().map(|span| span.file.clone())
}
