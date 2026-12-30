use super::findings::finding_detail;
use super::peek::{Subject, note};
use crate::session::Session;
use crate::state::{Action, Pane, Section, Studio};
use awp_ui::{
    Cursor, IconKind, NavKey, Step, Stop, Theme, TreeItem, UiEvent, claim_pane, empty_state,
    entity_facts, harness_card, labels, open_source_button, tr_delivery, tree_row, why_here,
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
    let Some(session) = &studio.session else {
        return;
    };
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
                let event = why_here(ui, shown, &session.delivery, theme);
                let event = event.and_then(|event| open_source_button(ui, event, theme));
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
            } else if let Some(id) = session.selected() {
                entity_facts(ui, &session.snapshot, id, theme);
                let is_focused = studio.pane == Pane::Inspector;
                uses(ui, session, (keys, is_focused, &mut cursor), theme, actions);
            } else {
                let (title, hint) = (tr_delivery!(select_row), tr_delivery!(select_row_hint));
                empty_state(ui, IconKind::Info, title, hint, theme);
            }
        });
    studio.uses = cursor;
}

struct Use {
    label: String,
    note: String,
    icon: IconKind,
    event: UiEvent,
}

fn found_uses(session: &Session) -> Vec<Use> {
    let spans = session.references().into_iter();
    let uses = spans.map(|span| {
        let place = format!(
            tr_delivery!(location_fmt),
            path = span.file,
            line = span.start_line
        );
        let around = session.enclosing(&span);
        Use {
            label: around.map_or_else(|| span.file.to_string(), |item| item.label().to_owned()),
            icon: around.map_or(IconKind::Document, |item| IconKind::for_symbol(item.kind)),
            note: place,
            event: UiEvent::OpenSource {
                id: around.map_or(String::new(), |item| item.id.to_string()),
                span,
            },
        }
    });
    uses.collect()
}

fn uses(
    ui: &mut Ui,
    session: &Session,
    (keys, is_focused, cursor): (&[NavKey], bool, &mut Cursor),
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let found = found_uses(session);
    ui.add_space(8.0);
    let title = format!("{} · {}", tr_delivery!(used_by), found.len());
    ui.label(RichText::new(title).size(12.5).strong().color(theme.text));
    if found.is_empty() {
        ui.label(RichText::new(tr_delivery!(not_used)).color(theme.text_dim));
        return;
    }
    let stops: Vec<_> = (0..found.len())
        .map(|place| Stop {
            key: place.to_string(),
            depth: 0,
            is_open: None,
        })
        .collect();
    for key in keys {
        if let Some(Step::Open(key)) = cursor.step(*key, &stops)
            && let Some(item) = key.parse::<usize>().ok().and_then(|at| found.get(at))
        {
            actions.push(Action::Ui(item.event.clone()));
        }
    }
    cursor.settle(&stops);
    let follow = cursor.take_follow();
    ui.spacing_mut().item_spacing.y = 1.0;
    for (place, item) in found.iter().enumerate() {
        let is_here = cursor.is_at(&place.to_string());
        let row = TreeItem {
            icon: item.icon,
            label: &item.label,
            trailing: Some(&item.note),
            depth: 0,
            is_open: None,
            is_active: false,
            is_focused: is_here && is_focused,
            is_strong: false,
        };
        let id = ui.make_persistent_id(("use", place));
        let response = tree_row(ui, id, row, theme).response;
        if is_here && follow {
            response.scroll_to_me(None);
        }
        if response.on_hover_text(&item.note).clicked() {
            actions.push(Action::Ui(item.event.clone()));
        }
    }
}
