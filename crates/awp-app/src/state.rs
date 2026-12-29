use crate::session::{CompileProblem, Compiled, SaveProblem, Session};
use awp_core::{FileId, SymbolKind, WorkspaceSnapshot};
use awp_ui::{IconKind, ThemeKind, UiEvent, tr};
use awp_workspace::LoadOptions;
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, TryRecvError, channel},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Missing(PathBuf),
    NotDirectory(PathBuf),
    Unreadable(PathBuf),
    Failed(String),
}

impl Problem {
    pub fn text(&self) -> String {
        match self {
            Self::Missing(path) => format!(tr!(workspace_missing_fmt), path = path.display()),
            Self::NotDirectory(path) => format!(tr!(workspace_not_dir_fmt), path = path.display()),
            Self::Unreadable(path) => format!(tr!(workspace_io_fmt), path = path.display()),
            Self::Failed(detail) => format!(tr!(workspace_load_failed_fmt), detail = detail),
        }
    }
}

pub fn load(root: &Path) -> Result<WorkspaceSnapshot, Problem> {
    let metadata = fs::metadata(root).map_err(|error| match error.kind() {
        ErrorKind::NotFound => Problem::Missing(root.to_owned()),
        ErrorKind::NotADirectory => Problem::NotDirectory(root.to_owned()),
        _ => Problem::Unreadable(root.to_owned()),
    })?;
    if !metadata.is_dir() {
        return Err(Problem::NotDirectory(root.to_owned()));
    }
    awp_workspace::load_workspace(&LoadOptions {
        root: root.to_owned(),
        vault: None,
    })
    .map_err(|error| Problem::Failed(format!("{error:#}")))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leave {
    Open(PathBuf),
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Saved(Vec<FileId>),
    SaveFailed(String),
    Conflict(Vec<FileId>),
    Unsaved(Leave, Vec<FileId>),
    Compiled(Compiled),
    CompileBlocked(usize),
    CompileFailed(String),
    OpenFailed(Problem),
    SettingsFailed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Done,
    Question,
    Failure,
}

fn listed(files: &[FileId]) -> String {
    let names: Vec<_> = files.iter().map(FileId::as_str).collect();
    names.join(", ")
}

impl Notice {
    pub fn text(&self) -> String {
        match self {
            Self::Saved(files) => format!(tr!(saved_fmt), path = listed(files)),
            Self::SaveFailed(detail) => format!(tr!(save_failed_fmt), detail = detail),
            Self::Conflict(files) => format!(tr!(save_conflict_fmt), paths = listed(files)),
            Self::Unsaved(_, files) => format!(tr!(unsaved_files_fmt), paths = listed(files)),
            Self::Compiled(done) if !done.unsaved.is_empty() => format!(
                tr!(compiled_unsaved_fmt),
                count = done.skills,
                files = listed(&done.unsaved),
                path = done.directory.display()
            ),
            Self::Compiled(done) => format!(
                tr!(compiled_to_fmt),
                count = done.skills,
                path = done.directory.display()
            ),
            Self::CompileBlocked(count) => format!(tr!(compile_blocked_fmt), count = count),
            Self::CompileFailed(detail) => format!(tr!(compile_failed_fmt), detail = detail),
            Self::OpenFailed(problem) => problem.text(),
            Self::SettingsFailed(detail) => format!(tr!(settings_failed_fmt), detail = detail),
        }
    }

    pub fn tone(&self) -> Tone {
        match self {
            Self::Saved(_) | Self::Compiled(_) => Tone::Done,
            Self::Conflict(_) | Self::Unsaved(..) => Tone::Question,
            _ => Tone::Failure,
        }
    }

    pub fn confirmation(&self) -> Option<&'static str> {
        match self {
            Self::Conflict(_) => Some(tr!(overwrite)),
            Self::Unsaved(..) => Some(tr!(discard_changes)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Skills,
    Workflows,
    Tenets,
    Glossary,
    Guards,
    Loadouts,
    Overlays,
}

impl Section {
    pub const ALL: [Self; 7] = [
        Self::Skills,
        Self::Workflows,
        Self::Tenets,
        Self::Glossary,
        Self::Guards,
        Self::Loadouts,
        Self::Overlays,
    ];

    pub fn kinds(self) -> &'static [(SymbolKind, &'static str)] {
        match self {
            Self::Skills => &[(SymbolKind::Skill, tr!(skills))],
            Self::Workflows => &[(SymbolKind::Workflow, tr!(workflows))],
            Self::Tenets => &[
                (SymbolKind::Premise, tr!(premises)),
                (SymbolKind::Principle, tr!(principles)),
                (SymbolKind::Outcome, tr!(outcomes)),
                (SymbolKind::Bundle, tr!(bundles)),
            ],
            Self::Glossary => &[(SymbolKind::Term, tr!(glossary))],
            Self::Guards => &[(SymbolKind::Guard, tr!(guards))],
            Self::Loadouts => &[
                (SymbolKind::Loadout, tr!(loadouts)),
                (SymbolKind::Profile, tr!(profiles)),
            ],
            Self::Overlays => &[(SymbolKind::Overlay, tr!(overlays))],
        }
    }

    pub fn holding(kind: SymbolKind) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|section| section.kinds().iter().any(|(owned, _)| *owned == kind))
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Tenets => tr!(tenets),
            Self::Loadouts => tr!(loadouts_profiles),
            _ => self.kinds()[0].1,
        }
    }

    pub fn icon(self) -> IconKind {
        match self {
            Self::Tenets => IconKind::Lineage,
            _ => IconKind::for_symbol(self.kinds()[0].0),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CenterTab {
    #[default]
    Visual,
    Split,
    Source,
    Compiled,
}

impl CenterTab {
    pub const ALL: [Self; 4] = [Self::Visual, Self::Split, Self::Source, Self::Compiled];

    pub fn title(self) -> &'static str {
        match self {
            Self::Visual => tr!(mode_visual),
            Self::Split => tr!(mode_split),
            Self::Source => tr!(mode_source),
            Self::Compiled => tr!(mode_compiled),
        }
    }

    pub fn icon(self) -> IconKind {
        match self {
            Self::Visual => IconKind::Lineage,
            Self::Split => IconKind::Split,
            Self::Source => IconKind::Code,
            Self::Compiled => IconKind::Document,
        }
    }

    fn shows_source(self) -> bool {
        matches!(self, Self::Split | Self::Source)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DockTab {
    #[default]
    Problems,
    References,
    WhatIf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Open(PathBuf),
    Save,
    SaveAll,
    Compile,
    Theme(ThemeKind),
    Palette,
    ShowDock(DockTab),
    ClearSelection,
    Confirm,
    Dismiss,
    Ui(UiEvent),
}

struct Opening {
    path: PathBuf,
    result: Receiver<Result<WorkspaceSnapshot, Problem>>,
}

#[derive(Default)]
pub struct Studio {
    pub session: Option<Session>,
    pub problem: Option<Problem>,
    pub path_input: String,
    pub notice: Option<Notice>,
    pub section: Section,
    pub tab: CenterTab,
    pub split_compiled: bool,
    pub dock: DockTab,
    pub dock_open: bool,
    pub closing: bool,
    opening: Option<Opening>,
}

impl Studio {
    pub fn unsaved(&self) -> Vec<FileId> {
        self.session.as_ref().map_or_else(Vec::new, |session| {
            session.dirty().iter().cloned().collect()
        })
    }

    pub fn opening(&self) -> Option<&Path> {
        self.opening.as_ref().map(|opening| opening.path.as_path())
    }

    pub fn request_open(&mut self, path: PathBuf, ctx: &egui::Context) {
        let unsaved = self.unsaved();
        if unsaved.is_empty() {
            self.open(path, ctx);
        } else {
            self.notice = Some(Notice::Unsaved(Leave::Open(path), unsaved));
        }
    }

    fn open(&mut self, path: PathBuf, ctx: &egui::Context) {
        let (sender, result) = channel();
        let ctx = ctx.clone();
        let root = path.clone();
        std::thread::spawn(move || {
            if sender.send(load(&root)).is_ok() {
                ctx.request_repaint();
            }
        });
        self.path_input = path.display().to_string();
        self.notice = None;
        self.opening = Some(Opening { path, result });
    }

    pub fn poll(&mut self) -> Option<PathBuf> {
        let opening = self.opening.as_ref()?;
        let result = match opening.result.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(Problem::Unreadable(opening.path.clone())),
        };
        self.opening = None;
        self.finish_opening(result)
    }

    pub fn finish_opening(
        &mut self,
        result: Result<WorkspaceSnapshot, Problem>,
    ) -> Option<PathBuf> {
        match result {
            Ok(snapshot) => {
                let root = snapshot.root_path.clone().unwrap_or_default();
                self.session = Some(Session::resuming(snapshot, self.session.take()));
                self.problem = None;
                self.path_input.clone_from(&root);
                Some(root.into())
            }
            Err(problem) => {
                if self.session.is_some() {
                    self.notice = Some(Notice::OpenFailed(problem));
                } else {
                    self.problem = Some(problem);
                }
                None
            }
        }
    }

    pub fn request_close(&mut self) -> bool {
        let unsaved = self.unsaved();
        if unsaved.is_empty() {
            self.closing = true;
        } else if !self.closing {
            self.notice = Some(Notice::Unsaved(Leave::Close, unsaved));
        }
        self.closing
    }

    pub fn confirm(&mut self, ctx: &egui::Context) {
        match self.notice.take() {
            Some(Notice::Conflict(files)) => self.save(files, true),
            Some(Notice::Unsaved(Leave::Open(path), _)) => self.open(path, ctx),
            Some(Notice::Unsaved(Leave::Close, _)) => self.closing = true,
            other => self.notice = other,
        }
    }

    pub fn save_active(&mut self) {
        let active = self
            .session
            .as_ref()
            .and_then(Session::active_source)
            .map(|source| source.id.clone());
        let files = self
            .unsaved()
            .into_iter()
            .filter(|id| Some(id) == active.as_ref())
            .collect();
        self.save(files, false);
    }

    pub fn save_all(&mut self) {
        self.save(self.unsaved(), false);
    }

    fn save(&mut self, files: Vec<FileId>, overwrite: bool) {
        let Some(session) = self.session.as_mut().filter(|_| !files.is_empty()) else {
            return;
        };
        self.notice = Some(match session.save(&files, overwrite) {
            Ok(()) => Notice::Saved(files),
            Err(SaveProblem::Conflict(files)) => Notice::Conflict(files),
            Err(SaveProblem::Failed(detail)) => Notice::SaveFailed(detail),
        });
    }

    pub fn compile(&mut self) {
        let Some(session) = &self.session else {
            return;
        };
        self.notice = Some(match session.compile() {
            Ok(compiled) => Notice::Compiled(compiled),
            Err(CompileProblem::Failed(detail)) => Notice::CompileFailed(detail),
            Err(CompileProblem::Blocked(errors)) => {
                self.dock = DockTab::Problems;
                self.dock_open = true;
                Notice::CompileBlocked(errors)
            }
        });
    }

    pub fn apply(&mut self, event: UiEvent) {
        let Some(session) = &mut self.session else {
            return;
        };
        match event {
            UiEvent::Select(id) => {
                self.section = Section::holding(id.kind()).unwrap_or(self.section);
                session.select(id);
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
        }
    }
}
