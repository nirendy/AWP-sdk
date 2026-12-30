use crate::state::Section;
use awp_core::{Scope, SymbolInfo, SymbolKind, WorkspaceSnapshot};
use awp_ui::{IconKind, tr_remote};
use std::collections::BTreeSet;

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

    pub fn holds(self, scope: &Scope) -> bool {
        self == Self::All || self.section() == Section::owning(scope)
    }

    pub fn holds_symbol(self, symbol: &SymbolInfo) -> bool {
        let is_loadout = matches!(symbol.kind, SymbolKind::Loadout | SymbolKind::Profile);
        self.holds(&symbol.scope) || (self == Self::Loadouts && is_loadout)
    }

    pub fn lineage(self, snapshot: &WorkspaceSnapshot) -> WorkspaceSnapshot {
        let held: BTreeSet<_> = snapshot
            .files
            .iter()
            .filter(|file| self.holds(&file.scope))
            .map(|file| &file.id)
            .collect();
        macro_rules! kept {
            ($items:ident) => {
                snapshot
                    .$items
                    .iter()
                    .filter(|item| held.contains(&item.span.file))
                    .cloned()
                    .collect::<Vec<_>>()
            };
        }
        let principles = kept!(principles);
        let grounds: BTreeSet<_> = principles.iter().flat_map(|item| &item.from).collect();
        WorkspaceSnapshot {
            premises: snapshot
                .premises
                .iter()
                .filter(|item| held.contains(&item.span.file) || grounds.contains(&item.id))
                .cloned()
                .collect(),
            outcomes: kept!(outcomes),
            bundles: kept!(bundles),
            skills: kept!(skills),
            falsifications: snapshot.falsifications.clone(),
            principles,
            ..WorkspaceSnapshot::default()
        }
    }
}
