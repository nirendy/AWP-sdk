use crate::scope::Filter;
use crate::state::{Action, Section};
use awp_core::{AnyEntityId, Scope, WorkspaceSnapshot};
use awp_ui::{
    IconKind, NavItem, Theme, UiEvent, empty_state, labels, pill_button, search_field,
    sidebar_nav_row, tr_remote, tr_views,
};
use egui::{Popup, PopupCloseBehavior, RichText, ScrollArea, Ui};

const WIDTH: f32 = 320.0;
const HEIGHT: f32 = 380.0;

struct Choice<'a> {
    scope: Scope,
    label: &'a str,
    slug: &'a str,
}

fn choices<'a>(snapshot: &'a WorkspaceSnapshot, section: Section) -> Vec<Choice<'a>> {
    let symbols = snapshot.symbols.iter().filter_map(|symbol| {
        let scope = match &symbol.id {
            AnyEntityId::Project(id) => Scope::Project(id.clone()),
            AnyEntityId::Adviser(id) => Scope::Adviser(id.clone()),
            AnyEntityId::Loadout(id) => Scope::Loadout(id.clone()),
            _ => return None,
        };
        Some(Choice {
            scope,
            label: symbol.label(),
            slug: &symbol.symbol,
        })
    });
    let mut choices: Vec<_> = symbols
        .filter(|choice| Section::owning(&choice.scope) == Some(section))
        .collect();
    choices.sort_by_key(|choice| choice.label.to_lowercase());
    choices
}

pub fn scope_picker(
    ui: &mut Ui,
    (snapshot, filter): (&WorkspaceSnapshot, &Filter),
    search: &mut String,
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let count = filter.picked.len();
    let label = match count {
        0 => tr_views!(pick_scopes).to_owned(),
        _ => format!(tr_views!(picked_fmt), count = count),
    };
    let button = pill_button(ui, Some(IconKind::Filter), &label, count > 0, theme);
    Popup::menu(&button)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(WIDTH);
            search_field(ui, search, tr_views!(search_scopes), WIDTH - 16.0, theme);
            ui.horizontal(|ui| {
                let icon = Some(IconKind::Globe);
                let label = tr_views!(include_global);
                let global = ui.add_enabled_ui(!filter.is_open(), |ui| {
                    pill_button(ui, icon, label, filter.with_global, theme).clicked()
                });
                if global.inner {
                    actions.push(Action::Filter(Filter {
                        with_global: !filter.with_global,
                        ..filter.clone()
                    }));
                }
                if !filter.is_open()
                    && pill_button(
                        ui,
                        Some(IconKind::Close),
                        tr_views!(clear_filter),
                        false,
                        theme,
                    )
                    .clicked()
                {
                    actions.push(Action::Filter(Filter::default()));
                }
            });
            ScrollArea::vertical()
                .max_height(HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    rows(ui, (snapshot, filter), search, theme, actions)
                });
        });
}

fn rows(
    ui: &mut Ui,
    (snapshot, filter): (&WorkspaceSnapshot, &Filter),
    search: &str,
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    ui.spacing_mut().item_spacing.y = 2.0;
    let search = search.trim().to_lowercase();
    let mut is_empty = true;
    for (section, title) in [
        (Section::Projects, tr_remote!(scope_projects)),
        (Section::Advisers, tr_remote!(scope_advisers)),
        (Section::Loadouts, tr_remote!(scope_loadouts)),
    ] {
        let mut choices = choices(snapshot, section);
        choices.retain(|choice| {
            let mut names = [choice.label, choice.slug].into_iter();
            names.any(|name| name.to_lowercase().contains(&search))
        });
        if choices.is_empty() {
            continue;
        }
        is_empty = false;
        ui.label(RichText::new(title).size(11.0).color(theme.text_faint));
        for choice in choices {
            let active = filter.picked.contains(&choice.scope);
            let item = NavItem {
                icon: if active {
                    IconKind::Check
                } else {
                    section.icon()
                },
                label: choice.label,
                trailing: (choice.slug != choice.label).then(|| choice.slug.to_owned()),
                active,
                indent: 0,
            };
            let id = ui.make_persistent_id(("pick", &choice.scope));
            if sidebar_nav_row(ui, id, item, theme).clicked() {
                let mut next = filter.clone();
                next.toggle(&choice.scope);
                actions.push(Action::Filter(next));
            }
        }
    }
    if is_empty {
        let (title, hint) = (tr_views!(no_match), tr_views!(no_match_hint));
        empty_state(ui, IconKind::Search, title, hint, theme);
    }
}

pub fn chosen_chips(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: &Filter,
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    if filter.picked.is_empty() && !filter.with_global {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for scope in &filter.picked {
            let mut next = filter.clone();
            next.toggle(scope);
            chosen_chip(ui, snapshot, (scope, next), theme, actions);
        }
        if filter.with_global {
            let next = Filter {
                with_global: false,
                ..filter.clone()
            };
            chosen_chip(ui, snapshot, (&Scope::Global, next), theme, actions);
        }
    });
}

fn chosen_chip(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    (scope, without): (&Scope, Filter),
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let gap = ui.spacing().item_spacing.x;
    let label = labels::scope(scope, Some(snapshot));
    let icon = Section::owning(scope).map(Section::icon);
    ui.spacing_mut().item_spacing.x = 2.0;
    if pill_button(ui, icon, &label, true, theme)
        .on_hover_text(tr_views!(open_scope))
        .clicked()
    {
        actions.push(Action::Ui(UiEvent::OpenScope(scope.clone())));
    }
    ui.spacing_mut().item_spacing.x = gap;
    if pill_button(ui, None, "×", false, theme)
        .on_hover_text(tr_views!(remove_filter))
        .clicked()
    {
        actions.push(Action::Filter(without));
    }
}
