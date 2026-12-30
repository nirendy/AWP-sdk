use crate::state::Section;
use awp_core::{
    AnyEntityId, DiagnosticSeverity, FileId, Scope, SymbolInfo, SymbolKind, WorkspaceSnapshot,
    WorkspaceStats,
};
use awp_ui::{IconKind, tr_remote};
use std::collections::{BTreeSet, HashSet};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ScopeFilter {
    #[default]
    All,
    Global,
    Projects,
    Advisers,
    Loadouts,
}

impl ScopeFilter {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Global,
        Self::Projects,
        Self::Advisers,
        Self::Loadouts,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::All => tr_remote!(scope_all),
            Self::Global => tr_remote!(scope_global),
            Self::Projects => tr_remote!(scope_projects),
            Self::Advisers => tr_remote!(scope_advisers),
            Self::Loadouts => tr_remote!(scope_loadouts),
        }
    }

    pub fn icon(self) -> Option<IconKind> {
        self.section().map(Section::icon)
    }

    pub fn section(self) -> Option<Section> {
        match self {
            Self::All => None,
            Self::Global => Some(Section::Global),
            Self::Projects => Some(Section::Projects),
            Self::Advisers => Some(Section::Advisers),
            Self::Loadouts => Some(Section::Loadouts),
        }
    }

    fn holds(self, scope: &Scope) -> bool {
        self == Self::All || self.section() == Section::owning(scope)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub category: ScopeFilter,
    pub picked: BTreeSet<Scope>,
    pub with_global: bool,
}

impl From<ScopeFilter> for Filter {
    fn from(category: ScopeFilter) -> Self {
        Self {
            category,
            ..Self::default()
        }
    }
}

impl Filter {
    pub fn only(scope: Scope) -> Self {
        Self {
            picked: [scope].into(),
            ..Self::default()
        }
    }

    pub fn include(&mut self, scope: &Scope) {
        if self.holds(scope) {
            return;
        }
        if *scope == Scope::Global {
            self.with_global = true;
        } else {
            self.picked.insert(scope.clone());
        }
    }

    pub fn toggle(&mut self, scope: &Scope) {
        if !self.picked.remove(scope) {
            self.picked.insert(scope.clone());
        }
        if self.is_open() {
            self.with_global = false;
        }
    }

    pub fn is_open(&self) -> bool {
        self.category == ScopeFilter::All && self.picked.is_empty()
    }

    pub fn holds(&self, scope: &Scope) -> bool {
        if self.picked.is_empty() {
            return self.category.holds(scope) || (self.with_global && *scope == Scope::Global);
        }
        let kind = Section::owning(scope);
        let is_narrowed = self.picked.iter().any(|pick| Section::owning(pick) == kind);
        self.picked.contains(scope)
            || (self.with_global && *scope == Scope::Global)
            || (self.category != ScopeFilter::All && !is_narrowed && self.category.holds(scope))
    }

    pub fn visible_files<'a>(
        &self,
        snapshot: &'a WorkspaceSnapshot,
    ) -> impl Fn(&FileId) -> bool + use<'a> {
        let mut hidden = HashSet::new();
        if !self.is_open() {
            hidden.extend(
                snapshot
                    .files
                    .iter()
                    .filter(|file| !self.holds(&file.scope))
                    .map(|file| &file.id),
            );
        }
        move |id| !hidden.contains(id)
    }

    pub fn stats(&self, snapshot: &WorkspaceSnapshot) -> WorkspaceStats {
        let mut stats = snapshot.stats;
        if !self.is_open() {
            stats.warning_count = 0;
            stats.error_count = 0;
            let visible = self.visible_files(snapshot);
            for diagnostic in snapshot
                .diagnostics
                .iter()
                .filter(|d| visible(&d.span.file))
            {
                match diagnostic.severity {
                    DiagnosticSeverity::Error => stats.error_count += 1,
                    DiagnosticSeverity::Warning => stats.warning_count += 1,
                    DiagnosticSeverity::Info => {}
                }
            }
        }
        stats
    }

    pub fn holds_symbol(&self, symbol: &SymbolInfo) -> bool {
        if let AnyEntityId::Loadout(id) = &symbol.id
            && self.holds(&Scope::Loadout(id.clone()))
        {
            return true;
        }
        let is_profile = symbol.kind == SymbolKind::Profile;
        let has_loadouts = self.category == ScopeFilter::Loadouts && self.picked.is_empty();
        self.holds(&symbol.scope) || (is_profile && has_loadouts)
    }

    pub fn retain(&mut self, snapshot: &WorkspaceSnapshot) {
        self.picked.retain(|scope| match scope {
            Scope::Project(id) => snapshot.project(id).is_some(),
            Scope::Adviser(id) => snapshot.adviser(id).is_some(),
            Scope::Loadout(id) => snapshot.loadout(id).is_some(),
            Scope::Global | Scope::Workspace => true,
        });
    }
}
