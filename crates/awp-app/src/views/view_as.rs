use super::menu::arrows;
use crate::commands::Command;
use crate::scope::{Filter, Relation, Subject};
use crate::state::{Action, Picker, Section, Studio};
use awp_core::{AnyEntityId, Scope, WorkspaceSnapshot};
use awp_ui::{
    Anchor, IconKind, NavKey, Stop, TREE_ROW, Theme, TreeItem, chrome_button, empty_state,
    icon_button, pill_button, search_field, tr_delivery, tr_remote, tr_views, tree_row,
};
use egui::{Align, Id, Layout, Popup, PopupCloseBehavior, RichText, ScrollArea, Ui, Vec2};

const WIDTH: f32 = 340.0;
const HEIGHT: f32 = 380.0;
const SHORTEST: f32 = 80.0;
const REST: f32 = 270.0;
const CRAMPED: f32 = 251.0;
const CRAMPED_REST: f32 = 151.0;
const FRAME: f32 = 14.0;

struct Choice {
    key: String,
    icon: IconKind,
    label: String,
    note: String,
    subject: Option<Subject>,
}

pub fn view_popup() -> Id {
    Id::unique("awp-view-as")
}

pub fn list_height(screen: f32) -> f32 {
    match screen < CRAMPED {
        true => (screen - CRAMPED_REST).clamp(TREE_ROW, SHORTEST),
        false => (screen - REST).clamp(SHORTEST, HEIGHT),
    }
}

fn choice(icon: IconKind, label: &str, note: &str, subject: Option<Subject>) -> Choice {
    Choice {
        key: format!("{subject:?}"),
        icon,
        label: label.to_owned(),
        note: note.to_owned(),
        subject,
    }
}

fn choices(snapshot: &WorkspaceSnapshot) -> Vec<(&'static str, Vec<Choice>)> {
    let symbols = |section: Section| {
        let kinds = section.kinds();
        let symbols = snapshot.symbols.iter();
        let symbols = symbols.filter(|symbol| kinds.iter().any(|(kind, _)| *kind == symbol.kind));
        let choices = symbols.filter_map(|symbol| {
            let subject = match &symbol.id {
                AnyEntityId::Project(id) => Subject::Scope(Scope::Project(id.clone())),
                AnyEntityId::Adviser(id) => Subject::Scope(Scope::Adviser(id.clone())),
                AnyEntityId::Loadout(id) => Subject::Scope(Scope::Loadout(id.clone())),
                AnyEntityId::Profile(id) => Subject::Profile(id.clone()),
                _ => return None,
            };
            let slug = Some(symbol.symbol.as_str()).filter(|slug| *slug != symbol.label());
            let slug = slug.unwrap_or_default();
            Some(choice(section.icon(), symbol.label(), slug, Some(subject)))
        });
        let mut choices: Vec<_> = choices.collect();
        choices.sort_by_key(|choice| choice.label.to_lowercase());
        (section.title(), choices)
    };
    let whole = choice(IconKind::Folder, tr_delivery!(view_whole), "", None);
    let global = Some(Subject::Scope(Scope::Global));
    let global = choice(IconKind::Globe, tr_remote!(scope_global), "", global);
    let harnesses = snapshot.harnesses.iter().map(|item| {
        let subject = Subject::Harness(item.id.clone());
        choice(IconKind::Bolt, &item.name, "", Some(subject))
    });
    vec![
        ("", vec![whole, global]),
        symbols(Section::Projects),
        symbols(Section::Advisers),
        symbols(Section::Profiles),
        (Section::Harnesses.title(), harnesses.collect()),
        symbols(Section::Loadouts),
    ]
}

fn name(snapshot: &WorkspaceSnapshot, filter: &Filter) -> String {
    let subjects = filter.subjects();
    let mut names = subjects.iter();
    match (names.next(), names.next()) {
        (None, _) => tr_delivery!(view_whole).to_owned(),
        (Some(only), None) => match only {
            Subject::Scope(Scope::Project(id)) => awp_ui::part_name(snapshot, id.as_str()),
            Subject::Scope(Scope::Adviser(id)) => awp_ui::part_name(snapshot, id.as_str()),
            Subject::Scope(Scope::Loadout(id)) => awp_ui::part_name(snapshot, id.as_str()),
            Subject::Scope(_) => tr_remote!(scope_global).to_owned(),
            Subject::Profile(id) => awp_ui::part_name(snapshot, id.as_str()),
            Subject::Harness(id) => awp_ui::part_name(snapshot, id),
        },
        _ => format!(tr_delivery!(view_count_fmt), count = subjects.len()),
    }
}

pub fn view_as(
    ui: &mut Ui,
    studio: &mut Studio,
    width: f32,
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let Some(session) = &studio.session else {
        return;
    };
    let snapshot = &session.snapshot;
    let filter = &studio.filter;
    let label = format!(
        tr_delivery!(view_as_fmt),
        view = tr_delivery!(view_as),
        name = name(snapshot, filter)
    );
    let button = chrome_button(ui, (Some(IconKind::Vision), &label), (true, width), theme);
    let button = match Command::ChooseView.shortcuts().first() {
        Some(key) => button.on_hover_text(ui.ctx().format_shortcut(key)),
        None => button,
    };
    if button.clicked() {
        studio.picker = Picker::default();
    }
    let picker = &mut studio.picker;
    Popup::menu(&button)
        .id(view_popup())
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| picker_rows(ui, (snapshot, filter), picker, theme, actions));
    let place = button.rect;
    let shown = ui.add_enabled_ui(!filter.is_open(), |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (relation, label, hint) in [
            (
                Relation::Receives,
                tr_delivery!(receives),
                tr_delivery!(receives_hint),
            ),
            (Relation::Owns, tr_delivery!(owns), tr_delivery!(owns_hint)),
        ] {
            let is_chosen = !filter.is_open() && filter.relation() == relation;
            if pill_button(ui, None, label, is_chosen, theme)
                .on_hover_text(hint)
                .clicked()
            {
                actions.push(Action::Filter(filter.related(relation, snapshot)));
            }
        }
    });
    let place = place.union(shown.response.rect);
    studio.anchors.mark(Anchor::ViewAsBar, place);
}

fn picker_rows(
    ui: &mut Ui,
    (snapshot, filter): (&WorkspaceSnapshot, &Filter),
    picker: &mut Picker,
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let screen = ui.ctx().content_rect().size();
    let width = WIDTH.min(screen.x - FRAME);
    ui.set_width(width);
    let (step, enter, adds) = arrows(ui);
    let hint = tr_delivery!(view_search);
    let field = search_field(ui, &mut picker.search, hint, width - 16.0, theme);
    if !field.has_focus() {
        field.request_focus();
    }
    let search = picker.search.trim().to_lowercase();
    let mut groups = choices(snapshot);
    for (_, choices) in &mut groups {
        choices.retain(|choice| {
            let mut names = [&choice.label, &choice.note].into_iter();
            names.any(|name| name.to_lowercase().contains(&search))
        });
    }
    let shown = groups.iter().flat_map(|(_, choices)| choices);
    let stops: Vec<_> = shown
        .map(|choice| Stop {
            key: choice.key.clone(),
            depth: 0,
            is_open: None,
        })
        .collect();
    picker.cursor.settle(&stops);
    let key = match step > 0 {
        true => NavKey::Down,
        false => NavKey::Up,
    };
    for _ in 0..step.unsigned_abs() {
        picker.cursor.step(key, &stops);
    }
    let follow = picker.cursor.take_follow();
    if stops.is_empty() {
        let (title, hint) = (tr_views!(no_match), tr_views!(no_match_hint));
        empty_state(ui, IconKind::Search, title, hint, theme);
    }
    let mut next = None;
    let height = list_height(screen.y);
    ScrollArea::vertical()
        .max_height(height)
        .min_scrolled_height(height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (title, choices) in groups.iter().filter(|(_, choices)| !choices.is_empty()) {
                if !title.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(*title).size(11.0).color(theme.text_faint));
                }
                for choice in choices {
                    let is_here = picker.cursor.is_at(&choice.key);
                    let is_held = match &choice.subject {
                        Some(subject) => filter.subjects().contains(subject),
                        None => filter.is_open(),
                    };
                    let (is_chosen, is_added) = choice_row(ui, choice, (is_here, is_held), theme);
                    if is_here && follow {
                        ui.scroll_to_cursor(None);
                    }
                    let is_added = is_added || (is_here && adds);
                    if let Some(subject) = choice.subject.as_ref().filter(|_| is_added) {
                        next = Some((filter.toggled(subject, snapshot), false));
                    } else if is_chosen || (is_here && enter) {
                        let subject = choice.subject.clone();
                        let chosen = Filter::new(subject, filter.relation(), snapshot);
                        next = Some((chosen, true));
                    }
                }
            }
        });
    let add = Command::Add.shortcuts().first();
    if let Some(add) = add.filter(|_| screen.y >= CRAMPED) {
        let hint = format!(
            tr_delivery!(view_keys_fmt),
            add = ui.ctx().format_shortcut(add)
        );
        ui.label(RichText::new(hint).size(11.0).color(theme.text_faint));
    }
    if let Some((filter, is_done)) = next {
        actions.push(Action::Filter(filter));
        if is_done {
            ui.close();
        }
    }
}

fn choice_row(
    ui: &mut Ui,
    choice: &Choice,
    (is_here, is_held): (bool, bool),
    theme: &Theme,
) -> (bool, bool) {
    let size = Vec2::new(ui.available_width(), TREE_ROW);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        let is_added = choice.subject.is_some() && {
            let (icon, hint) = match is_held {
                true => (IconKind::Check, tr_delivery!(view_remove)),
                false => (IconKind::Filter, tr_delivery!(view_add)),
            };
            icon_button(ui, icon, 24.0, is_held, hint, theme).clicked()
        };
        let item = TreeItem {
            icon: choice.icon,
            label: &choice.label,
            trailing: Some(&choice.note),
            depth: 0,
            is_open: None,
            is_active: is_held,
            is_focused: is_here,
            is_strong: is_here,
        };
        let id = view_popup().with(&choice.key);
        let row = tree_row(ui, id, item, theme);
        (row.response.clicked(), is_added)
    })
    .inner
}
