use super::findings::finding_detail;
use super::peek::{Subject, note};
use super::visual::surface_at_cursor;
use crate::session::Session;
use crate::state::{Action, Pane, Section, Studio};
use awp_core::AnyEntityId;
use awp_ui::{
    Cursor, IconKind, NavKey, RelationLine, Theme, UiEvent, claim_pane, empty_state, entity_facts,
    harness_card, labels, open_source_button, relation_lines, relation_list, surface_facts,
    surface_source, tr_delivery, tr_relations, why_here,
};
use egui::{RichText, ScrollArea, Ui, Vec2};

const SCROLL: f32 = 48.0;

pub fn scrolled(keys: &[NavKey]) -> Vec2 {
    let steps = keys.iter().map(|key| match key {
        NavKey::Up => SCROLL,
        NavKey::Down => -SCROLL,
        NavKey::Home => f32::MAX / 4.0,
        NavKey::End => f32::MIN / 4.0,
        _ => 0.0,
    });
    Vec2::new(0.0, steps.sum())
}

pub fn inspector(
    ui: &mut Ui,
    studio: &mut Studio,
    keys: &[NavKey],
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let space = ui.max_rect();
    claim_pane(ui, Pane::Inspector.id(), space, tr_delivery!(details));
    if ui.input(|input| input.pointer.any_pressed()) && ui.rect_contains_pointer(space) {
        studio.pane = Pane::Inspector;
    }
    if keys.contains(&NavKey::Escape) {
        actions.push(Action::Focus(Pane::Workbench));
    }
    let shows_delivery = studio.shows_delivery();
    let finding = (studio.section == Section::Findings)
        .then(|| finding_detail(studio))
        .flatten();
    let is_page = studio.is_page();
    let mut cursor = std::mem::take(&mut studio.uses);
    let today = studio.today();
    let Some(session) = &studio.session else {
        return;
    };
    let surface = (studio.section == Section::Surfaces)
        .then(|| surface_at_cursor(session))
        .flatten();
    ScrollArea::vertical()
        .id_salt("inspector")
        .auto_shrink(false)
        .show(ui, |ui| {
            if let Some(Subject::Note(title, lines)) = &finding {
                note(ui, (title, lines), theme);
                return;
            }
            if is_page {
                let (title, hint) = (tr_delivery!(select_row), tr_delivery!(select_row_hint));
                empty_state(ui, IconKind::Info, title, hint, theme);
                return;
            }
            if shows_delivery && let Some(Ok(report)) = session.delivered() {
                ui.scroll_with_delta(scrolled(keys));
                let shown = (&session.snapshot, report);
                let why = why_here(ui, shown, &session.delivery, theme);
                let source = why.source;
                let source = source.and_then(|event| open_source_button(ui, event, theme));
                let event = source.or(why.event);
                actions.extend(event.map(Action::Ui));
            } else if let Some(harness) = session.opened_harness() {
                let event = harness_card(ui, &session.snapshot, harness, theme);
                actions.extend(event.map(Action::Ui));
            } else if let Some(document) = session.document() {
                let title = RichText::new(&document.title).size(14.0).strong();
                ui.label(title.color(theme.text));
                let scope = labels::scope(&document.scope, Some(&session.snapshot));
                let kind = labels::document_kind(document.kind);
                let tokens = format!(tr_delivery!(tokens_fmt), count = document.token_count);
                for line in [kind, &scope, &tokens, document.id.as_str()] {
                    ui.label(RichText::new(line).color(theme.text_dim));
                }
            } else if let Some(id) = studio.shown_entity() {
                entity_facts(ui, (&session.snapshot, &today), id, theme);
                let is_focused = studio.pane == Pane::Inspector;
                let walk = (keys, is_focused, &mut cursor);
                let event = relations(ui, session, id, walk, theme);
                actions.extend(event.map(Action::Ui));
            } else if let Some(surface) = surface {
                ui.scroll_with_delta(scrolled(keys));
                surface_facts(ui, (&session.snapshot, session.surfaces()), surface, theme);
                let source = surface_source(&session.snapshot, surface);
                let source = source.and_then(|event| open_source_button(ui, event, theme));
                actions.extend(source.map(Action::Ui));
            } else {
                let (title, hint) = (tr_delivery!(select_row), tr_delivery!(select_row_hint));
                empty_state(ui, IconKind::Info, title, hint, theme);
            }
        });
    studio.uses = cursor;
}

fn relations_of(session: &Session, id: &AnyEntityId) -> Vec<RelationLine> {
    let others = session.other_references(id);
    relation_lines(&session.snapshot, session.relations(), id, &others)
}

pub fn use_at_cursor(studio: &Studio) -> Option<UiEvent> {
    let session = studio.session.as_ref()?;
    if studio.shows_delivery() || studio.is_page() {
        return None;
    }
    let lines = relations_of(session, studio.shown_entity()?);
    lines.into_iter().find_map(|line| match line {
        RelationLine::Link(link) if studio.uses.is_at(&link.key) => Some(link.event),
        _ => None,
    })
}

pub fn relations(
    ui: &mut Ui,
    session: &Session,
    id: &AnyEntityId,
    (keys, is_focused, cursor): (&[NavKey], bool, &mut Cursor),
    theme: &Theme,
) -> Option<UiEvent> {
    if session.is_catching_up() {
        let text = RichText::new(tr_relations!(relations_wait)).size(11.5);
        ui.label(text.color(theme.text_dim));
    }
    let lines = relations_of(session, id);
    relation_list(ui, &lines, (keys, is_focused, cursor), theme)
}
