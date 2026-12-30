use super::{CenterTab, Pane, Place, Section, Studio};
use crate::history::{Opened, Point};
use crate::scope::Filter;
use crate::session::Session;
use awp_core::{AnyEntityId, DeliveryReceiver, Scope, Span, SymbolInfo};
use awp_ui::UiEvent;

fn is_delivery_subject(id: &AnyEntityId) -> bool {
    matches!(
        id,
        AnyEntityId::Profile(_) | AnyEntityId::Loadout(_) | AnyEntityId::Adviser(_)
    )
}

fn has_group(id: &AnyEntityId) -> bool {
    matches!(id, AnyEntityId::Project(_) | AnyEntityId::Loadout(_))
}

impl Studio {
    pub fn tabs(&self) -> Vec<CenterTab> {
        let Some(session) = &self.session else {
            return Vec::new();
        };
        let is_harness = session.opened_harness().is_some();
        let is_loose = session.is_empty_handed() && self.tab != CenterTab::Source;
        let is_placed = |symbol: &SymbolInfo| symbol.span.is_some();
        let has_source = !is_harness
            && !is_loose
            && session.active_source().is_some()
            && session.selected_symbol().is_none_or(is_placed);
        let is_offered = |tab: &CenterTab| match tab {
            CenterTab::Group => self.group_target().is_some(),
            CenterTab::Effective => session.receiver().is_some(),
            CenterTab::Visual => true,
            CenterTab::Split | CenterTab::Source => has_source,
            CenterTab::Compiled => !session.variants().is_empty(),
        };
        CenterTab::ALL.into_iter().filter(is_offered).collect()
    }

    pub fn shown_tab(&self) -> CenterTab {
        match self.tabs().contains(&self.tab) {
            true => self.tab,
            false => CenterTab::Visual,
        }
    }

    pub fn is_page(&self) -> bool {
        self.section.place().is_page()
    }

    pub fn shows_delivery(&self) -> bool {
        !self.is_page() && self.shown_tab() == CenterTab::Effective
    }

    pub fn shows_loose_file(&self) -> bool {
        let session = self.session.as_ref();
        session.is_some_and(Session::is_empty_handed) && self.tab == CenterTab::Source
    }

    pub fn shows_group(&self) -> bool {
        !self.is_page() && self.shown_tab() == CenterTab::Group
    }

    pub fn lists_rows(&self) -> bool {
        let session = self.session.as_ref();
        let is_overview = session.is_some_and(Session::is_empty_handed);
        let shows_map = session.is_some_and(|session| session.panes.reasons.shows_map);
        is_overview
            && self.shown_tab() == CenterTab::Visual
            && (self.section == Section::Surfaces || self.section == Section::Tenets && !shows_map)
    }

    pub fn open_place(&mut self, place: Place) {
        if self.section.place() != place {
            self.section = place.sections()[0];
            if !place.is_page() {
                self.show_overview();
            }
        }
        self.list = Default::default();
        self.peek = false;
        self.pane = match place.is_page() {
            true => Pane::Workbench,
            false => Pane::Sidebar,
        };
        self.sidebar.put(crate::views::section_key(self.section));
        if let Some(session) = &mut self.session {
            session.follow_selection = true;
        }
    }

    pub fn open_section(&mut self, section: Section) {
        if section.tool().is_some() {
            self.section = section;
            self.peek = false;
            self.pane = Pane::Workbench;
            if let (Section::Search, Some(session)) = (section, &mut self.session) {
                session.panes.search.asks_focus = true;
            }
            return;
        }
        self.section = section;
        self.sidebar.put(crate::views::section_key(section));
        self.show_overview();
    }

    fn show_overview(&mut self) {
        self.split_compiled = false;
        if self.tab != CenterTab::Split {
            self.tab = match self.section.group() {
                Some(_) => CenterTab::Group,
                None => CenterTab::Visual,
            };
        }
        if let Some(session) = &mut self.session {
            session.clear_selection();
        }
    }

    fn open_scope(&mut self, scope: Scope) {
        let (id, section) = match scope {
            Scope::Project(id) => (AnyEntityId::from(id), Section::Projects),
            Scope::Adviser(id) => (AnyEntityId::from(id), Section::Advisers),
            Scope::Loadout(id) => (AnyEntityId::from(id), Section::Loadouts),
            Scope::Global => {
                self.section = Section::Global;
                self.show_overview();
                return;
            }
            Scope::Workspace => {
                self.tab = CenterTab::Visual;
                self.show_overview();
                return;
            }
        };
        self.apply(UiEvent::Select(id));
        self.section = section;
        self.tab = CenterTab::Group;
        self.split_compiled = false;
    }

    fn select(&mut self, id: AnyEntityId) {
        let Some(session) = &mut self.session else {
            return;
        };
        let symbol = session.snapshot.symbol(&id);
        let is_listed =
            symbol.is_some_and(|symbol| Section::owning(&symbol.scope) == Some(self.section));
        if !is_listed {
            self.section = Section::holding(id.kind()).unwrap_or(self.section);
        }
        let is_new = session.selected() != Some(&id);
        if has_group(&id) && is_new && !self.tab.shows_source() {
            self.tab = CenterTab::Group;
        } else if is_delivery_subject(&id) && session.receiver().is_none() {
            self.tab = CenterTab::Effective;
        }
        session.select(id);
    }

    fn open_document(&mut self, id: awp_core::FileId) {
        let Some(session) = &mut self.session else {
            return;
        };
        let Some(document) = session.snapshot.document(&id) else {
            return;
        };
        if !self.section.lists(document) {
            let listing = Section::all().find(|section| section.lists(document));
            let owning = Section::owning(&document.scope);
            self.section = owning.or(listing).unwrap_or(Section::Documents);
        }
        if self.tab == CenterTab::Compiled {
            self.tab = CenterTab::Visual;
        }
        session.open_document(id);
    }

    fn open_source(&mut self, id: &str, span: &Span) {
        let Some(session) = &self.session else {
            return;
        };
        let snapshot = &session.snapshot;
        let named = snapshot.symbols.iter().find(|item| item.id.as_str() == id);
        let entity = named.map(|symbol| symbol.id.clone());
        if let Some(entity) = entity {
            self.select(entity);
        } else if snapshot.document(&span.file).is_some() {
            self.open_document(span.file.clone());
        } else if let Some(session) = &mut self.session {
            session.clear_selection();
            self.section = Section::Documents;
        }
        if let Some(session) = &mut self.session {
            session.reveal(span);
        }
        self.tab = CenterTab::Source;
        self.pane = Pane::Workbench;
    }

    fn open_delivery(&mut self, receiver: DeliveryReceiver, harness: Option<String>, item: &str) {
        let id = match receiver {
            DeliveryReceiver::Profile(id) => AnyEntityId::from(id),
            DeliveryReceiver::Loadout(id) => id.into(),
            DeliveryReceiver::Project(id) => id.into(),
            DeliveryReceiver::Adviser(id) => id.into(),
            DeliveryReceiver::Harness(id) => {
                self.open_harness(id);
                self.point_at(item);
                return;
            }
        };
        self.select(id);
        if let Some(session) = &mut self.session {
            session.choose_harness(harness);
        }
        self.point_at(item);
    }

    fn point_at(&mut self, item: &str) {
        if let Some(session) = &mut self.session {
            session.delivery.cursor.put(item);
        }
        self.tab = CenterTab::Effective;
        self.pane = Pane::Workbench;
    }

    fn open_harness(&mut self, id: String) {
        if let Some(session) = &mut self.session {
            session.open_harness(Some(id));
            session.follow_selection = true;
        }
        self.section = Section::Harnesses;
        self.tab = CenterTab::Effective;
    }

    pub fn apply(&mut self, event: UiEvent) {
        let is_page = self.is_page();
        let Some(session) = &mut self.session else {
            return;
        };
        let is_loose = is_page || session.is_empty_handed();
        match event {
            UiEvent::Select(id) => self.select(id),
            UiEvent::OpenDocument(id) => self.open_document(id),
            UiEvent::Reveal(span) if is_loose => {
                let id = session.enclosing(&span).map(|symbol| symbol.id.to_string());
                self.open_source(&id.unwrap_or_default(), &span);
            }
            UiEvent::Reveal(span) => {
                session.reveal(&span);
                if !self.tab.shows_source() {
                    self.tab = CenterTab::Split;
                }
            }
            UiEvent::Falsify(premise) => session.falsified = premise,
            UiEvent::ApplyQuickFix(fix) => {
                session.apply_fix(&fix);
            }
            UiEvent::Explore { scope, kind } => {
                self.filter = Filter::owned_by(scope, &session.snapshot);
                self.section = Section::holding(kind).unwrap_or(self.section);
                self.tab = CenterTab::Visual;
                session.clear_selection();
            }
            UiEvent::OpenScope(scope) => self.open_scope(scope),
            UiEvent::BeginImport => self.import.open = true,
            UiEvent::OpenSource { id, span } => self.open_source(&id, &span),
            UiEvent::OpenHarness(id) => self.open_harness(id),
            UiEvent::UseHarness(id) => session.choose_harness(id),
            UiEvent::OpenDelivery {
                receiver,
                harness,
                item,
            } => self.open_delivery(receiver, harness, &item),
            UiEvent::OpenFinding(finding) => {
                session.panes.surfaces.point_at(finding);
                self.open_section(Section::Surfaces);
                self.tab = CenterTab::Visual;
                self.pane = Pane::Workbench;
            }
            UiEvent::Rule(ruling) => self.rule(&ruling),
            UiEvent::Open(target) => self.open_target(target),
            UiEvent::Organize(change) => self.organize(change),
        }
    }

    pub fn is_outside_view(&self) -> bool {
        let Some(session) = self.session.as_ref().filter(|_| !self.filter.is_open()) else {
            return false;
        };
        if let Some(document) = session.document() {
            return !self.filter.holds(document.id.as_str(), &document.scope);
        }
        if let Some(harness) = session.opened_harness() {
            return !self.filter.holds(&harness.id, &Scope::Workspace);
        }
        let symbol = session.selected_symbol();
        symbol.is_some_and(|symbol| !self.filter.holds_symbol(symbol))
    }

    pub fn here(&self) -> Option<Point> {
        let session = self.session.as_ref()?;
        let opened = if let Some(harness) = session.opened_harness() {
            Opened::Harness(harness.id.clone())
        } else if let Some(document) = session.document() {
            Opened::Document(document.id.clone())
        } else if let Some(id) = session.selected() {
            Opened::Entity(id.clone())
        } else {
            Opened::Nothing
        };
        Some(Point {
            section: self.section,
            tab: self.shown_tab(),
            opened,
            harness: session.chosen_harness(),
            row: session.delivery.cursor.key().map(str::to_owned),
            list: self.list.clone(),
            file: session.active_source().map(|file| file.id.clone()),
            pane: self.pane,
        })
    }

    pub fn travel(&mut self, is_forward: bool) {
        let Some(here) = self.here() else {
            return;
        };
        let Some(session) = &self.session else {
            return;
        };
        let snapshot = &session.snapshot;
        let exists = |point: &Point| match &point.opened {
            Opened::Nothing => true,
            Opened::Entity(id) => snapshot.symbol(id).is_some(),
            Opened::Document(id) => snapshot.document(id).is_some(),
            Opened::Harness(id) => snapshot.harness(id).is_some(),
        };
        if let Some(point) = self.history.travel(here, is_forward, exists) {
            self.restore(point);
        }
    }

    fn restore(&mut self, point: Point) {
        let Some(session) = &mut self.session else {
            return;
        };
        match point.opened {
            Opened::Nothing => session.clear_selection(),
            Opened::Entity(id) => session.select(id),
            Opened::Document(id) => session.open_document(id),
            Opened::Harness(id) => session.open_harness(Some(id)),
        }
        session.show_file(point.file);
        if session.receiver().is_some() {
            session.choose_harness(point.harness);
        }
        if let Some(row) = point.row {
            session.delivery.cursor.put(row);
        }
        session.follow_selection = true;
        self.section = point.section;
        self.tab = point.tab;
        self.list = point.list;
        self.pane = point.pane;
        self.peek = false;
        self.peeks_uses = false;
    }
}
