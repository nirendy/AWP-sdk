use awp_core::{
    AnyEntityId, DeliveryReceiver, DiagnosticSeverity, FileId, ProfileId, Scope, SymbolInfo,
    WorkspaceSnapshot, WorkspaceStats,
};
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Subject {
    Scope(Scope),
    Profile(ProfileId),
    Harness(String),
}

impl Subject {
    fn receiver(&self) -> Option<DeliveryReceiver> {
        Some(match self {
            Self::Profile(id) => DeliveryReceiver::Profile(id.clone()),
            Self::Harness(id) => DeliveryReceiver::Harness(id.clone()),
            Self::Scope(Scope::Project(id)) => DeliveryReceiver::Project(id.clone()),
            Self::Scope(Scope::Adviser(id)) => DeliveryReceiver::Adviser(id.clone()),
            Self::Scope(Scope::Loadout(id)) => DeliveryReceiver::Loadout(id.clone()),
            Self::Scope(Scope::Global | Scope::Workspace) => return None,
        })
    }

    fn exists_in(&self, snapshot: &WorkspaceSnapshot) -> bool {
        self.receiver()
            .is_none_or(|receiver| snapshot.delivery_receivers().contains(&receiver))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Relation {
    #[default]
    Receives,
    Owns,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    subjects: BTreeSet<Subject>,
    relation: Relation,
    focus: BTreeSet<Scope>,
    scopes: BTreeSet<Scope>,
    reach: BTreeSet<String>,
}

impl Filter {
    pub fn new(
        subjects: impl IntoIterator<Item = Subject>,
        relation: Relation,
        snapshot: &WorkspaceSnapshot,
    ) -> Self {
        let mut filter = Self {
            subjects: subjects.into_iter().collect(),
            relation,
            ..Self::default()
        };
        filter.resolve(snapshot);
        filter
    }

    pub fn owned_by(scope: Scope, snapshot: &WorkspaceSnapshot) -> Self {
        Self::new([Subject::Scope(scope)], Relation::Owns, snapshot)
    }

    pub fn toggled(&self, subject: &Subject, snapshot: &WorkspaceSnapshot) -> Self {
        let mut subjects = self.subjects.clone();
        if !subjects.remove(subject) {
            subjects.insert(subject.clone());
        }
        Self::new(subjects, self.relation, snapshot)
    }

    pub fn related(&self, relation: Relation, snapshot: &WorkspaceSnapshot) -> Self {
        Self::new(self.subjects.clone(), relation, snapshot)
    }

    pub fn subjects(&self) -> &BTreeSet<Subject> {
        &self.subjects
    }

    pub fn relation(&self) -> Relation {
        self.relation
    }

    pub fn focus(&self) -> &BTreeSet<Scope> {
        &self.focus
    }

    pub fn reach(&self) -> &BTreeSet<String> {
        &self.reach
    }

    pub fn names(&self, receiver: &DeliveryReceiver) -> bool {
        let mut named = self.subjects.iter().filter_map(Subject::receiver);
        named.any(|named| named == *receiver)
    }

    pub fn is_open(&self) -> bool {
        self.subjects.is_empty()
    }

    pub fn resolve(&mut self, snapshot: &WorkspaceSnapshot) {
        self.subjects.retain(|subject| subject.exists_in(snapshot));
        self.focus.clear();
        self.scopes.clear();
        self.reach.clear();
        for subject in &self.subjects {
            if let Subject::Scope(scope) = subject {
                self.focus.insert(scope.clone());
                self.scopes.insert(scope.clone());
            }
            let Some(receiver) = subject.receiver() else {
                continue;
            };
            self.reach.insert(receiver.id().to_owned());
            match self.relation {
                Relation::Owns => self.reach.extend(declared(subject, snapshot)),
                Relation::Receives => {
                    received(&receiver, snapshot, &mut self.scopes, &mut self.reach);
                }
            }
        }
        if self.relation == Relation::Receives && !self.is_open() {
            self.scopes.insert(Scope::Global);
        }
    }

    pub fn holds_scope(&self, scope: &Scope) -> bool {
        self.is_open() || self.scopes.contains(scope)
    }

    pub fn holds(&self, id: &str, scope: &Scope) -> bool {
        self.holds_scope(scope) || self.reach.contains(id)
    }

    pub fn holds_symbol(&self, symbol: &SymbolInfo) -> bool {
        if let AnyEntityId::Loadout(id) = &symbol.id
            && self.holds_scope(&Scope::Loadout(id.clone()))
        {
            return true;
        }
        self.holds(symbol.id.as_str(), &symbol.scope)
    }

    pub fn visible_files<'a>(
        &self,
        snapshot: &'a WorkspaceSnapshot,
    ) -> impl Fn(&FileId) -> bool + use<'a> {
        let files = snapshot.files.iter();
        let hidden = files.filter(|file| !self.holds(file.id.as_str(), &file.scope));
        let hidden: HashSet<_> = hidden.map(|file| &file.id).collect();
        move |id| !hidden.contains(id)
    }

    pub fn stats(&self, snapshot: &WorkspaceSnapshot) -> WorkspaceStats {
        let mut stats = snapshot.stats;
        if self.is_open() {
            return stats;
        }
        stats.warning_count = 0;
        stats.error_count = 0;
        let is_visible = self.visible_files(snapshot);
        for diagnostic in &snapshot.diagnostics {
            if !is_visible(&diagnostic.span.file) {
                continue;
            }
            match diagnostic.severity {
                DiagnosticSeverity::Error => stats.error_count += 1,
                DiagnosticSeverity::Warning => stats.warning_count += 1,
                DiagnosticSeverity::Info => {}
            }
        }
        stats
    }
}

fn declared(subject: &Subject, snapshot: &WorkspaceSnapshot) -> Vec<String> {
    match subject {
        Subject::Profile(id) => snapshot.profile(id).map_or_else(Vec::new, |profile| {
            let loadouts = profile.loadouts.iter().map(ToString::to_string);
            loadouts.chain(profile.add_ons.iter().cloned()).collect()
        }),
        Subject::Harness(id) => snapshot
            .harness(id)
            .and_then(|harness| harness.instruction_files.clone())
            .unwrap_or_default(),
        Subject::Scope(_) => Vec::new(),
    }
}

fn received(
    receiver: &DeliveryReceiver,
    snapshot: &WorkspaceSnapshot,
    scopes: &mut BTreeSet<Scope>,
    reach: &mut BTreeSet<String>,
) {
    let loadouts = snapshot.loadouts.iter();
    let loadouts: HashMap<_, _> = loadouts.map(|item| (item.id.as_str(), &item.id)).collect();
    for harness in crate::session::harness_choices(snapshot, receiver) {
        let report = awp_workspace::resolve_delivery(snapshot, receiver, harness.as_deref());
        let Ok(report) = report else {
            continue;
        };
        reach.extend(report.harness);
        for item in report.items {
            reach.extend(item.span.map(|span| span.file.to_string()));
            for part in item.paths.into_iter().flatten() {
                if let Some(loadout) = loadouts.get(part.as_str()) {
                    scopes.insert(Scope::Loadout((*loadout).clone()));
                }
                reach.insert(part);
            }
        }
    }
}
