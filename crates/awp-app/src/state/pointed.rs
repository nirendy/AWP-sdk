use super::{CenterTab, Pane, Section, Studio};
use crate::views;
use awp_core::{AnyEntityId, Span};
use awp_ui::{UiEvent, surface_source};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pointed {
    pub id: Option<AnyEntityId>,
    pub source: Option<UiEvent>,
}

impl Studio {
    fn named(&self, key: &str) -> Pointed {
        let snapshot = self.session.as_ref().map(|session| &session.snapshot);
        let symbols = snapshot.into_iter().flat_map(|all| &all.symbols);
        let mut symbols = symbols.map(|symbol| &symbol.id);
        if let Some(id) = symbols.find(|id| id.as_str() == key) {
            return Pointed {
                id: Some(id.clone()),
                source: None,
            };
        }
        let mut documents = snapshot.into_iter().flat_map(|all| &all.documents);
        let document = documents.find(|item| item.id.as_str() == key);
        Pointed {
            id: None,
            source: document.map(|item| UiEvent::OpenDocument(item.id.clone())),
        }
    }

    fn at_event(&self, event: UiEvent) -> Pointed {
        match event {
            UiEvent::Select(id) => self.named(id.as_str()),
            UiEvent::OpenSource { ref id, .. } => Pointed {
                source: Some(event.clone()),
                ..self.named(id)
            },
            UiEvent::OpenDelivery { ref item, .. } => {
                let named = self.named(item);
                match named.id {
                    Some(_) => named,
                    None => Pointed {
                        source: named.source.or_else(|| Some(event.clone())),
                        id: None,
                    },
                }
            }
            event => Pointed {
                id: None,
                source: Some(event),
            },
        }
    }

    fn at_row(&self) -> Option<Pointed> {
        let session = self.session.as_ref()?;
        let after_bar = |key: &str| key.split_once('|').map_or(key, |(_, id)| id).to_owned();
        let found = match self.pane {
            Pane::Sidebar => self.named(&after_bar(self.sidebar.key()?)),
            Pane::Inspector => self.at_event(views::use_at_cursor(self)?),
            Pane::Workbench if self.section == Section::Findings => {
                self.at_event(views::finding_event(self)?)
            }
            Pane::Workbench if self.is_page() => return None,
            Pane::Workbench if self.shows_delivery() => {
                let key = session.delivery.cursor.key()?;
                let is_item = key.split_once('|').map_or(key, |(id, _)| id);
                let named = self.named(is_item);
                match named == Pointed::default() {
                    true => self.named(&after_bar(key)),
                    false => named,
                }
            }
            Pane::Workbench if self.shown_tab() == CenterTab::Visual => {
                let is_overview = session.is_empty_handed();
                match self.section {
                    Section::Surfaces if is_overview => {
                        let surface = views::surface_at_cursor(session)?;
                        Pointed {
                            source: surface_source(&session.snapshot, surface),
                            ..self.named(&surface.id)
                        }
                    }
                    _ => return None,
                }
            }
            Pane::Workbench => return None,
        };
        (found != Pointed::default()).then_some(found)
    }

    pub fn shown_entity(&self) -> Option<&AnyEntityId> {
        let session = self.session.as_ref()?;
        if self.shows_group() {
            let state = session.panes.groups.get(&self.group_target()?);
            let picked = state.and_then(|state| state.picked());
            let picked = picked.and_then(|key| session.entity_named(key));
            return picked.or_else(|| session.selected());
        }
        if !(self.lists_rows() && self.section == Section::Tenets) {
            return session.selected();
        }
        let key = session.panes.reasons.cursor.key()?;
        let mut symbols = session.snapshot.symbols.iter();
        let symbol = symbols.find(|symbol| symbol.id.as_str() == key);
        symbol.map(|symbol| &symbol.id)
    }

    pub fn pointed(&self) -> Pointed {
        self.at_row().unwrap_or_else(|| Pointed {
            id: self.shown_entity().cloned(),
            source: None,
        })
    }

    pub fn open_definition(&mut self) {
        let Pointed { id, source } = self.pointed();
        if let Some(source) = source {
            self.apply(source);
            return;
        }
        let Some((session, id)) = self.session.as_ref().zip(id) else {
            return;
        };
        let symbol = session.snapshot.symbol(&id);
        let span: Option<Span> = symbol.and_then(|item| item.span.clone());
        let span = span.filter(|span| session.snapshot.file(&span.file).is_some());
        self.apply(match span {
            Some(span) => UiEvent::OpenSource {
                id: id.to_string(),
                span,
            },
            None => UiEvent::Select(id),
        });
    }

    pub fn open_usages(&mut self) {
        let selected = self.session.as_ref().and_then(|open| open.selected());
        let selected = selected.cloned();
        if let Some(id) = self.pointed().id
            && (selected.as_ref() != Some(&id) || self.is_page())
        {
            self.apply(UiEvent::Select(id));
        }
        if self.shows_delivery() {
            self.tab = CenterTab::Visual;
        }
        self.uses = Default::default();
        self.pane = Pane::Inspector;
        self.layout.show(Pane::Inspector);
    }
}
