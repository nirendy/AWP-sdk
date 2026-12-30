use awp_core::{AnyEntityId, FileId, Scope, SymbolInfo, WorkspaceSnapshot};
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Copy)]
pub struct ViewFilter<'a> {
    pub keep: &'a dyn Fn(&Scope) -> bool,
    pub focus: &'a BTreeSet<Scope>,
    pub reach: &'a BTreeSet<String>,
}

static NO_FOCUS: BTreeSet<Scope> = BTreeSet::new();
static NO_REACH: BTreeSet<String> = BTreeSet::new();

impl ViewFilter<'_> {
    pub fn everything() -> ViewFilter<'static> {
        ViewFilter {
            keep: &|_| true,
            focus: &NO_FOCUS,
            reach: &NO_REACH,
        }
    }

    pub fn holds(&self, id: &str, scope: &Scope) -> bool {
        (self.keep)(scope) || self.reach.contains(id)
    }

    pub(crate) fn holds_entity(&self, index: &Index<'_>, id: &AnyEntityId, file: &FileId) -> bool {
        self.holds(id.as_str(), &index.scope(id, file))
    }
}

pub(crate) struct Index<'a> {
    symbols: HashMap<&'a AnyEntityId, &'a SymbolInfo>,
    files: HashMap<&'a FileId, &'a Scope>,
}

impl<'a> Index<'a> {
    pub fn new(snapshot: &'a WorkspaceSnapshot) -> Self {
        Self {
            symbols: snapshot
                .symbols
                .iter()
                .map(|symbol| (&symbol.id, symbol))
                .collect(),
            files: snapshot
                .files
                .iter()
                .map(|file| (&file.id, &file.scope))
                .collect(),
        }
    }

    pub fn symbol(&self, id: &AnyEntityId) -> Option<&'a SymbolInfo> {
        self.symbols.get(id).copied()
    }

    pub fn label(&self, id: &AnyEntityId) -> String {
        self.symbol(id)
            .map_or_else(|| slug(id.as_str()), SymbolInfo::label)
            .to_owned()
    }

    pub fn file_scope(&self, file: &FileId) -> Scope {
        self.files
            .get(file)
            .map_or(Scope::Workspace, |scope| (*scope).clone())
    }

    pub fn scope(&self, id: &AnyEntityId, file: &FileId) -> Scope {
        self.symbol(id)
            .map_or_else(|| self.file_scope(file), |symbol| symbol.scope.clone())
    }
}

pub(crate) fn slug(id: &str) -> &str {
    id.rsplit(':').next().unwrap_or(id)
}
