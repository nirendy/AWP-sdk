use super::findings::finding_count;
use super::tree::{Expansion, Item, groups, listed_count, owned_scope, page_label};
use crate::scope::Filter;
use crate::session::Session;
use crate::state::{Place, Section, Studio};
use awp_core::{
    AnyEntityId, FileId, Scope, SymbolInfo, TermId, WorkspaceSnapshot, software_patch_findings,
};
use awp_ui::{IconKind, Retiring, Standing, Stop, labels, tr_relations};
use std::collections::{HashMap, HashSet};

const LONG_SECTION: usize = 60;

pub type Hits = HashMap<TermId, usize>;

#[derive(Clone)]
pub enum Target {
    Place(Place),
    Section(Section),
    Folder,
    Symbol(AnyEntityId),
    Document(FileId),
    Harness(String),
    Hidden,
}

pub struct Row {
    pub stop: Stop,
    pub icon: IconKind,
    pub label: String,
    pub trailing: Option<String>,
    pub hint: String,
    pub is_active: bool,
    pub target: Target,
}

pub enum Line {
    Row(Row),
    Label(String),
}

impl Line {
    pub fn row(&self) -> Option<&Row> {
        match self {
            Self::Row(row) => Some(row),
            Self::Label(_) => None,
        }
    }
}

pub fn place_key(place: Place) -> String {
    ["place", place.title()].join("/")
}

pub fn section_key(section: Section) -> String {
    ["section", section.title()].join("/")
}

pub fn places(studio: &Studio) -> Vec<Row> {
    let session = studio.session.as_ref();
    let changes = session.map_or(0, |open| open.dirty().len() + open.proposals().len());
    let findings = finding_count(studio);
    let place = studio.browsed().place();
    let rows = Place::ALL.into_iter().map(|item| {
        let count = match item {
            Place::Findings => findings,
            Place::Changes => changes,
            _ => 0,
        };
        Row {
            stop: Stop {
                key: place_key(item),
                depth: 0,
                is_open: None,
            },
            icon: item.icon(),
            label: item.title().to_owned(),
            trailing: (count > 0).then(|| count.to_string()),
            hint: item.question().to_owned(),
            is_active: item == place,
            target: Target::Place(item),
        }
    });
    rows.collect()
}

fn status_note(standing: &Standing<'_>) -> Option<String> {
    use awp_core::ApprovalGroup::{InForce, NoStatus};
    let is_notable = !matches!(standing.group, InForce | NoStatus);
    is_notable.then(|| standing.status.to_owned())
}

fn trailing(
    (snapshot, retiring): (&WorkspaceSnapshot, Retiring<'_>),
    hits: &Hits,
    id: &AnyEntityId,
) -> Option<String> {
    let standing = Standing::of(snapshot, id);
    if let AnyEntityId::SoftwarePatch(id) = id {
        let patches = software_patch_findings(snapshot, retiring.today, retiring.falsified);
        if patches.iter().any(|patch| patch.id == *id) {
            return Some(tr_relations!(ready_to_retire).to_owned());
        }
    }
    if standing.is_some_and(|standing| standing.is_overdue(retiring.today)) {
        return Some(tr_relations!(review_overdue).to_owned());
    }
    let count = match id {
        AnyEntityId::Skill(id) => snapshot.compiled_skill(id)?.budget.total_tokens,
        AnyEntityId::Term(id) => hits.get(id).copied().unwrap_or_default(),
        AnyEntityId::Workflow(id) => snapshot.workflow(id)?.steps.len(),
        AnyEntityId::Loadout(id) => snapshot.loadout_skills([snapshot.loadout(id)?]).len(),
        AnyEntityId::Guard(id) => {
            let mut guards = snapshot.guards.iter();
            let guard = guards.find(|item| item.id == *id)?;
            let status = labels::tenet_status(guard.status);
            return Some([status, labels::guard_mode(&guard.mode)].join(" · "));
        }
        AnyEntityId::Vision(id) => {
            let vision = snapshot.vision(id)?;
            return status_note(&standing?).or_else(|| vision.review_when.clone());
        }
        AnyEntityId::Premise(_)
        | AnyEntityId::Principle(_)
        | AnyEntityId::Decision(_)
        | AnyEntityId::SoftwarePatch(_) => return status_note(&standing?),
        _ => return None,
    };
    Some(count.to_string())
}

struct Builder<'a> {
    session: &'a Session,
    filter: &'a Filter,
    hits: &'a Hits,
    active: Option<&'a str>,
    is_global: bool,
    owners: HashSet<&'a Scope>,
    open: Option<Scope>,
    today: String,
}

pub fn tree_lines(studio: &Studio, session: &Session, hits: &Hits) -> Vec<Line> {
    let active = session
        .document()
        .map(|document| document.id.as_str())
        .or_else(|| session.selected().map(AnyEntityId::as_str));
    let active = active.or_else(|| session.opened_harness().map(|item| item.id.as_str()));
    let symbols = session.snapshot.symbols.iter();
    let symbols = symbols.filter(|symbol| owned_scope(&symbol.id).as_ref() != Some(&symbol.scope));
    let documents = session.snapshot.documents.iter().map(|item| &item.scope);
    let builder = Builder {
        session,
        filter: &studio.filter,
        hits,
        active,
        is_global: studio.section == Section::Global,
        owners: symbols
            .map(|symbol| &symbol.scope)
            .chain(documents)
            .collect(),
        open: session.open_scope(),
        today: studio.today(),
    };
    let place = studio.browsed().place();
    if place.is_page() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    let mut hidden = 0;
    for &section in place.sections() {
        hidden += builder.section(studio, section, &mut lines);
    }
    if hidden > 0 {
        lines.push(Line::Row(Row {
            stop: Stop {
                key: "hidden".to_owned(),
                depth: 0,
                is_open: None,
            },
            icon: IconKind::Filter,
            label: labels::hidden(hidden),
            trailing: None,
            hint: String::new(),
            is_active: false,
            target: Target::Hidden,
        }));
    }
    lines
}

impl Builder<'_> {
    fn is_here(&self, section: Section) -> bool {
        (section == Section::Global) == self.is_global
    }

    fn expansion(&self) -> Expansion<'_> {
        Expansion {
            open: self.open.as_ref(),
            folders: &self.session.folders,
            active: self.active,
        }
    }

    fn section(&self, studio: &Studio, section: Section, lines: &mut Vec<Line>) -> usize {
        let key = section_key(section);
        let (shown, total) = listed_count(self.session, section, self.filter);
        let is_leaf = total == 0 || section == Section::Surfaces;
        let is_first = section.place().sections().first() == Some(&section);
        let is_open = self.session.folders.get(&key).copied();
        let is_open = is_open.unwrap_or(is_first || total <= LONG_SECTION);
        let start = lines.len();
        if is_open && !is_leaf {
            self.members(section, lines);
        }
        let holds_active = studio.section == section && !self.session.is_empty_handed();
        let count = match shown == total {
            true => total.to_string(),
            false => format!(
                awp_ui::tr_views!(filtered_count_fmt),
                filtered = shown,
                total = total
            ),
        };
        let trailing = match (is_leaf, holds_active && !is_open) {
            (true, _) => (section != Section::WhatIf).then_some(count),
            (false, true) => Some(format!("● {count}")),
            (false, false) => Some(count),
        };
        let row = Row {
            stop: Stop {
                key,
                depth: 0,
                is_open: (!is_leaf).then_some(is_open),
            },
            icon: section.icon(),
            label: section.title().to_owned(),
            trailing,
            hint: String::new(),
            is_active: studio.section == section && self.session.is_empty_handed(),
            target: Target::Section(section),
        };
        lines.insert(start, Line::Row(row));
        match section {
            Section::Global | Section::Surfaces => 0,
            _ => total - shown,
        }
    }

    fn members(&self, section: Section, lines: &mut Vec<Line>) {
        if section == Section::Harnesses {
            lines.extend(self.harnesses());
            return;
        }
        let snapshot = &self.session.snapshot;
        let groups = groups(snapshot, (section, self.filter), self.expansion());
        let is_titled = groups.len() > 1
            || matches!(
                section,
                Section::Skills | Section::Decisions | Section::Advisers
            );
        for (title, items) in groups {
            if is_titled {
                lines.push(Line::Label(title));
            }
            let rows = items.iter().map(|item| self.item(section, item));
            lines.extend(rows.map(Line::Row));
        }
    }

    fn harnesses(&self) -> impl Iterator<Item = Line> {
        let harnesses = self.session.snapshot.harnesses.iter();
        let kept = harnesses.filter(|item| self.filter.holds(&item.id, &Scope::Workspace));
        kept.map(|item| {
            let files = item
                .instruction_files
                .as_deref()
                .unwrap_or_default()
                .join(", ");
            Line::Row(Row {
                stop: Stop {
                    key: ["harness", &item.id].join("/"),
                    depth: 1,
                    is_open: None,
                },
                icon: IconKind::Bolt,
                label: item.name.clone(),
                trailing: None,
                hint: files,
                is_active: self.active == Some(&*item.id),
                target: Target::Harness(item.id.clone()),
            })
        })
    }

    fn item(&self, section: Section, item: &Item<'_>) -> Row {
        match item {
            Item::Folder(folder) => Row {
                stop: Stop {
                    key: folder.key.clone(),
                    depth: folder.depth + 1,
                    is_open: Some(folder.is_open),
                },
                icon: IconKind::Folder,
                label: folder.title.clone(),
                trailing: Some(match folder.has_active && !folder.is_open {
                    true => format!("● {}", folder.count),
                    false => folder.count.to_string(),
                }),
                hint: String::new(),
                is_active: false,
                target: Target::Folder,
            },
            Item::Symbol(symbol) => self.symbol(section, symbol, 1),
            Item::Member(symbol, depth) => self.symbol(section, symbol, depth + 1),
            Item::Document(document) => self.document(section, document, 1),
            Item::Page(document, depth) => self.document(section, document, depth + 1),
        }
    }

    fn symbol(&self, section: Section, symbol: &SymbolInfo, depth: u8) -> Row {
        let snapshot = &self.session.snapshot;
        let retiring = Retiring {
            today: &self.today,
            falsified: self.session.falsified.as_ref(),
        };
        let owned = owned_scope(&symbol.id);
        let owned = owned.filter(|scope| {
            depth == 1 && Section::owning(scope) == Some(section) && self.owners.contains(scope)
        });
        let is_open = owned.map(|scope| self.expansion().is_open(&scope));
        Row {
            stop: Stop {
                key: match is_open {
                    Some(_) => symbol.id.to_string(),
                    None => [section.title(), symbol.id.as_str()].join("|"),
                },
                depth,
                is_open,
            },
            icon: IconKind::for_symbol(symbol.kind),
            label: symbol.label().to_owned(),
            trailing: trailing((snapshot, retiring), self.hits, &symbol.id),
            hint: symbol.summary.clone(),
            is_active: self.is_here(section) && self.active == Some(symbol.id.as_str()),
            target: Target::Symbol(symbol.id.clone()),
        }
    }

    fn document(&self, section: Section, document: &awp_core::RuleDocument, depth: u8) -> Row {
        Row {
            stop: Stop {
                key: [section.title(), document.id.as_str()].join("|"),
                depth,
                is_open: None,
            },
            icon: IconKind::Document,
            label: page_label(document),
            trailing: None,
            hint: document.relative_path.clone(),
            is_active: self.is_here(section) && self.active == Some(document.id.as_str()),
            target: Target::Document(document.id.clone()),
        }
    }
}
