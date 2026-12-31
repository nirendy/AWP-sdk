use crate::Locale;
use egui::{KeyboardShortcut, LayerId, Rect};
use std::borrow::Cow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    WorkspaceButton,
    ViewAsBar,
    SearchButton,
    MoreMenu,
    PlacesList,
    SidebarTree,
    TabStrip,
    WorkbenchMain,
    InspectorPane,
    StatusBar,
    Rows,
}

const ANCHORS: usize = Anchor::Rows as usize + 1;

#[derive(Debug, Clone, Copy)]
pub struct TutorialAnchors {
    shown: [Option<Rect>; ANCHORS],
    pub room: Rect,
    pub drawer: Option<(LayerId, Rect)>,
}

impl Default for TutorialAnchors {
    fn default() -> Self {
        Self {
            shown: [None; ANCHORS],
            room: Rect::ZERO,
            drawer: None,
        }
    }
}

impl TutorialAnchors {
    pub fn mark(&mut self, anchor: Anchor, rect: Rect) {
        self.shown[anchor as usize] = Some(rect);
    }

    pub fn get(&self, anchor: Anchor) -> Option<Rect> {
        self.shown[anchor as usize]
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum TutorialStep {
    #[default]
    Places,
    Delivery,
    Details,
    ViewAs,
    Surfaces,
    Patches,
    Policies,
    Reasons,
    Projects,
    Tabs,
    Search,
    Workspace,
}

pub struct Keys {
    pub caps: Vec<KeyboardShortcut>,
    pub label: &'static str,
}

pub struct Lesson {
    pub title: Cow<'static, str>,
    pub what: Cow<'static, str>,
    pub notes: Vec<Cow<'static, str>>,
    pub click: Cow<'static, str>,
    pub attempt: Cow<'static, str>,
    pub without: Option<&'static str>,
}

impl TutorialStep {
    pub fn title(self, locale: Locale) -> Cow<'static, str> {
        match self {
            Self::Places => locale.places_title().into(),
            Self::Delivery => locale.delivery_title().into(),
            Self::Details => locale.details_title().into(),
            Self::ViewAs => locale.view_title().into(),
            Self::Surfaces => locale.surfaces_title().into(),
            Self::Patches => locale.patches_title().into(),
            Self::Policies => locale.policies_title().into(),
            Self::Reasons => locale.reasons_title().into(),
            Self::Projects => locale.projects_title().into(),
            Self::Tabs => locale.tabs_title().into(),
            Self::Search => locale.search_title().into(),
            Self::Workspace => locale.workspace_title().into(),
        }
    }

    pub fn lesson(self, locale: Locale) -> Lesson {
        let title = self.title(locale);
        match self {
            Self::Places => Lesson {
                title,
                what: locale.places_what().into(),
                notes: vec![locale.places_note_1().into(), locale.places_note_2().into()],
                click: locale.places_click().into(),
                attempt: locale.places_try().into(),
                without: None,
            },
            Self::Delivery => Lesson {
                title,
                what: locale.delivery_what().into(),
                notes: vec![
                    locale.delivery_note_1().into(),
                    locale.delivery_note_2().into(),
                    locale.delivery_note_3().into(),
                ],
                click: locale.delivery_click().into(),
                attempt: locale.delivery_try().into(),
                without: Some(locale.delivery_without()),
            },
            Self::Details => Lesson {
                title,
                what: locale.details_what().into(),
                notes: vec![
                    locale.details_note_1().into(),
                    locale.details_note_2().into(),
                    locale.details_note_3().into(),
                ],
                click: locale.details_click().into(),
                attempt: locale.details_try().into(),
                without: None,
            },
            Self::ViewAs => Lesson {
                title,
                what: locale.view_what().into(),
                notes: vec![locale.view_note_1().into(), locale.view_note_2().into()],
                click: locale.view_click().into(),
                attempt: locale.view_try().into(),
                without: None,
            },
            Self::Surfaces => Lesson {
                title,
                what: locale.surfaces_what().into(),
                notes: vec![
                    locale.surfaces_note_1().into(),
                    locale.surfaces_note_2().into(),
                    locale.surfaces_note_3().into(),
                ],
                click: locale.surfaces_click().into(),
                attempt: locale.surfaces_try().into(),
                without: Some(locale.surfaces_without()),
            },
            Self::Patches => Lesson {
                title,
                what: locale.patches_what().into(),
                notes: vec![
                    locale.patches_note_1().into(),
                    locale.patches_note_2().into(),
                    locale.patches_note_3().into(),
                    locale.patches_note_4().into(),
                ],
                click: locale.patches_click().into(),
                attempt: locale.patches_try().into(),
                without: None,
            },
            Self::Policies => Lesson {
                title,
                what: locale.policies_what().into(),
                notes: vec![
                    locale.policies_note_1().into(),
                    locale.policies_note_2().into(),
                ],
                click: locale.policies_click().into(),
                attempt: locale.policies_try().into(),
                without: Some(locale.policies_without()),
            },
            Self::Reasons => Lesson {
                title,
                what: locale.reasons_what().into(),
                notes: vec![
                    locale.reasons_note_1().into(),
                    locale.reasons_note_2().into(),
                    locale.reasons_note_3().into(),
                ],
                click: locale.reasons_click().into(),
                attempt: locale.reasons_try().into(),
                without: None,
            },
            Self::Projects => Lesson {
                title,
                what: locale.projects_what().into(),
                notes: vec![
                    locale.projects_note_1().into(),
                    locale.projects_note_2().into(),
                    locale.projects_note_3().into(),
                ],
                click: locale.projects_click().into(),
                attempt: locale.projects_try().into(),
                without: Some(locale.projects_without()),
            },
            Self::Tabs => Lesson {
                title,
                what: locale.tabs_what().into(),
                notes: vec![
                    locale.tabs_note_1().into(),
                    locale.tabs_note_2().into(),
                    locale.tabs_note_3().into(),
                    locale.tabs_note_4().into(),
                    locale.tabs_note_5().into(),
                ],
                click: locale.tabs_click().into(),
                attempt: locale.tabs_try().into(),
                without: None,
            },
            Self::Search => Lesson {
                title,
                what: locale.search_what().into(),
                notes: vec![locale.search_note_1().into(), locale.search_note_2().into()],
                click: locale.search_click().into(),
                attempt: locale.search_try().into(),
                without: None,
            },
            Self::Workspace => Lesson {
                title,
                what: locale.workspace_what().into(),
                notes: vec![
                    locale.workspace_note_1().into(),
                    locale.workspace_note_2().into(),
                    locale.workspace_note_3().into(),
                ],
                click: locale.workspace_click().into(),
                attempt: locale.workspace_try().into(),
                without: None,
            },
        }
    }
}
