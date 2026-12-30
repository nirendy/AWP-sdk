use crate::tr_tutorial;
use egui::{Key, KeyboardShortcut, LayerId, Modifiers, Rect};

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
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

pub(crate) struct Keys {
    pub caps: &'static [KeyboardShortcut],
    pub label: &'static str,
    pub is_range: bool,
}

pub(crate) struct Lesson {
    pub title: &'static str,
    pub what: &'static str,
    pub notes: &'static [&'static str],
    pub click: &'static str,
    pub keys: &'static [Keys],
    pub attempt: &'static str,
    pub without: Option<&'static str>,
}

const NONE: Modifiers = Modifiers::NONE;
const SHIFT: Modifiers = Modifiers::SHIFT;
const COMMAND: Modifiers = Modifiers::COMMAND;
const BOTH: Modifiers = COMMAND.plus(SHIFT);

const fn cap(modifiers: Modifiers, key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(modifiers, key)
}

const fn keys(caps: &'static [KeyboardShortcut], label: &'static str) -> Keys {
    let is_range = false;
    Keys {
        caps,
        label,
        is_range,
    }
}

const ARROWS: &[KeyboardShortcut] = &[cap(NONE, Key::ArrowUp), cap(NONE, Key::ArrowDown)];
const SPACE: &[KeyboardShortcut] = &[cap(NONE, Key::Space)];
const ENTER: &[KeyboardShortcut] = &[cap(NONE, Key::Enter)];

const PLACES: Lesson = Lesson {
    title: tr_tutorial!(places_title),
    what: tr_tutorial!(places_what),
    notes: &[tr_tutorial!(places_note_1), tr_tutorial!(places_note_2)],
    click: tr_tutorial!(places_click),
    keys: &[
        Keys {
            caps: &[cap(COMMAND, Key::Num1), cap(COMMAND, Key::Num6)],
            label: tr_tutorial!(key_places),
            is_range: true,
        },
        keys(&[cap(COMMAND, Key::B)], tr_tutorial!(key_sidebar)),
    ],
    attempt: tr_tutorial!(places_try),
    without: None,
};

const DELIVERY: Lesson = Lesson {
    title: tr_tutorial!(delivery_title),
    what: tr_tutorial!(delivery_what),
    notes: &[
        tr_tutorial!(delivery_note_1),
        tr_tutorial!(delivery_note_2),
        tr_tutorial!(delivery_note_3),
    ],
    click: tr_tutorial!(delivery_click),
    keys: &[
        keys(ARROWS, tr_tutorial!(key_move)),
        keys(&[cap(NONE, Key::F8)], tr_tutorial!(key_difference)),
    ],
    attempt: tr_tutorial!(delivery_try),
    without: Some(tr_tutorial!(delivery_without)),
};

const DETAILS: Lesson = Lesson {
    title: tr_tutorial!(details_title),
    what: tr_tutorial!(details_what),
    notes: &[
        tr_tutorial!(details_note_1),
        tr_tutorial!(details_note_2),
        tr_tutorial!(details_note_3),
    ],
    click: tr_tutorial!(details_click),
    keys: &[
        keys(SPACE, tr_tutorial!(key_peek)),
        keys(ENTER, tr_tutorial!(key_source)),
        keys(&[cap(COMMAND, Key::I)], tr_tutorial!(key_details)),
    ],
    attempt: tr_tutorial!(details_try),
    without: None,
};

const VIEW_AS: Lesson = Lesson {
    title: tr_tutorial!(view_title),
    what: tr_tutorial!(view_what),
    notes: &[tr_tutorial!(view_note_1), tr_tutorial!(view_note_2)],
    click: tr_tutorial!(view_click),
    keys: &[
        keys(&[cap(BOTH, Key::L)], tr_tutorial!(key_view)),
        keys(&[cap(COMMAND, Key::Enter)], tr_tutorial!(key_add)),
    ],
    attempt: tr_tutorial!(view_try),
    without: None,
};

const SURFACES: Lesson = Lesson {
    title: tr_tutorial!(surfaces_title),
    what: tr_tutorial!(surfaces_what),
    notes: &[
        tr_tutorial!(surfaces_note_1),
        tr_tutorial!(surfaces_note_2),
        tr_tutorial!(surfaces_note_3),
    ],
    click: tr_tutorial!(surfaces_click),
    keys: &[
        keys(&[cap(COMMAND, Key::Num2)], tr_tutorial!(key_instructions)),
        keys(ARROWS, tr_tutorial!(key_move)),
        keys(SPACE, tr_tutorial!(key_peek)),
    ],
    attempt: tr_tutorial!(surfaces_try),
    without: Some(tr_tutorial!(surfaces_without)),
};

const PATCHES: Lesson = Lesson {
    title: tr_tutorial!(patches_title),
    what: tr_tutorial!(patches_what),
    notes: &[
        tr_tutorial!(patches_note_1),
        tr_tutorial!(patches_note_2),
        tr_tutorial!(patches_note_3),
        tr_tutorial!(patches_note_4),
    ],
    click: tr_tutorial!(patches_click),
    keys: &[
        keys(&[cap(COMMAND, Key::Num2)], tr_tutorial!(key_instructions)),
        keys(ARROWS, tr_tutorial!(key_move_sidebar)),
        keys(ENTER, tr_tutorial!(key_open_row)),
    ],
    attempt: tr_tutorial!(patches_try),
    without: None,
};

const POLICIES: Lesson = Lesson {
    title: tr_tutorial!(policies_title),
    what: tr_tutorial!(policies_what),
    notes: &[tr_tutorial!(policies_note_1), tr_tutorial!(policies_note_2)],
    click: tr_tutorial!(policies_click),
    keys: &[
        keys(&[cap(COMMAND, Key::Num2)], tr_tutorial!(key_instructions)),
        keys(ARROWS, tr_tutorial!(key_move_sidebar)),
        keys(ENTER, tr_tutorial!(key_open_row)),
    ],
    attempt: tr_tutorial!(policies_try),
    without: Some(tr_tutorial!(policies_without)),
};

const REASONS: Lesson = Lesson {
    title: tr_tutorial!(reasons_title),
    what: tr_tutorial!(reasons_what),
    notes: &[
        tr_tutorial!(reasons_note_1),
        tr_tutorial!(reasons_note_2),
        tr_tutorial!(reasons_note_3),
    ],
    click: tr_tutorial!(reasons_click),
    keys: &[
        keys(&[cap(COMMAND, Key::Num3)], tr_tutorial!(key_reasons)),
        keys(&[cap(NONE, Key::F12)], tr_tutorial!(key_source)),
        keys(&[cap(SHIFT, Key::F12)], tr_tutorial!(key_uses)),
        keys(
            &[cap(Modifiers::ALT, Key::F12)],
            tr_tutorial!(key_peek_uses),
        ),
    ],
    attempt: tr_tutorial!(reasons_try),
    without: None,
};

const PROJECTS: Lesson = Lesson {
    title: tr_tutorial!(projects_title),
    what: tr_tutorial!(projects_what),
    notes: &[
        tr_tutorial!(projects_note_1),
        tr_tutorial!(projects_note_2),
        tr_tutorial!(projects_note_3),
    ],
    click: tr_tutorial!(projects_click),
    keys: &[
        keys(&[cap(COMMAND, Key::Num4)], tr_tutorial!(key_projects)),
        keys(ARROWS, tr_tutorial!(key_move)),
        keys(SPACE, tr_tutorial!(key_peek)),
        keys(ENTER, tr_tutorial!(key_open)),
    ],
    attempt: tr_tutorial!(projects_try),
    without: Some(tr_tutorial!(projects_without)),
};

const TABS: Lesson = Lesson {
    title: tr_tutorial!(tabs_title),
    what: tr_tutorial!(tabs_what),
    notes: &[
        tr_tutorial!(tabs_note_1),
        tr_tutorial!(tabs_note_2),
        tr_tutorial!(tabs_note_3),
        tr_tutorial!(tabs_note_4),
        tr_tutorial!(tabs_note_5),
    ],
    click: tr_tutorial!(tabs_click),
    keys: &[
        keys(&[cap(COMMAND, Key::Backslash)], tr_tutorial!(key_compare)),
        keys(
            &[cap(Modifiers::CTRL, Key::Tab)],
            tr_tutorial!(key_next_tab),
        ),
        keys(&[cap(COMMAND, Key::W)], tr_tutorial!(key_close_tab)),
        keys(&[cap(BOTH, Key::T)], tr_tutorial!(key_reopen)),
        keys(
            &[
                cap(COMMAND, Key::OpenBracket),
                cap(COMMAND, Key::CloseBracket),
            ],
            tr_tutorial!(key_travel),
        ),
        keys(&[cap(NONE, Key::F6)], tr_tutorial!(key_pane)),
        keys(&[cap(COMMAND, Key::E)], tr_tutorial!(key_mode)),
        keys(&[cap(COMMAND, Key::S)], tr_tutorial!(key_save)),
        keys(&[cap(BOTH, Key::S)], tr_tutorial!(key_save_all)),
    ],
    attempt: tr_tutorial!(tabs_try),
    without: None,
};

const SEARCH: Lesson = Lesson {
    title: tr_tutorial!(search_title),
    what: tr_tutorial!(search_what),
    notes: &[tr_tutorial!(search_note_1), tr_tutorial!(search_note_2)],
    click: tr_tutorial!(search_click),
    keys: &[
        keys(
            &[cap(COMMAND, Key::P), cap(COMMAND, Key::K)],
            tr_tutorial!(key_palette),
        ),
        keys(&[cap(BOTH, Key::F)], tr_tutorial!(key_search)),
    ],
    attempt: tr_tutorial!(search_try),
    without: None,
};

const WORKSPACE: Lesson = Lesson {
    title: tr_tutorial!(workspace_title),
    what: tr_tutorial!(workspace_what),
    notes: &[
        tr_tutorial!(workspace_note_1),
        tr_tutorial!(workspace_note_2),
        tr_tutorial!(workspace_note_3),
    ],
    click: tr_tutorial!(workspace_click),
    keys: &[
        keys(&[cap(COMMAND, Key::Num5)], tr_tutorial!(key_findings)),
        keys(&[cap(COMMAND, Key::Num6)], tr_tutorial!(key_changes)),
        keys(&[cap(COMMAND, Key::Comma)], tr_tutorial!(key_settings)),
        keys(&[cap(NONE, Key::F1)], tr_tutorial!(key_tour)),
    ],
    attempt: tr_tutorial!(workspace_try),
    without: None,
};

impl TutorialStep {
    pub const ALL: [Self; 12] = [
        Self::Places,
        Self::Delivery,
        Self::Details,
        Self::ViewAs,
        Self::Surfaces,
        Self::Patches,
        Self::Policies,
        Self::Reasons,
        Self::Projects,
        Self::Tabs,
        Self::Search,
        Self::Workspace,
    ];

    pub fn next(self) -> Option<Self> {
        Self::ALL.get(self as usize + 1).copied()
    }

    pub fn previous(self) -> Option<Self> {
        Self::ALL.get((self as usize).checked_sub(1)?).copied()
    }

    pub fn anchors(self) -> &'static [Anchor] {
        match self {
            Self::Places => &[Anchor::PlacesList],
            Self::Details => &[Anchor::InspectorPane],
            Self::ViewAs => &[Anchor::ViewAsBar],
            Self::Patches | Self::Policies => &[Anchor::WorkbenchMain, Anchor::SidebarTree],
            Self::Tabs => &[Anchor::TabStrip],
            Self::Search => &[Anchor::SearchButton, Anchor::MoreMenu],
            Self::Workspace => &[Anchor::WorkspaceButton, Anchor::StatusBar],
            Self::Delivery | Self::Surfaces | Self::Reasons | Self::Projects => {
                &[Anchor::WorkbenchMain]
            }
        }
    }

    pub fn title(self) -> &'static str {
        self.lesson().title
    }

    pub(crate) fn lesson(self) -> &'static Lesson {
        match self {
            Self::Places => &PLACES,
            Self::Delivery => &DELIVERY,
            Self::Details => &DETAILS,
            Self::ViewAs => &VIEW_AS,
            Self::Surfaces => &SURFACES,
            Self::Patches => &PATCHES,
            Self::Policies => &POLICIES,
            Self::Reasons => &REASONS,
            Self::Projects => &PROJECTS,
            Self::Tabs => &TABS,
            Self::Search => &SEARCH,
            Self::Workspace => &WORKSPACE,
        }
    }
}
