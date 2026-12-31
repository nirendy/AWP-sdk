use crate::{tr, tr_delivery, tr_remote, tr_studio, tr_tutorial, tr_views};
use egui::{KeyboardShortcut, LayerId, Rect};
use std::borrow::Cow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    WorkspaceButton,
    ViewAsBar,
    SearchButton,
    MoreMenu,
    SidebarToggle,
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
    pub fn title(self) -> Cow<'static, str> {
        match self {
            Self::Places => tr_tutorial!(places_title).into(),
            Self::Delivery => tr_tutorial!(delivery_title).into(),
            Self::Details => tr_tutorial!(details_title).into(),
            Self::ViewAs => {
                format!(tr_tutorial!(view_title_fmt), view = tr_delivery!(view_as)).into()
            }
            Self::Surfaces => tr_tutorial!(surfaces_title).into(),
            Self::Patches => tr_tutorial!(patches_title).into(),
            Self::Policies => tr_tutorial!(policies_title).into(),
            Self::Reasons => tr_tutorial!(reasons_title).into(),
            Self::Projects => tr_tutorial!(projects_title).into(),
            Self::Tabs => tr_tutorial!(tabs_title).into(),
            Self::Search => tr_tutorial!(search_title).into(),
            Self::Workspace => tr_tutorial!(workspace_title).into(),
        }
    }

    pub fn lesson(self) -> Lesson {
        let title = self.title();
        match self {
            Self::Places => Lesson {
                title,
                what: tr_tutorial!(places_what).into(),
                notes: vec![
                    tr_tutorial!(places_note_1).into(),
                    tr_tutorial!(places_note_2).into(),
                ],
                click: tr_tutorial!(places_click).into(),
                attempt: tr_tutorial!(places_try).into(),
                without: None,
            },
            Self::Delivery => Lesson {
                title,
                what: tr_tutorial!(delivery_what).into(),
                notes: vec![
                    tr_tutorial!(delivery_note_1).into(),
                    tr_tutorial!(delivery_note_2).into(),
                    tr_tutorial!(delivery_note_3).into(),
                ],
                click: tr_tutorial!(delivery_click).into(),
                attempt: tr_tutorial!(delivery_try).into(),
                without: Some(tr_tutorial!(delivery_without)),
            },
            Self::Details => Lesson {
                title,
                what: tr_tutorial!(details_what).into(),
                notes: vec![
                    tr_tutorial!(details_note_1).into(),
                    tr_tutorial!(details_note_2).into(),
                    tr_tutorial!(details_note_3).into(),
                ],
                click: format!(
                    tr_tutorial!(details_click_fmt),
                    menu = tr_delivery!(more_actions)
                )
                .into(),
                attempt: tr_tutorial!(details_try).into(),
                without: None,
            },
            Self::ViewAs => Lesson {
                title,
                what: format!(tr_tutorial!(view_what_fmt), view = tr_delivery!(view_as)).into(),
                notes: vec![
                    format!(
                        tr_tutorial!(view_note_1_fmt),
                        receives = tr_delivery!(receives),
                        owns = tr_delivery!(owns)
                    )
                    .into(),
                    tr_tutorial!(view_note_2).into(),
                ],
                click: format!(tr_tutorial!(view_click_fmt), view = tr_delivery!(view_as)).into(),
                attempt: format!(tr_tutorial!(view_try_fmt), view = tr_delivery!(view_as)).into(),
                without: None,
            },
            Self::Surfaces => Lesson {
                title,
                what: tr_tutorial!(surfaces_what).into(),
                notes: vec![
                    tr_tutorial!(surfaces_note_1).into(),
                    tr_tutorial!(surfaces_note_2).into(),
                    tr_tutorial!(surfaces_note_3).into(),
                ],
                click: tr_tutorial!(surfaces_click).into(),
                attempt: tr_tutorial!(surfaces_try).into(),
                without: Some(tr_tutorial!(surfaces_without)),
            },
            Self::Patches => Lesson {
                title,
                what: tr_tutorial!(patches_what).into(),
                notes: vec![
                    tr_tutorial!(patches_note_1).into(),
                    tr_tutorial!(patches_note_2).into(),
                    tr_tutorial!(patches_note_3).into(),
                    format!(
                        tr_tutorial!(patches_note_4_fmt),
                        menu = tr_delivery!(more_actions),
                        import = tr_views!(import_skill)
                    )
                    .into(),
                ],
                click: tr_tutorial!(patches_click).into(),
                attempt: tr_tutorial!(patches_try).into(),
                without: None,
            },
            Self::Policies => Lesson {
                title,
                what: tr_tutorial!(policies_what).into(),
                notes: vec![
                    tr_tutorial!(policies_note_1).into(),
                    tr_tutorial!(policies_note_2).into(),
                ],
                click: tr_tutorial!(policies_click).into(),
                attempt: tr_tutorial!(policies_try).into(),
                without: Some(tr_tutorial!(policies_without)),
            },
            Self::Reasons => Lesson {
                title,
                what: tr_tutorial!(reasons_what).into(),
                notes: vec![
                    tr_tutorial!(reasons_note_1).into(),
                    tr_tutorial!(reasons_note_2).into(),
                    tr_tutorial!(reasons_note_3).into(),
                ],
                click: tr_tutorial!(reasons_click).into(),
                attempt: tr_tutorial!(reasons_try).into(),
                without: None,
            },
            Self::Projects => Lesson {
                title,
                what: tr_tutorial!(projects_what).into(),
                notes: vec![
                    tr_tutorial!(projects_note_1).into(),
                    tr_tutorial!(projects_note_2).into(),
                    tr_tutorial!(projects_note_3).into(),
                ],
                click: tr_tutorial!(projects_click).into(),
                attempt: tr_tutorial!(projects_try).into(),
                without: Some(tr_tutorial!(projects_without)),
            },
            Self::Tabs => Lesson {
                title,
                what: tr_tutorial!(tabs_what).into(),
                notes: vec![
                    tr_tutorial!(tabs_note_1).into(),
                    tr_tutorial!(tabs_note_2).into(),
                    tr_tutorial!(tabs_note_3).into(),
                    tr_tutorial!(tabs_note_4).into(),
                    format!(
                        tr_tutorial!(tabs_note_5_fmt),
                        save = tr!(save),
                        all = tr!(save_all),
                        publish = tr_remote!(publish)
                    )
                    .into(),
                ],
                click: tr_tutorial!(tabs_click).into(),
                attempt: tr_tutorial!(tabs_try).into(),
                without: None,
            },
            Self::Search => Lesson {
                title,
                what: tr_tutorial!(search_what).into(),
                notes: vec![
                    tr_tutorial!(search_note_1).into(),
                    tr_tutorial!(search_note_2).into(),
                ],
                click: tr_tutorial!(search_click).into(),
                attempt: tr_tutorial!(search_try).into(),
                without: None,
            },
            Self::Workspace => Lesson {
                title,
                what: tr_tutorial!(workspace_what).into(),
                notes: vec![
                    tr_tutorial!(workspace_note_1).into(),
                    tr_tutorial!(workspace_note_2).into(),
                    format!(
                        tr_tutorial!(workspace_note_3_fmt),
                        sources = tr_studio!(sources_page),
                        compile = tr!(compile),
                        menu = tr_delivery!(more_actions)
                    )
                    .into(),
                ],
                click: tr_tutorial!(workspace_click).into(),
                attempt: tr_tutorial!(workspace_try).into(),
                without: None,
            },
        }
    }
}
