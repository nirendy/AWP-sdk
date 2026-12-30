use super::StudioApp;
use crate::place::Section;
use crate::session_store::{SessionPage, SessionStore, WorkspaceSession};
use crate::state::{Notice, Studio};
use crate::tabs::Page;
use awp_ui::Personal;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const PAUSE: Duration = Duration::from_millis(500);
const OPENED: &str = "+";

#[derive(Default)]
pub struct Memory {
    workspace: PathBuf,
    store: Option<SessionStore>,
    saved: WorkspaceSession,
    waiting: Option<WorkspaceSession>,
    pending: Option<WorkspaceSession>,
    due: Option<Instant>,
    is_broken: bool,
}

fn folds(studio: &Studio) -> BTreeSet<String> {
    let folders = studio.session.iter().flat_map(|session| &session.folders);
    let keys = folders.map(|(key, is_open)| match is_open {
        true => [OPENED, key].join(""),
        false => key.clone(),
    });
    keys.collect()
}

fn stored(page: &Page) -> SessionPage {
    match page {
        Page::Target(target) => SessionPage::Target(target.clone()),
        Page::Section(section) => SessionPage::Section {
            section: section.slug().to_owned(),
        },
    }
}

fn recalled(page: SessionPage) -> Option<Page> {
    match page {
        SessionPage::Target(target) => Some(Page::Target(target)),
        SessionPage::Section { section } => Section::named(&section).map(Page::Section),
    }
}

fn current(studio: &Studio, keeps_tabs: bool) -> WorkspaceSession {
    let personal = &studio.personal;
    let mut session = WorkspaceSession {
        pinned_projects: personal.pinned.clone(),
        collections: personal.collections.clone(),
        saved_views: personal.views.clone(),
        ..WorkspaceSession::default()
    };
    if !keeps_tabs {
        return session;
    }
    let tabs = &studio.tabs;
    for (place, tab) in tabs.all.iter().enumerate() {
        if tab.id == tabs.active {
            session.active_tab = Some(place);
        } else if tabs.beside == Some(tab.id) {
            session.split_tab = Some(place);
        }
        if !tab.is_kept {
            session.preview_tabs.insert(place);
        }
        session.open_tabs.push(stored(&tab.page));
    }
    session.split_ratio = tabs.ratio;
    session.folded_keys = folds(studio);
    session
}

impl Memory {
    pub fn path(&self) -> Option<PathBuf> {
        let store = self.store.as_ref().filter(|_| !self.is_broken);
        store.map(|store| store.path.clone())
    }
}

impl StudioApp {
    pub(super) fn recall(&mut self, workspace: &Path) {
        if self.memory.workspace == workspace {
            return;
        }
        self.flush();
        self.memory = Memory {
            workspace: workspace.to_owned(),
            ..Memory::default()
        };
        let directory = self.settings_path.as_deref().and_then(Path::parent);
        let Some(directory) = directory else {
            return;
        };
        let mut store = match SessionStore::new(directory, workspace) {
            Ok(store) => store,
            Err(error) => return self.forget(format!("{error:#}")),
        };
        let loaded = store.load();
        self.memory.store = Some(store);
        let session = match loaded {
            Ok(session) => session,
            Err(error) => return self.forget(format!("{error:#}")),
        };
        self.studio.personal = Personal {
            pinned: session.pinned_projects.clone(),
            collections: session.collections.clone(),
            views: session.saved_views.clone(),
        };
        self.memory.saved = session.clone();
        if self.settings.preferences.restore_session {
            self.memory.waiting = Some(session);
        }
    }

    fn forget(&mut self, detail: String) {
        self.memory.is_broken = true;
        self.studio.notice = Some(Notice::SessionFailed(detail));
    }

    pub(super) fn restore_session(&mut self) {
        let session = self.studio.session.as_mut();
        let Some(session) = session.filter(|session| !session.snapshot.files.is_empty()) else {
            return;
        };
        let Some(waiting) = self.memory.waiting.take() else {
            return;
        };
        for key in waiting.folded_keys {
            let (key, is_open) = match key.strip_prefix(OPENED) {
                Some(key) => (key.to_owned(), true),
                None => (key, false),
            };
            session.folders.insert(key, is_open);
        }
        let places = (waiting.active_tab, waiting.split_tab, waiting.split_ratio);
        let previews = waiting.preview_tabs;
        let tabs = waiting.open_tabs.into_iter().enumerate();
        let tabs = tabs.map(|(place, page)| (recalled(page), !previews.contains(&place)));
        self.studio.restore_tabs(tabs.collect(), places);
    }

    pub(super) fn remember(&mut self, ctx: &egui::Context, is_last: bool) {
        let memory = &mut self.memory;
        let is_ready = self.studio.session.is_some() && !memory.is_broken;
        if memory.store.is_none() || !is_ready {
            return;
        }
        let keeps_tabs = self.settings.preferences.restore_session;
        let mut session = current(&self.studio, keeps_tabs);
        if let Some(waiting) = &memory.waiting {
            session.open_tabs.clone_from(&waiting.open_tabs);
            session.preview_tabs.clone_from(&waiting.preview_tabs);
            session.active_tab = waiting.active_tab;
            session.split_tab = waiting.split_tab;
            session.split_ratio = waiting.split_ratio;
            session.folded_keys.clone_from(&waiting.folded_keys);
        }
        if session == memory.saved {
            memory.due = None;
            memory.pending = None;
            return;
        }
        memory.pending = Some(session);
        let due = *memory.due.get_or_insert_with(|| Instant::now() + PAUSE);
        let left = due.saturating_duration_since(Instant::now());
        if !is_last && !left.is_zero() {
            ctx.request_repaint_after(left);
            return;
        }
        self.flush();
    }

    fn flush(&mut self) {
        let memory = &mut self.memory;
        memory.due = None;
        let Some(session) = memory.pending.take() else {
            return;
        };
        let Some(store) = memory.store.as_mut().filter(|_| !memory.is_broken) else {
            return;
        };
        match store.save(&session) {
            Ok(()) => memory.saved = session,
            Err(error) => self.forget(format!("{error:#}")),
        }
    }
}
