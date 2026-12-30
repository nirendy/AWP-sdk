use crate::{
    loading::{Loaded, Problem, load},
    scope::{Filter, ScopeFilter},
    session::{CompileProblem, Compiled, PendingProposal, SaveReport, Session},
    task::{Stopped, Task},
};
use awp_core::{DocumentKind, FileId, RuleDocument, Scope, SymbolKind};
use awp_ui::{
    IconKind, ImportAction, ImportState, PublishAction, PublishModalState, ThemeKind, UiEvent, tr,
    tr_remote, tr_views,
};
use std::path::{Path, PathBuf};

mod import;
mod remote;
mod scopes;
mod upstream;

use remote::{Preparing, Publishing, Syncing};
use upstream::Fetching;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leave {
    Open(PathBuf),
    Discard(FileId),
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
    SyncFailed(String),
    Diverged(Vec<FileId>),
    Detached(Vec<FileId>),
    PreviewFailed(String),
    PublishRunning,
    Imported(String, Vec<FileId>),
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
            Self::SyncFailed(detail) => format!(tr_remote!(sync_failed_fmt), detail = detail),
            Self::Diverged(files) => {
                format!(tr_remote!(sync_conflict_fmt), paths = listed(files))
            }
            Self::Detached(files) => {
                format!(tr_remote!(draft_detached_fmt), file = listed(files))
            }
            Self::PreviewFailed(detail) => {
                format!(tr_remote!(publish_preview_failed_fmt), detail = detail)
            }
            Self::PublishRunning => tr_remote!(publish_running).to_owned(),
            Self::Imported(name, files) => format!(
                tr_views!(import_staged_fmt),
                name = name,
                files = listed(files)
            ),
        }
    }

    pub fn tone(&self) -> Tone {
        match self {
            Self::Saved(_) | Self::Compiled(_) | Self::Imported(..) => Tone::Done,
            Self::Conflict(_)
            | Self::Unsaved(..)
            | Self::Diverged(_)
            | Self::Detached(_)
            | Self::PublishRunning => Tone::Question,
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
    Global,
    Projects,
    Advisers,
    #[default]
    Skills,
    Workflows,
    Tenets,
    Decisions,
    Glossary,
    Guards,
    Loadouts,
    Overlays,
}

impl Section {
    pub const ALL: [Self; 11] = [
        Self::Global,
        Self::Projects,
        Self::Advisers,
        Self::Loadouts,
        Self::Skills,
        Self::Workflows,
        Self::Tenets,
        Self::Decisions,
        Self::Glossary,
        Self::Guards,
        Self::Overlays,
    ];

    pub fn kinds(self) -> &'static [(SymbolKind, &'static str)] {
        match self {
            Self::Global => &[],
            Self::Projects => &[(SymbolKind::Project, tr_remote!(scope_projects))],
            Self::Advisers => &[(SymbolKind::Adviser, tr_remote!(scope_advisers))],
            Self::Skills => &[(SymbolKind::Skill, tr!(skills))],
            Self::Workflows => &[(SymbolKind::Workflow, tr!(workflows))],
            Self::Tenets => &[
                (SymbolKind::Vision, tr_views!(visions)),
                (SymbolKind::Premise, tr!(premises)),
                (SymbolKind::Principle, tr!(principles)),
                (SymbolKind::Outcome, tr!(outcomes)),
                (SymbolKind::Bundle, tr!(bundles)),
            ],
            Self::Decisions => &[(SymbolKind::Decision, tr_views!(decisions))],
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

    pub fn owning(scope: &Scope) -> Option<Self> {
        match scope {
            Scope::Workspace => None,
            Scope::Global => Some(Self::Global),
            Scope::Project(_) => Some(Self::Projects),
            Scope::Adviser(_) => Some(Self::Advisers),
            Scope::Loadout(_) => Some(Self::Loadouts),
        }
    }

    pub fn is_scope(self) -> bool {
        matches!(self, Self::Global | Self::Projects | Self::Advisers)
    }

    pub fn lists(self, document: &RuleDocument) -> bool {
        match self {
            Self::Global => document.scope == Scope::Global,
            Self::Workflows => matches!(
                document.kind,
                DocumentKind::WorkflowDoc | DocumentKind::WorkflowGraphSource
            ),
            Self::Guards => document.kind == DocumentKind::Budget,
            Self::Overlays => matches!(
                document.kind,
                DocumentKind::PatchSeries
                    | DocumentKind::PatchDiff
                    | DocumentKind::PatchReadme
                    | DocumentKind::Verification
                    | DocumentKind::AddOnContract
                    | DocumentKind::AddOnInteractions
                    | DocumentKind::SkillCoverage
                    | DocumentKind::RetiredSkills
            ),
            _ => false,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Global => tr_remote!(global_items),
            Self::Tenets => tr!(tenets),
            Self::Loadouts => tr!(loadouts_profiles),
            _ => self.kinds()[0].1,
        }
    }

    pub fn icon(self) -> IconKind {
        match self {
            Self::Global => IconKind::Globe,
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
    Refresh,
    Scope(ScopeFilter),
    Filter(Filter),
    Import(ImportAction),
    Publish(PublishAction),
    DropProposal(PendingProposal),
    AskDiscard(FileId),
    Ui(UiEvent),
}

struct Opening {
    path: PathBuf,
    task: Task<Result<Loaded, Problem>>,
}

#[derive(Default)]
pub struct Studio {
    pub session: Option<Session>,
    pub problem: Option<Problem>,
    pub path_input: String,
    pub notice: Option<Notice>,
    pub section: Section,
    pub filter: Filter,
    pub picker: String,
    pub import: ImportState,
    pub publish: PublishModalState,
    pub tab: CenterTab,
    pub split_compiled: bool,
    pub dock: DockTab,
    pub dock_open: bool,
    pub closing: bool,
    opening: Option<Opening>,
    syncing: Option<Syncing>,
    preparing: Option<Preparing>,
    publishing: Option<Publishing>,
    fetching: Vec<Fetching>,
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
        let root = path.clone();
        let task = Task::spawn(ctx, move || load(&root));
        self.path_input = path.display().to_string();
        self.notice = None;
        self.opening = Some(Opening { path, task });
    }

    pub fn poll(&mut self, ctx: &egui::Context) -> Option<PathBuf> {
        if let Some(session) = &mut self.session {
            session.poll_analysis(ctx);
        }
        self.poll_upstream();
        self.poll_preview();
        self.poll_publish(ctx);
        self.poll_sync(ctx);
        let opening = self
            .opening
            .as_ref()
            .filter(|_| self.publishing.is_none())?;
        let result = opening.task.poll()?;
        let result = result
            .unwrap_or_else(|Stopped| Err(Problem::Failed(tr_remote!(worker_stopped).to_owned())));
        self.opening = None;
        let opened = self.finish_opening(result);
        if opened.is_some() {
            self.refresh(ctx);
        }
        opened
    }

    pub fn finish_opening(&mut self, result: Result<Loaded, Problem>) -> Option<PathBuf> {
        match result {
            Ok(loaded) => {
                let location = loaded.location.clone();
                let is_new = self
                    .session
                    .as_ref()
                    .is_none_or(|session| session.location() != location);
                self.session = Some(Session::resuming(loaded, self.session.take()));
                self.problem = None;
                self.syncing = None;
                self.preparing = None;
                self.publish = PublishModalState::default();
                self.path_input = location.display().to_string();
                if is_new {
                    self.filter = Filter::default();
                    self.land();
                }
                Some(location)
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

    fn land(&mut self) {
        let snapshot = self.session.as_ref().map(|session| &session.snapshot);
        if snapshot.is_some_and(|all| !all.projects.is_empty()) {
            self.section = Section::Projects;
        } else if self.section.is_scope() {
            self.section = Section::default();
        }
    }

    pub fn request_close(&mut self) -> bool {
        if self.publishing.is_some() && self.notice != Some(Notice::PublishRunning) {
            self.notice = Some(Notice::PublishRunning);
            return false;
        }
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
            Some(Notice::Unsaved(Leave::Discard(file), _)) => self.discard(&file, ctx),
            Some(Notice::Unsaved(Leave::Close, _)) => self.closing = true,
            other => self.notice = other,
        }
    }

    pub fn save_active(&mut self, ctx: &egui::Context) {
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
        self.store(files, ctx);
    }

    pub fn save_all(&mut self, ctx: &egui::Context) {
        self.store(self.unsaved(), ctx);
    }

    fn store(&mut self, files: Vec<FileId>, ctx: &egui::Context) {
        let Some(session) = &self.session else {
            return;
        };
        let is_remote = |id: &FileId| {
            let source = session.snapshot.file(id);
            source.is_some_and(|file| !file.origin.is_local())
        };
        let (remote, local): (Vec<_>, Vec<_>) = files.into_iter().partition(is_remote);
        self.save(local, false);
        self.preview(&remote, ctx);
    }

    fn save(&mut self, files: Vec<FileId>, overwrite: bool) {
        let Some(session) = self.session.as_mut().filter(|_| !files.is_empty()) else {
            return;
        };
        let SaveReport {
            saved,
            conflicts,
            failure,
        } = session.save(&files, overwrite);
        if let Some(syncing) = self.syncing.as_mut().filter(|_| !saved.is_empty()) {
            syncing.is_stale = true;
        }
        self.notice = Some(match failure {
            _ if !conflicts.is_empty() => Notice::Conflict(conflicts),
            Some(detail) => Notice::SaveFailed(detail),
            None => Notice::Saved(saved),
        });
    }

    pub fn compile(&mut self) {
        let Some(session) = &mut self.session else {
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
                let symbol = session.snapshot.symbol(&id);
                let is_listed = symbol
                    .is_some_and(|symbol| Section::owning(&symbol.scope) == Some(self.section));
                if !is_listed {
                    self.section = Section::holding(id.kind()).unwrap_or(self.section);
                }
                if let Some(symbol) = symbol.filter(|item| !self.filter.holds_symbol(item)) {
                    self.filter.include(&symbol.scope);
                }
                session.select(id);
            }
            UiEvent::OpenDocument(id) => {
                let Some(document) = session.snapshot.document(&id) else {
                    return;
                };
                if !self.section.lists(document) {
                    self.section = Section::owning(&document.scope).unwrap_or(self.section);
                }
                self.filter.include(&document.scope);
                if self.tab == CenterTab::Compiled {
                    self.tab = CenterTab::Visual;
                }
                session.open_document(id);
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
                self.filter = Filter::only(scope);
                self.section = Section::holding(kind).unwrap_or(self.section);
                self.tab = CenterTab::Visual;
                session.clear_selection();
            }
            UiEvent::OpenScope(scope) => self.open_scope(scope),
            UiEvent::BeginImport => self.import.open = true,
        }
    }
}
