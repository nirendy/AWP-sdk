use crate::scope::ScopeFilter;
use crate::session::{Session, avoid_hits};
use crate::state::{Action, Section, Studio};
use awp_core::{
    AnyEntityId, DocumentKind, RuleDocument, Scope, SkillKind, SymbolInfo, SymbolKind,
    WorkspaceSnapshot,
};
use awp_ui::{
    IconKind, NavItem, Theme, UiEvent, empty_state, icon_button, labels, section_header,
    sidebar_nav_row, symbol_row, tr, tr_remote,
};
use egui::{RichText, ScrollArea, Ui, Vec2};
use std::collections::BTreeMap;

const ROW_HEIGHT: f32 = 28.0;

const SKILL_KINDS: [SkillKind; 6] = [
    SkillKind::Rule,
    SkillKind::Workflow,
    SkillKind::Prompt,
    SkillKind::Router,
    SkillKind::Reference,
    SkillKind::Template,
];

const DOCUMENT_KINDS: [DocumentKind; 8] = [
    DocumentKind::StandingRule,
    DocumentKind::WorkflowDoc,
    DocumentKind::Rubric,
    DocumentKind::Soul,
    DocumentKind::Budget,
    DocumentKind::PatchSeries,
    DocumentKind::CatalogManifest,
    DocumentKind::SkillMarkdown,
];

const DEFINITIONS: [Section; 7] = [
    Section::Tenets,
    Section::Glossary,
    Section::Guards,
    Section::Workflows,
    Section::Skills,
    Section::Loadouts,
    Section::Overlays,
];

#[derive(Debug, Clone, Copy)]
pub enum Item<'a> {
    Symbol(&'a SymbolInfo),
    Document(&'a RuleDocument),
    Member(&'a SymbolInfo),
}

type Group<'a> = (&'static str, Vec<Item<'a>>);

pub fn groups<'a>(
    snapshot: &'a WorkspaceSnapshot,
    (section, filter): (Section, ScopeFilter),
    open: Option<&Scope>,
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
                (labels::skill_kind(kind), members)
            };
            SKILL_KINDS.map(group).into()
        }
        Section::Global => {
            let kinds = DEFINITIONS.into_iter().flat_map(Section::kinds);
            let group = |&(kind, title): &(SymbolKind, _)| {
                let members = shown(&|symbol| symbol.kind == kind && symbol.scope == Scope::Global);
                (title, members)
            };
            kinds.map(group).collect()
        }
        _ => {
            let kinds = section.kinds().iter();
            kinds
                .map(|&(kind, title)| (title, shown(&|symbol| symbol.kind == kind)))
                .collect()
        }
    };
    for kind in DOCUMENT_KINDS {
        let documents = snapshot.documents.iter();
        let documents = documents
            .filter(|item| item.kind == kind && section.lists(item) && filter.holds(&item.scope));
        let title = match kind {
            DocumentKind::WorkflowDoc => tr_remote!(workflow_files),
            _ => labels::document_kind(kind),
        };
        groups.push((title, documents.map(Item::Document).collect()));
    }
    if let Some(open) = open.filter(|open| Section::owning(open) == Some(section)) {
        for (_, items) in &mut groups {
            expand(snapshot, items, open);
        }
    }
    groups.retain(|(_, members)| !members.is_empty());
    groups
}

fn owns(id: &AnyEntityId, scope: &Scope) -> bool {
    match (id, scope) {
        (AnyEntityId::Project(id), Scope::Project(open)) => id == open,
        (AnyEntityId::Adviser(id), Scope::Adviser(open)) => id == open,
        (AnyEntityId::Loadout(id), Scope::Loadout(open)) => id == open,
        _ => false,
    }
}

fn expand<'a>(snapshot: &'a WorkspaceSnapshot, items: &mut Vec<Item<'a>>, open: &Scope) {
    let is_owner = |item: &Item<'_>| matches!(item, Item::Symbol(s) if owns(&s.id, open));
    let Some(index) = items.iter().position(is_owner) else {
        return;
    };
    let documents = snapshot
        .documents
        .iter()
        .filter(|item| item.scope == *open && item.kind != DocumentKind::SkillMarkdown);
    let symbols = snapshot.symbols.iter().filter(|symbol| {
        symbol.scope == *open && symbol.kind != SymbolKind::Module && !owns(&symbol.id, open)
    });
    let members: Vec<_> = documents
        .map(Item::Document)
        .chain(symbols.map(Item::Member))
        .collect();
    items.splice(index + 1..index + 1, members);
}

fn trailing(snapshot: &WorkspaceSnapshot, id: &AnyEntityId) -> Option<String> {
    let count = match id {
        AnyEntityId::Skill(id) => snapshot.compiled_skill(id)?.budget.total_tokens,
        AnyEntityId::Term(id) => avoid_hits(snapshot, snapshot.term(id)?).count(),
        AnyEntityId::Workflow(id) => snapshot.workflow(id)?.steps.len(),
        AnyEntityId::Loadout(id) => snapshot.loadout(id)?.skills.len(),
        _ => return None,
    };
    Some(count.to_string())
}

pub fn section_rail(ui: &mut Ui, studio: &mut Studio, theme: &Theme) {
    let session = studio.session.as_ref();
    let has_scopes = session.is_some_and(|session| session.manifest().is_some());
    ui.vertical_centered(|ui| {
        for section in Section::ALL {
            if section.is_scope() && !has_scopes {
                continue;
            }
            let active = studio.section == section;
            if icon_button(ui, section.icon(), 34.0, active, section.title(), theme).clicked() {
                studio.section = section;
            }
        }
    });
}

pub fn explorer(
    ui: &mut Ui,
    session: &mut Session,
    scope: (Section, ScopeFilter),
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let section = scope.0;
    let open = session.open_scope();
    let groups = groups(&session.snapshot, scope, open.as_ref());
    let is_counted = |item: &&Item<'_>| match item {
        Item::Symbol(_) => true,
        Item::Document(document) => section.lists(document),
        Item::Member(_) => false,
    };
    let items = groups.iter().flat_map(|(_, members)| members);
    let count = items.filter(is_counted).count();
    section_header(ui, section.icon(), section.title(), Some(count), theme);
    if groups.is_empty() {
        empty_state(ui, section.icon(), tr!(no_items), tr!(no_items_hint), theme);
        return;
    }
    let follow = std::mem::take(&mut session.follow_selection);
    ScrollArea::vertical()
        .id_salt(section.title())
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let titled = groups.len() > 1 || section == Section::Skills;
            for (title, members) in groups {
                if titled {
                    ui.add_space(6.0);
                    ui.label(RichText::new(title).size(11.0).color(theme.text_faint));
                }
                for item in members {
                    let is_nested = !is_counted(&&item);
                    let event = row(ui, session, (item, is_nested), follow, theme);
                    actions.extend(event.map(Action::Ui));
                }
            }
        });
}

fn row(
    ui: &mut Ui,
    session: &Session,
    (item, is_nested): (Item<'_>, bool),
    follow: bool,
    theme: &Theme,
) -> Option<UiEvent> {
    let active = match item {
        Item::Symbol(symbol) | Item::Member(symbol) => session.selected() == Some(&symbol.id),
        Item::Document(document) => session.document().map(|open| &open.id) == Some(&document.id),
    };
    let size = Vec2::new(ui.available_width(), ROW_HEIGHT);
    let place = egui::Rect::from_min_size(ui.cursor().min, size);
    if !ui.is_rect_visible(place) && !(active && follow) {
        ui.allocate_space(size);
        return None;
    }
    let (response, event) = match item {
        Item::Symbol(symbol) => {
            let count = trailing(&session.snapshot, &symbol.id);
            let row = symbol_row(ui, symbol, active, count.as_deref(), theme);
            (row, UiEvent::Select(symbol.id.clone()))
        }
        Item::Member(symbol) => {
            let icon = IconKind::for_symbol(symbol.kind);
            let entry = (symbol.id.as_str(), icon, symbol.symbol.as_str());
            (
                member(ui, entry, (active, is_nested), theme),
                UiEvent::Select(symbol.id.clone()),
            )
        }
        Item::Document(document) => {
            let entry = (
                document.id.as_str(),
                IconKind::Document,
                document.title.as_str(),
            );
            let row = member(ui, entry, (active, is_nested), theme)
                .on_hover_text(&document.relative_path);
            (row, UiEvent::OpenDocument(document.id.clone()))
        }
    };
    if active && follow {
        response.scroll_to_me(None);
    }
    response.clicked().then_some(event)
}

fn member(
    ui: &mut Ui,
    (id, icon, label): (&str, IconKind, &str),
    (active, is_nested): (bool, bool),
    theme: &Theme,
) -> egui::Response {
    let id = ui.make_persistent_id(("member", id));
    let item = NavItem {
        icon,
        label,
        trailing: None,
        active,
        indent: u8::from(is_nested),
    };
    sidebar_nav_row(ui, id, item, theme)
}

pub fn empty_workspace(ui: &mut Ui, session: &Session, is_syncing: bool, theme: &Theme) {
    let (title, hint) = match (session.manifest(), is_syncing) {
        (None, _) => (tr!(no_files), tr!(no_files_hint)),
        (Some(_), true) => (tr_remote!(first_sync), tr_remote!(first_sync_hint)),
        (Some(_), false) => (tr_remote!(nothing_synced), tr_remote!(nothing_synced_hint)),
    };
    empty_state(ui, IconKind::Folder, title, hint, theme);
}
