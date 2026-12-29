use awp_core::{
    AnyEntityId, Diagnostic, DiagnosticCode, FileId, LoadoutId, PremiseId, QuickFix, SourceFile,
    Span, SymbolInfo, Term, WorkspaceSnapshot,
};
use awp_ui::LineageState;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::PathBuf,
};

const OUTPUT_DIRECTORY: &str = "dist";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveProblem {
    Conflict(Vec<FileId>),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileProblem {
    Blocked(usize),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    pub skills: usize,
    pub directory: PathBuf,
    pub unsaved: Vec<FileId>,
}

pub struct Session {
    pub snapshot: WorkspaceSnapshot,
    pub falsified: Option<PremiseId>,
    pub lineage: LineageState,
    pub scroll_to_line: Option<usize>,
    pub follow_selection: bool,
    pub compiled_loadout: Option<LoadoutId>,
    session_id: u64,
    selected: Option<AnyEntityId>,
    active_file: Option<FileId>,
    saved: BTreeMap<FileId, String>,
    dirty: BTreeSet<FileId>,
}

impl Session {
    fn new(snapshot: WorkspaceSnapshot) -> Self {
        Self {
            falsified: None,
            lineage: LineageState::default(),
            scroll_to_line: None,
            follow_selection: false,
            compiled_loadout: None,
            session_id: 0,
            selected: None,
            active_file: snapshot.files.first().map(|file| file.id.clone()),
            saved: snapshot
                .files
                .iter()
                .map(|file| (file.id.clone(), file.content.clone()))
                .collect(),
            dirty: BTreeSet::new(),
            snapshot,
        }
    }

    pub fn resuming(snapshot: WorkspaceSnapshot, previous: Option<Self>) -> Self {
        let mut session = Self::new(snapshot);
        session.session_id = previous.as_ref().map_or(0, |old| old.session_id + 1);
        let Some(previous) =
            previous.filter(|old| old.snapshot.root_path == session.snapshot.root_path)
        else {
            return session;
        };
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
        session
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
        format!("awp-editor-{}-{}", self.session_id, file.as_str())
    }

    pub fn dirty(&self) -> &BTreeSet<FileId> {
        &self.dirty
    }

    pub fn select(&mut self, id: AnyEntityId) {
        if let Some(span) = self.snapshot.symbol(&id).map(|symbol| symbol.span.clone()) {
            self.reveal(&span);
        }
        let traced = matches!(id, AnyEntityId::Premise(_) | AnyEntityId::Outcome(_));
        self.lineage = LineageState {
            traced: traced.then(|| id.clone()),
            ..LineageState::default()
        };
        self.selected = Some(id);
        self.follow_selection = true;
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
        self.lineage = LineageState::default();
    }

    pub fn reveal(&mut self, span: &Span) {
        if self.snapshot.file(&span.file).is_some() {
            self.active_file = Some(span.file.clone());
            self.scroll_to_line = Some(span.start_line);
        }
    }

    pub fn edit(&mut self, file: &FileId, content: String) {
        self.replace(awp_workspace::apply_in_memory_edit(
            &self.snapshot,
            file,
            content,
        ));
    }

    pub fn apply_fix(&mut self, fix: &QuickFix) -> bool {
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

    fn replace(&mut self, next: WorkspaceSnapshot) {
        if let Some(renamed) = self.renamed_selection(&next) {
            self.selected = Some(renamed);
        }
        self.snapshot = next;
        self.track_changes();
    }

    fn renamed_selection(&self, next: &WorkspaceSnapshot) -> Option<AnyEntityId> {
        let old = self.selected_symbol()?;
        if next.symbol(&old.id).is_some() {
            return None;
        }
        next.symbols
            .iter()
            .find(|symbol| {
                symbol.kind == old.kind
                    && symbol.span.file == old.span.file
                    && symbol.span.start_byte == old.span.start_byte
            })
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
    }

    pub fn references(&self) -> Vec<Span> {
        self.selected.as_ref().map_or_else(Vec::new, |id| {
            awp_workspace::find_references(&self.snapshot, id, true)
        })
    }

    pub fn save(&mut self, files: &[FileId], overwrite: bool) -> Result<(), SaveProblem> {
        let (conflicts, ready): (Vec<_>, Vec<_>) = files
            .iter()
            .cloned()
            .partition(|id| !overwrite && self.changed_on_disk(id));
        awp_workspace::save_files(&self.snapshot, &ready)
            .map_err(|error| SaveProblem::Failed(format!("{error:#}")))?;
        for file in ready.iter().filter_map(|id| self.snapshot.file(id)) {
            self.saved.insert(file.id.clone(), file.content.clone());
        }
        self.track_changes();
        if conflicts.is_empty() {
            Ok(())
        } else {
            Err(SaveProblem::Conflict(conflicts))
        }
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

    pub fn compile(&self) -> Result<Compiled, CompileProblem> {
        let errors = self.snapshot.stats.error_count;
        if errors > 0 {
            return Err(CompileProblem::Blocked(errors));
        }
        let root = self.snapshot.root_path.as_deref().unwrap_or(".");
        let directory = PathBuf::from(root).join(OUTPUT_DIRECTORY);
        awp_workspace::compile_to_dir(&self.snapshot, &directory)
            .map(|_| Compiled {
                skills: self.snapshot.skills.len(),
                directory,
                unsaved: self.dirty.iter().cloned().collect(),
            })
            .map_err(|error| CompileProblem::Failed(format!("{error:#}")))
    }
}

fn read_regular(path: &str) -> io::Result<Vec<u8>> {
    if fs::metadata(path)?.is_file() {
        fs::read(path)
    } else {
        Err(io::ErrorKind::InvalidInput.into())
    }
}

pub fn avoid_hits<'a>(
    snapshot: &'a WorkspaceSnapshot,
    term: &'a Term,
) -> impl Iterator<Item = &'a Diagnostic> {
    snapshot.diagnostics.iter().filter(|diagnostic| {
        matches!(
            &diagnostic.code,
            DiagnosticCode::GlossaryAvoidTerm { avoided, preferred }
                if *preferred == term.label && term.avoid.contains(avoided)
        )
    })
}
