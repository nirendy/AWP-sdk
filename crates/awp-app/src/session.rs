use crate::loading::Loaded;
use awp_core::{
    AnyEntityId, CompiledSkill, FileId, GroupTarget, LoadoutId, PremiseId, QuickFix, RemoteKind,
    RemoteSourceStatus, RuleDocument, Scope, SourceFile, Span, SymbolInfo, SymbolKind, SyncState,
    WorkspaceSnapshot,
};
use awp_remote::WorkspaceManifest;
use awp_ui::{
    DecisionState, DeliveryState, GlossaryState, GroupState, LineageState, OverlayState,
    OverviewState, ReasonsState, SearchState, SurfacesState, UpstreamBases, WorkflowState,
    tr_remote,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

mod delivery;
mod groups;
mod held;
mod insight;
mod live;
mod output;
mod proposal;
mod refresh;
mod ruling;

use delivery::Deliveries;
#[cfg(test)]
pub use delivery::delivery_findings;
pub use delivery::{Finding, FindingKind, harness_choices};
use groups::Groups;
pub use held::Held;
pub use insight::{Compared, Insights};
use live::Live;
pub use proposal::PendingProposal;
pub use refresh::Refreshed;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveReport {
    pub saved: Vec<FileId>,
    pub conflicts: Vec<FileId>,
    pub failure: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileProblem {
    Stale,
    Blocked(usize),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    pub skills: usize,
    pub directory: PathBuf,
    pub unsaved: Vec<FileId>,
}

#[derive(Debug, Clone, Default)]
pub struct Panes {
    pub glossary: GlossaryState,
    pub decisions: DecisionState,
    pub overlays: OverlayState,
    pub workflow: WorkflowState,
    pub global: OverviewState,
    pub loadouts: OverviewState,
    pub skills: OverviewState,
    pub advisers: OverviewState,
    pub projects: OverviewState,
    pub upstream: UpstreamBases,
    pub reasons: ReasonsState,
    pub surfaces: SurfacesState,
    pub search: SearchState,
    pub groups: BTreeMap<GroupTarget, GroupState>,
}

pub struct Session {
    pub snapshot: WorkspaceSnapshot,
    pub falsified: Option<PremiseId>,
    pub lineage: LineageState,
    pub panes: Panes,
    pub delivery: DeliveryState,
    pub folders: BTreeMap<String, bool>,
    pub scroll_to_line: Option<usize>,
    pub follow_selection: bool,
    pub compiled_loadout: Option<LoadoutId>,
    pub compared: Option<Compared>,
    location: PathBuf,
    manifest: Option<WorkspaceManifest>,
    manifest_text: Option<String>,
    session_id: u64,
    selected: Option<AnyEntityId>,
    document: Option<FileId>,
    active_file: Option<FileId>,
    saved: BTreeMap<FileId, String>,
    dirty: BTreeSet<FileId>,
    diverged: BTreeSet<FileId>,
    detached: BTreeSet<FileId>,
    upstream: BTreeMap<FileId, String>,
    proposals: Vec<PendingProposal>,
    live: Live,
    replaced: BTreeMap<FileId, usize>,
    deliveries: Deliveries,
    insights: Insights,
    groups: Groups,
    output: Option<String>,
    revision: u64,
}

impl Session {
    fn new(loaded: Loaded) -> Self {
        let Loaded {
            location,
            manifest,
            manifest_text,
            snapshot,
            insights,
        } = loaded;
        let mut session = Self {
            location,
            manifest,
            manifest_text,
            falsified: None,
            lineage: LineageState::default(),
            panes: Panes::default(),
            delivery: DeliveryState::default(),
            folders: BTreeMap::new(),
            scroll_to_line: None,
            follow_selection: false,
            compiled_loadout: None,
            session_id: 0,
            selected: None,
            document: None,
            active_file: snapshot.files.first().map(|file| file.id.clone()),
            saved: snapshot
                .files
                .iter()
                .map(|file| (file.id.clone(), file.content.clone()))
                .collect(),
            dirty: BTreeSet::new(),
            diverged: BTreeSet::new(),
            detached: BTreeSet::new(),
            upstream: BTreeMap::new(),
            proposals: Vec::new(),
            live: Live::default(),
            replaced: BTreeMap::new(),
            deliveries: Deliveries::default(),
            insights: Insights::default(),
            compared: None,
            groups: Groups::default(),
            output: None,
            revision: 0,
            snapshot,
        };
        session.keep_insights(insights);
        session
    }

    pub fn resuming(loaded: Loaded, previous: Option<Self>) -> Self {
        let mut session = Self::new(loaded);
        session.session_id = previous.as_ref().map_or(0, |old| old.session_id + 1);
        let Some(previous) = previous.filter(|old| old.location == session.location) else {
            return session;
        };
        session.document = previous
            .document
            .filter(|id| session.snapshot.document(id).is_some());
        session.selected = previous
            .selected
            .filter(|id| session.snapshot.symbol(id).is_some());
        session.falsified = previous
            .falsified
            .filter(|id| session.snapshot.premise(id).is_some());
        if let Some(file) = previous
            .active_file
            .filter(|id| session.snapshot.file(id).is_some())
        {
            session.active_file = Some(file);
        }
        session.lineage = previous.lineage;
        session.panes = previous.panes;
        session.folders = previous.folders;
        session.proposals = previous.proposals;
        session.delivery = previous.delivery;
        session.deliveries = previous.deliveries;
        session.output = previous.output;
        session.revision = previous.revision + 1;
        session.trust_insights();
        session
    }

    pub fn location(&self) -> &Path {
        &self.location
    }

    pub fn manifest(&self) -> Option<&WorkspaceManifest> {
        self.manifest.as_ref()
    }

    pub fn manifest_text(&self) -> Option<&str> {
        self.manifest_text.as_deref()
    }

    fn has_stale_manifest(&self) -> bool {
        self.manifest_text().is_some_and(|loaded| {
            fs::read(&self.location).map_or(true, |on_disk| on_disk != loaded.as_bytes())
        })
    }

    pub fn statuses(&self, syncing: bool) -> Vec<RemoteSourceStatus> {
        let mut statuses = self.snapshot.remote_sources.clone();
        for status in &mut statuses {
            if syncing && status.kind != RemoteKind::Local {
                status.state = SyncState::Syncing;
            }
        }
        statuses
    }

    pub fn document(&self) -> Option<&RuleDocument> {
        self.snapshot.document(self.document.as_ref()?)
    }

    pub fn open_scope(&self) -> Option<Scope> {
        if let Some(document) = self.document() {
            return Some(document.scope.clone());
        }
        let symbol = self.selected_symbol()?;
        Some(match &symbol.id {
            AnyEntityId::Loadout(id) => Scope::Loadout(id.clone()),
            _ => symbol.scope.clone(),
        })
    }

    pub fn selected(&self) -> Option<&AnyEntityId> {
        self.selected.as_ref()
    }

    pub fn selected_symbol(&self) -> Option<&SymbolInfo> {
        self.snapshot.symbol(self.selected.as_ref()?)
    }

    pub fn active_source(&self) -> Option<&SourceFile> {
        self.snapshot.file(self.active_file.as_ref()?)
    }

    pub fn editor_salt(&self, file: &FileId) -> String {
        let replaced = self.replaced.get(file).copied().unwrap_or_default();
        format!("awp-editor-{}-{replaced}-{file}", self.session_id)
    }

    pub fn dirty(&self) -> &BTreeSet<FileId> {
        &self.dirty
    }

    pub fn is_diverged(&self, file: &FileId) -> bool {
        self.diverged.contains(file)
    }

    pub fn is_detached(&self, file: &FileId) -> bool {
        self.detached.contains(file)
    }

    pub fn saved_text(&self, file: &FileId) -> &str {
        self.saved.get(file).map_or("", String::as_str)
    }

    pub fn open_document(&mut self, id: FileId) {
        if self.snapshot.document(&id).is_some() {
            self.clear_selection();
            self.active_file = Some(id.clone());
            self.scroll_to_line = None;
            self.document = Some(id);
            self.follow_selection = true;
            self.panes.overlays.opened = None;
        }
    }

    pub fn select(&mut self, id: AnyEntityId) {
        let symbol = self.snapshot.symbol(&id);
        if let Some(span) = symbol.and_then(|symbol| symbol.span.clone()) {
            self.reveal(&span);
        }
        let traced = matches!(id, AnyEntityId::Premise(_) | AnyEntityId::Outcome(_));
        self.lineage.focus(traced.then(|| id.clone()));
        self.panes.workflow.stage = None;
        self.close_harness();
        if self.selected.as_ref() != Some(&id) {
            self.delivery.restart();
        }
        self.selected = Some(id);
        self.document = None;
        self.follow_selection = true;
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
        self.document = None;
        self.close_harness();
        self.lineage.focus(None);
    }

    pub fn is_empty_handed(&self) -> bool {
        self.selected.is_none() && self.document.is_none() && self.opened_harness().is_none()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn reveal(&mut self, span: &Span) {
        if self.snapshot.file(&span.file).is_some() {
            self.active_file = Some(span.file.clone());
            self.scroll_to_line = Some(span.start_line);
        }
    }

    #[cfg(test)]
    pub fn edit(&mut self, file: &FileId, content: String) {
        self.replace(awp_workspace::apply_in_memory_edit(
            &self.snapshot,
            file,
            content,
        ));
    }

    pub fn apply_fix(&mut self, fix: &QuickFix) -> bool {
        self.settle();
        let next = self
            .snapshot
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.quick_fix.as_ref() == Some(fix))
            .and_then(|diagnostic| awp_workspace::apply_quick_fix(&self.snapshot, diagnostic));
        let applied = next.is_some();
        if let Some(next) = next {
            self.replace(next);
        }
        applied
    }

    pub(crate) fn replace(&mut self, next: WorkspaceSnapshot) {
        if let Some(renamed) = self.renamed_selection(&next) {
            self.selected = Some(renamed);
        }
        self.snapshot = next;
        self.revision += 1;
        self.live.is_current();
        self.track_changes();
    }

    fn renamed_selection(&self, next: &WorkspaceSnapshot) -> Option<AnyEntityId> {
        let old = self.selected_symbol()?;
        if next.symbol(&old.id).is_some() {
            return None;
        }
        let place = |symbol: &SymbolInfo| {
            let span = symbol.span.as_ref()?;
            Some((span.file.clone(), span.start_byte))
        };
        let before = place(old)?;
        next.symbols
            .iter()
            .find(|symbol| symbol.kind == old.kind && place(symbol).as_ref() == Some(&before))
            .map(|symbol| symbol.id.clone())
    }

    fn track_changes(&mut self) {
        self.dirty = self
            .snapshot
            .files
            .iter()
            .filter(|file| self.saved.get(&file.id) != Some(&file.content))
            .map(|file| file.id.clone())
            .collect();
        self.diverged.retain(|id| self.dirty.contains(id));
    }

    pub fn enclosing(&self, span: &Span) -> Option<&SymbolInfo> {
        let symbols = self.snapshot.symbols.iter();
        let declared = symbols.filter(|symbol| symbol.kind != SymbolKind::Module);
        let starts = declared.filter_map(|symbol| {
            let start = symbol.span.as_ref()?;
            let is_before = start.file == span.file && start.start_byte <= span.start_byte;
            is_before.then_some((symbol, start.start_byte))
        });
        let nearest = starts.max_by_key(|(_, start)| *start);
        nearest.map(|(symbol, _)| symbol)
    }

    pub fn show_file(&mut self, file: Option<FileId>) {
        if let Some(file) = file.filter(|id| self.snapshot.file(id).is_some()) {
            self.active_file = Some(file);
            self.scroll_to_line = None;
        }
    }

    pub fn variants(&self) -> Vec<&CompiledSkill> {
        let Some(AnyEntityId::Skill(id)) = self.selected() else {
            return Vec::new();
        };
        let compiled = self.snapshot.compiled_skills.iter();
        let compiled = compiled.filter(|variant| {
            variant.skill_id == *id && awp_workspace::is_compiled(&self.snapshot, variant)
        });
        compiled.collect()
    }

    pub fn save(&mut self, files: &[FileId], overwrite: bool) -> SaveReport {
        let mut report = SaveReport::default();
        let mut failures = Vec::new();
        for id in files {
            if self.detached.contains(id) {
                failures.push(format!(tr_remote!(draft_detached_fmt), file = id));
                continue;
            }
            if !overwrite && (self.diverged.contains(id) || self.changed_on_disk(id)) {
                report.conflicts.push(id.clone());
                continue;
            }
            if let Err(error) = awp_workspace::save_files(&self.snapshot, std::slice::from_ref(id))
            {
                failures.push(format!("{error:#}"));
                continue;
            }
            if let Some(file) = self.snapshot.file(id) {
                self.saved.insert(id.clone(), file.content.clone());
            }
            self.diverged.remove(id);
            report.saved.push(id.clone());
        }
        self.track_changes();
        report.failure = (!failures.is_empty()).then(|| failures.join(" "));
        report
    }

    pub fn discard(&mut self, file: &FileId) {
        self.saved.remove(file);
        self.upstream.remove(file);
        self.detached.remove(file);
        self.diverged.remove(file);
        let mut next = self.snapshot.clone();
        next.files.retain(|source| source.id != *file);
        next.documents.retain(|document| document.id != *file);
        *self.replaced.entry(file.clone()).or_default() += 1;
        self.replace(awp_workspace::reanalyze(&next));
    }

    fn changed_on_disk(&self, id: &FileId) -> bool {
        let Some(source) = self.snapshot.file(id) else {
            return false;
        };
        let saved = self.saved.get(id);
        match read_regular(&source.path) {
            Ok(disk) => {
                disk != source.content.as_bytes()
                    && saved.is_none_or(|saved| disk != saved.as_bytes())
            }
            Err(error) => saved.is_some() || error.kind() != io::ErrorKind::NotFound,
        }
    }

    pub fn compile(&mut self) -> Result<Compiled, CompileProblem> {
        if self.has_stale_manifest() {
            return Err(CompileProblem::Stale);
        }
        self.settle();
        let errors = self.snapshot.stats.error_count;
        if errors > 0 {
            return Err(CompileProblem::Blocked(errors));
        }
        if !self.has_local_source() {
            let detail = tr_remote!(compile_needs_local).to_owned();
            return Err(CompileProblem::Failed(detail));
        }
        let manifest = self.manifest.as_ref();
        let output = self.output.as_deref();
        let directory = awp_remote::resolve_compile_target(&self.snapshot, manifest, output);
        let directory = directory.map_err(|error| CompileProblem::Failed(format!("{error:#}")))?;
        let report = awp_workspace::compile_to_dir(&self.snapshot, &directory)
            .map_err(|error| CompileProblem::Failed(format!("{error:#}")))?;
        let written: BTreeSet<_> = report.written.into_iter().collect();
        let skills: BTreeSet<_> = self
            .snapshot
            .compiled_skills
            .iter()
            .filter(|skill| written.contains(&directory.join(&skill.relative_path)))
            .map(|skill| &skill.skill_id)
            .collect();
        Ok(Compiled {
            skills: skills.len(),
            directory,
            unsaved: self.dirty.iter().cloned().collect(),
        })
    }
}

fn read_regular(path: &str) -> io::Result<Vec<u8>> {
    if fs::metadata(path)?.is_file() {
        fs::read(path)
    } else {
        Err(io::ErrorKind::InvalidInput.into())
    }
}
