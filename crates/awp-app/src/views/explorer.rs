use super::tree::{Expansion, Item, folder_icon, groups, page_label};
use crate::scope::Filter;
use crate::session::Session;
use crate::state::{Action, CenterTab, Section, Studio};
use awp_core::{AnyEntityId, TermId, WorkspaceSnapshot};
use awp_ui::{
    IconKind, NavItem, Theme, UiEvent, avoid_hits, empty_state, icon_button, section_header,
    sidebar_nav_row, symbol_hint, symbol_row, tr, tr_remote, tr_views,
};
use egui::{RichText, ScrollArea, Ui, Vec2};
use std::collections::HashMap;

const ROW_HEIGHT: f32 = 28.0;

type Counts<'a> = HashMap<&'a TermId, usize>;

fn trailing(snapshot: &WorkspaceSnapshot, hits: &Counts<'_>, id: &AnyEntityId) -> Option<String> {
    let count = match id {
        AnyEntityId::Skill(id) => snapshot.compiled_skill(id)?.budget.total_tokens,
        AnyEntityId::Term(id) => hits.get(id).copied().unwrap_or_default(),
        AnyEntityId::Workflow(id) => snapshot.workflow(id)?.steps.len(),
        AnyEntityId::Loadout(id) => snapshot.loadout_skills([snapshot.loadout(id)?]).len(),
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
                if studio.tab == CenterTab::Visual
                    && let Some(session) = &mut studio.session
                {
                    session.clear_selection();
                }
            }
        }
    });
}

pub fn explorer(
    ui: &mut Ui,
    session: &mut Session,
    (section, filter): (Section, &Filter),
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let follow = std::mem::take(&mut session.follow_selection);
    let open = session.open_scope();
    let active = session
        .document()
        .map(|document| document.id.as_str())
        .or_else(|| session.selected().map(AnyEntityId::as_str));
    let expansion = Expansion {
        open: open.as_ref(),
        folders: &session.folders,
        active,
    };
    let visible = groups(&session.snapshot, (section, filter), expansion);
    let items = visible.iter().flat_map(|(_, members)| members);
    let count = items.map(|item| match item {
        Item::Symbol(_) | Item::Document(_) => 1,
        Item::Folder(folder) if folder.depth == 0 => folder.count,
        _ => 0,
    });
    let count = count.sum();
    section_header(ui, section.icon(), section.title(), Some(count), theme);
    if visible.is_empty() {
        if !filter.is_open()
            && !groups(&session.snapshot, (section, &Filter::default()), expansion).is_empty()
        {
            empty_state(
                ui,
                section.icon(),
                tr_views!(hidden_by_filter),
                tr_views!(clear_filter_hint),
                theme,
            );
            ui.vertical_centered(|ui| {
                if ui.button(tr_views!(clear_filter)).clicked() {
                    actions.push(Action::Filter(Filter::default()));
                }
            });
        } else {
            empty_state(ui, section.icon(), tr!(no_items), tr!(no_items_hint), theme);
        }
        return;
    }
    let hits = avoid_hits(&session.snapshot).into_iter();
    let hits: Counts<'_> = hits.map(|(id, hits)| (id, hits.len())).collect();
    let mut toggled = None;
    ScrollArea::vertical()
        .id_salt(section.title())
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let titled = visible.len() > 1
                || matches!(
                    section,
                    Section::Skills | Section::Decisions | Section::Advisers
                );
            for (title, members) in visible {
                if titled {
                    ui.add_space(6.0);
                    ui.label(RichText::new(title).size(11.0).color(theme.text_faint));
                }
                for item in members {
                    if let Item::Folder(folder) = &item {
                        let entry = (folder.key.as_str(), folder_icon(folder), &*folder.title);
                        let count = Some(if folder.has_active && !folder.is_open {
                            format!("● {}", folder.count)
                        } else {
                            folder.count.to_string()
                        });
                        if member(ui, entry, (false, folder.depth, count), theme).clicked() {
                            toggled = Some((folder.key.clone(), !folder.is_open));
                        }
                        continue;
                    }
                    let event = row(ui, session, (&item, &hits), follow, theme);
                    actions.extend(event.map(Action::Ui));
                }
            }
        });
    if let Some((key, is_open)) = toggled {
        session.folders.insert(key, is_open);
    }
}

fn row(
    ui: &mut Ui,
    session: &Session,
    (item, hits): (&Item<'_>, &Counts<'_>),
    follow: bool,
    theme: &Theme,
) -> Option<UiEvent> {
    let active = match item {
        Item::Symbol(symbol) | Item::Member(symbol, _) => session.selected() == Some(&symbol.id),
        Item::Document(document) | Item::Page(document, _) => {
            session.document().map(|open| &open.id) == Some(&document.id)
        }
        Item::Folder(_) => false,
    };
    let size = Vec2::new(ui.available_width(), ROW_HEIGHT);
    let place = egui::Rect::from_min_size(ui.cursor().min, size);
    if !ui.is_rect_visible(place) && !(active && follow) {
        ui.allocate_space(size);
        return None;
    }
    let (response, event) = match item {
        Item::Symbol(symbol) => {
            let count = trailing(&session.snapshot, hits, &symbol.id);
            let row = symbol_row(ui, symbol, active, count.as_deref(), theme);
            (row, UiEvent::Select(symbol.id.clone()))
        }
        Item::Member(symbol, depth) => {
            let icon = IconKind::for_symbol(symbol.kind);
            let entry = (symbol.id.as_str(), icon, symbol.label());
            let count = trailing(&session.snapshot, hits, &symbol.id);
            let row = member(ui, entry, (active, *depth, count), theme);
            let row = symbol_hint(row, symbol);
            (row, UiEvent::Select(symbol.id.clone()))
        }
        Item::Document(document) | Item::Page(document, _) => {
            let depth = match item {
                Item::Page(_, depth) => *depth,
                _ => 0,
            };
            let label = page_label(document);
            let entry = (document.id.as_str(), IconKind::Document, &*label);
            let row = member(ui, entry, (active, depth, None), theme)
                .on_hover_text(&document.relative_path);
            (row, UiEvent::OpenDocument(document.id.clone()))
        }
        Item::Folder(_) => return None,
    };
    if active && follow {
        response.scroll_to_me(None);
    }
    response.clicked().then_some(event)
}

fn member(
    ui: &mut Ui,
    (id, icon, label): (&str, IconKind, &str),
    (active, indent, trailing): (bool, u8, Option<String>),
    theme: &Theme,
) -> egui::Response {
    let id = ui.make_persistent_id(("member", id));
    let item = NavItem {
        icon,
        label,
        trailing,
        active,
        indent,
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
