use crate::scope::Filter;
use crate::state::Section;
use awp_core::{
    AnyEntityId, DocumentKind, FileId, RuleDocument, Scope, SkillKind, SymbolInfo, SymbolKind,
    WorkspaceSnapshot,
};
use awp_ui::{AdviserGroup, IconKind, labels, tr, tr_remote, tr_views};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const SMALL_OWNER: usize = 12;

const SKILL_KINDS: [SkillKind; 6] = [
    SkillKind::Rule,
    SkillKind::Workflow,
    SkillKind::Prompt,
    SkillKind::Router,
    SkillKind::Reference,
    SkillKind::Template,
];

const DOCUMENT_KINDS: [DocumentKind; 21] = [
    DocumentKind::StandingRule,
    DocumentKind::WorkflowDoc,
    DocumentKind::WorkflowGraphSource,
    DocumentKind::Rubric,
    DocumentKind::Soul,
    DocumentKind::Budget,
    DocumentKind::PatchSeries,
    DocumentKind::PatchReadme,
    DocumentKind::PatchDiff,
    DocumentKind::Verification,
    DocumentKind::AddOnContract,
    DocumentKind::AddOnInteractions,
    DocumentKind::SkillCoverage,
    DocumentKind::RetiredSkills,
    DocumentKind::CatalogManifest,
    DocumentKind::SkillMarkdown,
    DocumentKind::Overview,
    DocumentKind::ProjectEntity,
    DocumentKind::ProjectSpec,
    DocumentKind::Decision,
    DocumentKind::DecisionSpec,
];

const SHELVED: [Section; 5] = [
    Section::Tenets,
    Section::Decisions,
    Section::Glossary,
    Section::Workflows,
    Section::Guards,
];

const DEFINITIONS: [Section; 8] = [
    Section::Tenets,
    Section::Decisions,
    Section::Glossary,
    Section::Guards,
    Section::Workflows,
    Section::Skills,
    Section::Loadouts,
    Section::Overlays,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub key: String,
    pub title: String,
    pub count: usize,
    pub depth: u8,
    pub is_open: bool,
}

#[derive(Debug, Clone)]
pub enum Item<'a> {
    Symbol(&'a SymbolInfo),
    Document(&'a RuleDocument),
    Folder(Folder),
    Member(&'a SymbolInfo, u8),
    Page(&'a RuleDocument, u8),
}

pub type Group<'a> = (String, Vec<Item<'a>>);

#[derive(Clone, Copy)]
pub struct Expansion<'a> {
    pub open: Option<&'a Scope>,
    pub folders: &'a BTreeMap<String, bool>,
    pub active: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Category {
    Overview,
    Decisions,
    Tenets,
    Glossary,
    Workflows,
    Guards,
    Skills,
    Patches,
    Specs,
    Files,
}

impl Category {
    fn title(self) -> &'static str {
        match self {
            Self::Overview => tr_views!(overview_adapter),
            Self::Decisions => tr_views!(decisions),
            Self::Tenets => tr!(tenets),
            Self::Glossary => tr!(glossary),
            Self::Workflows => tr!(workflows),
            Self::Guards => tr_views!(guards_budgets),
            Self::Skills => tr!(skills),
            Self::Patches => tr_views!(patches),
            Self::Specs => tr_views!(specs),
            Self::Files => tr_views!(other_files),
        }
    }

    fn of_symbol(kind: SymbolKind) -> Self {
        match kind {
            SymbolKind::Decision => Self::Decisions,
            SymbolKind::Vision
            | SymbolKind::Premise
            | SymbolKind::Principle
            | SymbolKind::Outcome
            | SymbolKind::Bundle => Self::Tenets,
            SymbolKind::Term => Self::Glossary,
            SymbolKind::Workflow => Self::Workflows,
            SymbolKind::Guard => Self::Guards,
            SymbolKind::Skill | SymbolKind::Loadout | SymbolKind::Profile | SymbolKind::Overlay => {
                Self::Skills
            }
            SymbolKind::Module | SymbolKind::Project | SymbolKind::Adviser => Self::Files,
        }
    }

    fn of_document(kind: DocumentKind) -> Self {
        match kind {
            DocumentKind::Overview
            | DocumentKind::ProjectEntity
            | DocumentKind::Soul
            | DocumentKind::CatalogManifest => Self::Overview,
            DocumentKind::Decision => Self::Decisions,
            DocumentKind::WorkflowDoc | DocumentKind::WorkflowGraphSource => Self::Workflows,
            DocumentKind::Budget => Self::Guards,
            DocumentKind::SkillMarkdown | DocumentKind::RetiredSkills => Self::Skills,
            DocumentKind::PatchSeries
            | DocumentKind::PatchDiff
            | DocumentKind::PatchReadme
            | DocumentKind::Verification => Self::Patches,
            DocumentKind::ProjectSpec | DocumentKind::DecisionSpec => Self::Specs,
            DocumentKind::StandingRule
            | DocumentKind::Rubric
            | DocumentKind::AddOnContract
            | DocumentKind::AddOnInteractions
            | DocumentKind::SkillCoverage => Self::Files,
        }
    }
}

fn shown_by_symbols(snapshot: &WorkspaceSnapshot) -> BTreeSet<&FileId> {
    let decisions = snapshot.decisions.iter().map(|item| &item.span.file);
    let workflows = snapshot.workflows.iter().map(|item| &item.span.file);
    let skills = snapshot.skills.iter().map(|item| &item.span.file);
    decisions.chain(workflows).chain(skills).collect()
}

fn areas(snapshot: &WorkspaceSnapshot) -> HashMap<AnyEntityId, &str> {
    let decisions = snapshot.decisions.iter();
    decisions
        .map(|item| (item.id.clone().into(), item.area.as_str()))
        .collect()
}

fn area_title(area: &str) -> &str {
    match area {
        "" => tr_views!(no_area),
        area => area,
    }
}

pub fn groups<'a>(
    snapshot: &'a WorkspaceSnapshot,
    (section, filter): (Section, &Filter),
    expansion: Expansion<'_>,
) -> Vec<Group<'a>> {
    let shown = |keep: &dyn Fn(&SymbolInfo) -> bool| -> Vec<Item<'a>> {
        let symbols = snapshot.symbols.iter();
        let symbols = symbols.filter(|symbol| filter.holds_symbol(symbol) && keep(symbol));
        symbols.map(Item::Symbol).collect()
    };
    let mut groups: Vec<Group<'a>> = match section {
        Section::Skills => {
            let kinds: BTreeMap<_, _> = snapshot.skills.iter().map(|s| (&s.id, s.kind)).collect();
            let group = |kind| {
                let members = shown(&|symbol| match &symbol.id {
                    AnyEntityId::Skill(id) => kinds.get(id) == Some(&kind),
                    _ => false,
                });
                (labels::skill_kind(kind).to_owned(), members)
            };
            SKILL_KINDS.map(group).into()
        }
        Section::Global => {
            let kinds = DEFINITIONS.into_iter().flat_map(Section::kinds);
            let group = |&(kind, title): &(SymbolKind, &str)| {
                let members = shown(&|symbol| symbol.kind == kind && symbol.scope == Scope::Global);
                (title.to_owned(), members)
            };
            kinds.map(group).collect()
        }
        Section::Decisions => {
            let areas = areas(snapshot);
            let names: BTreeSet<_> = areas.values().copied().collect();
            let group = |area| {
                let members = shown(&|symbol| areas.get(&symbol.id) == Some(&area));
                (area_title(area).to_owned(), members)
            };
            names.into_iter().map(group).collect()
        }
        Section::Advisers => {
            let seats = snapshot.advisers.iter();
            let seats: HashMap<_, _> = seats
                .map(|item| (AnyEntityId::from(item.id.clone()), AdviserGroup::of(item)))
                .collect();
            let group = |kind: AdviserGroup| {
                let members = shown(&|symbol| seats.get(&symbol.id) == Some(&kind));
                (kind.title().to_owned(), members)
            };
            AdviserGroup::ALL.map(group).into()
        }
        _ => {
            let kinds = section.kinds().iter();
            kinds
                .map(|&(kind, title)| (title.to_owned(), shown(&|symbol| symbol.kind == kind)))
                .collect()
        }
    };
    let covered = shown_by_symbols(snapshot);
    for kind in DOCUMENT_KINDS {
        let documents = snapshot.documents.iter().filter(|item| {
            item.kind == kind
                && section.lists(item)
                && filter.holds(&item.scope)
                && !covered.contains(&item.id)
        });
        let title = match kind {
            DocumentKind::WorkflowDoc => tr_remote!(workflow_files),
            _ => labels::document_kind(kind),
        };
        groups.push((title.to_owned(), documents.map(Item::Document).collect()));
    }
    if let Some(open) = expansion
        .open
        .filter(|open| Section::owning(open) == Some(section))
    {
        for (_, items) in &mut groups {
            expand(snapshot, items, (open, expansion), &covered);
        }
    }
    groups.retain(|(_, members)| !members.is_empty());
    if SHELVED.contains(&section) {
        shelve(snapshot, &mut groups, expansion);
    }
    groups
}

fn scope_of<'a>(item: &Item<'a>) -> Option<&'a Scope> {
    match item {
        Item::Symbol(symbol) | Item::Member(symbol, _) => Some(&symbol.scope),
        Item::Document(document) | Item::Page(document, _) => Some(&document.scope),
        Item::Folder(_) => None,
    }
}

fn shelve(snapshot: &WorkspaceSnapshot, groups: &mut [Group<'_>], expansion: Expansion<'_>) {
    let items = || groups.iter().flat_map(|(_, items)| items);
    let scopes: BTreeSet<_> = items().filter_map(scope_of).collect();
    if scopes.len() < 2 {
        return;
    }
    for (title, items) in groups {
        let total = items.len();
        let mut owned: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for item in items.drain(..) {
            owned.entry(scope_of(&item)).or_default().push(item);
        }
        for (scope, held) in owned {
            let Some(scope) = scope else { continue };
            let name = labels::scope(scope, Some(snapshot));
            let key = [title.as_str(), &name].join("/");
            let mut names = held.iter().map(name_of);
            let is_active = names.any(|name| expansion.active == Some(name));
            let is_open = expansion.folders.get(&key).copied();
            let is_open = is_active || is_open.unwrap_or(total <= SMALL_OWNER);
            items.push(Item::Folder(Folder {
                key,
                title: name,
                count: held.len(),
                depth: 0,
                is_open,
            }));
            if is_open {
                items.extend(held.into_iter().map(|item| match item {
                    Item::Symbol(symbol) => Item::Member(symbol, 1),
                    Item::Document(document) => Item::Page(document, 1),
                    other => other,
                }));
            }
        }
    }
}

fn owns(id: &AnyEntityId, scope: &Scope) -> bool {
    match (id, scope) {
        (AnyEntityId::Project(id), Scope::Project(open)) => id == open,
        (AnyEntityId::Adviser(id), Scope::Adviser(open)) => id == open,
        (AnyEntityId::Loadout(id), Scope::Loadout(open)) => id == open,
        _ => false,
    }
}

#[derive(Default)]
struct Shelf<'a> {
    loose: Vec<Item<'a>>,
    nested: BTreeMap<(usize, String), Vec<Item<'a>>>,
}

impl<'a> Shelf<'a> {
    fn count(&self) -> usize {
        self.loose.len() + self.nested.values().map(Vec::len).sum::<usize>()
    }
}

fn name_of<'a>(item: &Item<'a>) -> &'a str {
    match item {
        Item::Symbol(symbol) | Item::Member(symbol, _) => symbol.id.as_str(),
        Item::Document(document) | Item::Page(document, _) => document.id.as_str(),
        Item::Folder(_) => "",
    }
}

fn tenet_order(kind: SymbolKind) -> usize {
    match kind {
        SymbolKind::Vision => 0,
        SymbolKind::Premise => 1,
        SymbolKind::Principle => 2,
        _ => 3,
    }
}

fn shelves<'a>(
    snapshot: &'a WorkspaceSnapshot,
    open: &Scope,
    covered: &BTreeSet<&FileId>,
) -> BTreeMap<Category, Shelf<'a>> {
    let areas = areas(snapshot);
    let mut shelves: BTreeMap<Category, Shelf<'a>> = BTreeMap::new();
    for document in &snapshot.documents {
        if document.scope == *open && !covered.contains(&document.id) {
            let shelf = shelves.entry(Category::of_document(document.kind));
            shelf.or_default().loose.push(Item::Page(document, 2));
        }
    }
    for symbol in &snapshot.symbols {
        if symbol.scope != *open || symbol.kind == SymbolKind::Module || owns(&symbol.id, open) {
            continue;
        }
        let category = Category::of_symbol(symbol.kind);
        let shelf = shelves.entry(category).or_default();
        let sub = match category {
            Category::Decisions => {
                let area = areas.get(&symbol.id).copied().unwrap_or_default();
                Some((0, area_title(area).to_owned()))
            }
            Category::Tenets => {
                let title = labels::symbol_kinds(symbol.kind).to_owned();
                Some((tenet_order(symbol.kind), title))
            }
            _ => None,
        };
        match sub {
            Some(key) => shelf
                .nested
                .entry(key)
                .or_default()
                .push(Item::Member(symbol, 3)),
            None => shelf.loose.push(Item::Member(symbol, 2)),
        }
    }
    shelves
}

fn expand<'a>(
    snapshot: &'a WorkspaceSnapshot,
    items: &mut Vec<Item<'a>>,
    (open, expansion): (&Scope, Expansion<'_>),
    covered: &BTreeSet<&FileId>,
) {
    let is_owner = |item: &Item<'_>| matches!(item, Item::Symbol(s) if owns(&s.id, open));
    let Some(index) = items.iter().position(is_owner) else {
        return;
    };
    let shelves = shelves(snapshot, open, covered);
    let total: usize = shelves.values().map(Shelf::count).sum();
    let owner = name_of(&items[index]);
    let folder = |names: &[&str], held: &[Item<'a>], count: usize| {
        let key = [&[owner], names].concat().join("/");
        let is_active = held
            .iter()
            .any(|item| expansion.active == Some(name_of(item)));
        let is_open = expansion.folders.get(&key).copied();
        Folder {
            title: names.last().copied().unwrap_or_default().to_owned(),
            count,
            depth: names.len() as u8,
            is_open: is_active || is_open.unwrap_or(total <= SMALL_OWNER),
            key,
        }
    };
    let mut members = Vec::new();
    for (category, shelf) in shelves {
        let count = shelf.count();
        let held = shelf.loose.iter().chain(shelf.nested.values().flatten());
        let held: Vec<_> = held.cloned().collect();
        let title = category.title();
        let parent = folder(&[title], &held, count);
        let is_open = parent.is_open;
        members.push(Item::Folder(parent));
        if !is_open {
            continue;
        }
        for ((_, name), items) in shelf.nested {
            let child = folder(&[title, &name], &items, items.len());
            let is_open = child.is_open;
            members.push(Item::Folder(child));
            if is_open {
                members.extend(items);
            }
        }
        members.extend(shelf.loose);
    }
    items.splice(index + 1..index + 1, members);
}

pub fn folder_icon(folder: &Folder) -> IconKind {
    if folder.is_open {
        IconKind::ChevronDown
    } else {
        IconKind::ChevronRight
    }
}
