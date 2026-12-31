use crate::facts::Link;
use crate::view_filter::{Index, slug};
use awp_core::{FileId, Scope, SymbolInfo, SymbolKind, WorkspaceSnapshot};
use std::collections::HashMap;

pub(crate) struct Lookup<'a> {
    pub snapshot: &'a WorkspaceSnapshot,
    pub index: Index<'a>,
    pub scope: Scope,
    names: HashMap<&'a str, Vec<&'a SymbolInfo>>,
    documents: HashMap<&'a str, &'a FileId>,
}

impl<'a> Lookup<'a> {
    pub fn new(snapshot: &'a WorkspaceSnapshot, scope: Scope) -> Self {
        let mut names: HashMap<_, Vec<_>> = HashMap::new();
        for symbol in &snapshot.symbols {
            if symbol.kind == SymbolKind::Module {
                continue;
            }
            names
                .entry(symbol.symbol.as_str())
                .or_default()
                .push(symbol);
            let slug = slug(symbol.id.as_str());
            if slug != symbol.symbol {
                names.entry(slug).or_default().push(symbol);
            }
        }
        let documents = snapshot.documents.iter();
        let documents = documents.map(|item| (item.relative_path.as_str(), &item.id));
        Self {
            snapshot,
            index: Index::new(snapshot),
            scope,
            names,
            documents: documents.collect(),
        }
    }

    fn best(&self, name: &str, fits: impl Fn(SymbolKind) -> bool) -> Option<Link> {
        let found = self.names.get(name)?.iter();
        let found = found.filter(|symbol| fits(symbol.kind));
        let symbol = found.min_by_key(|symbol| match &symbol.scope {
            scope if *scope == self.scope => 0,
            Scope::Global => 1,
            _ => 2,
        })?;
        Some(Link::symbol(&self.index, &symbol.id))
    }

    pub fn named(&self, kind: SymbolKind, name: &str) -> Option<Link> {
        self.best(name, |other| other == kind)
    }

    pub fn reference(&self, text: &str) -> Option<Link> {
        if text.is_empty() || text.contains(char::is_whitespace) {
            return None;
        }
        if let Some(id) = self.documents.get(text.trim_start_matches("./")) {
            return Some(Link::document(self.snapshot, id));
        }
        let (kind, name) = text.rsplit_once(':')?;
        self.best(name, |other| match kind {
            "vision" => other == SymbolKind::Vision,
            "premise" => other == SymbolKind::Premise,
            "principle" => other == SymbolKind::Principle,
            "decision" => other == SymbolKind::Decision,
            "skill" => matches!(other, SymbolKind::Skill | SymbolKind::Overlay),
            "loadout" => other == SymbolKind::Loadout,
            "workflow" => other == SymbolKind::Workflow,
            "adviser" => other == SymbolKind::Adviser,
            "project" => other == SymbolKind::Project,
            _ => false,
        })
    }
}
