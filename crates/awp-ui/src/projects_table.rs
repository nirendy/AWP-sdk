use crate::cursor::{Cursor, NavKey, PageOutput, flat};
use crate::icons::{IconKind, icon_button, paint_icon};
use crate::project_map::{LinkKind, ProjectLink, project_map};
use crate::reasons_view::list_row;
use crate::studio_parts::{Heading, cell, heading, split_row};
use crate::theme::Theme;
use crate::widgets::{empty_state, meta, pill_button};
use crate::{UiEvent, tr_studio};
use awp_core::{AnyEntityId, NavigationTarget, ProjectId, WorkspaceSnapshot};
use egui::{Id, Key, Popup, PopupCloseBehavior, Rect, Role, Sense, TextEdit, Ui, Vec2, WidgetInfo};
use std::collections::{BTreeMap, BTreeSet};

const ROW: f32 = 26.0;
const PIN: f32 = 28.0;
const NARROW: f32 = 760.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Organize {
    Pin(ProjectId, bool),
    Collect {
        collection: String,
        project: ProjectId,
        is_in: bool,
    },
    AddCollection(String),
    DropCollection(String),
    SaveView(String, NavigationTarget),
    DropView(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Personal {
    pub pinned: Vec<ProjectId>,
    pub collections: BTreeMap<String, Vec<ProjectId>>,
    pub views: BTreeMap<String, NavigationTarget>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectRow {
    pub id: String,
    pub name: String,
    pub status: String,
    pub uses: Vec<String>,
    pub used_by: Vec<String>,
    pub loadouts: Vec<String>,
    pub repositories: Vec<String>,
    pub findings: usize,
    pub changed: usize,
    pub unresolved: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Column {
    #[default]
    Title,
    Status,
    Uses,
    UsedBy,
    Loadouts,
    Repositories,
    Findings,
    Changed,
}

impl Column {
    const ALL: [Self; 8] = [
        Self::Title,
        Self::Status,
        Self::Uses,
        Self::UsedBy,
        Self::Loadouts,
        Self::Repositories,
        Self::Findings,
        Self::Changed,
    ];

    const NARROW: [Self; 4] = [Self::Title, Self::Status, Self::Findings, Self::Changed];

    fn title(self) -> (&'static str, &'static str) {
        match self {
            Self::Title => (tr_studio!(col_title), ""),
            Self::Status => (tr_studio!(col_status), ""),
            Self::Uses => (tr_studio!(col_uses), tr_studio!(col_uses_hint)),
            Self::UsedBy => (tr_studio!(col_used_by), tr_studio!(col_used_by_hint)),
            Self::Loadouts => (tr_studio!(col_loadouts), ""),
            Self::Repositories => (tr_studio!(col_repos), ""),
            Self::Findings => (tr_studio!(col_findings), tr_studio!(stat_findings_hint)),
            Self::Changed => (tr_studio!(col_changed), tr_studio!(col_changed_hint)),
        }
    }

    fn weight(self) -> f32 {
        match self {
            Self::Title => 2.2,
            Self::Uses | Self::UsedBy | Self::Loadouts | Self::Repositories => 1.5,
            Self::Status | Self::Findings | Self::Changed => 1.0,
        }
    }
}

impl ProjectRow {
    fn rank(&self, column: Column) -> (usize, String) {
        let text = |value: &str| (0, value.to_lowercase());
        let count = |value: usize| (value, String::new());
        match column {
            Column::Title => text(&self.name),
            Column::Status => text(&self.status),
            Column::Uses => count(self.uses.len()),
            Column::UsedBy => count(self.used_by.len()),
            Column::Loadouts => count(self.loadouts.len()),
            Column::Repositories => count(self.repositories.len()),
            Column::Findings => count(self.findings),
            Column::Changed => count(self.changed),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Set {
    #[default]
    All,
    Pinned,
    Named(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectsState {
    column: Column,
    is_reversed: bool,
    set: Set,
    draft: String,
    hidden_links: BTreeSet<LinkKind>,
}

pub struct ProjectsPage<'a> {
    pub rows: &'a [ProjectRow],
    pub links: &'a [ProjectLink],
    pub personal: &'a Personal,
    pub open_tabs: &'a [(String, NavigationTarget)],
}

fn named(rows: &[String], unknown: &[String]) -> String {
    let marked = unknown.iter().map(|name| ["?", name].join(""));
    rows.iter()
        .cloned()
        .chain(marked)
        .collect::<Vec<_>>()
        .join(", ")
}

impl ProjectsPage<'_> {
    pub(crate) fn project(&self, id: &str) -> Option<ProjectId> {
        ProjectId::try_from(id.to_owned()).ok()
    }

    fn is_in(&self, set: &Set, id: &str) -> bool {
        let holds = |ids: &Vec<ProjectId>| ids.iter().any(|item| item.as_str() == id);
        match set {
            Set::All => true,
            Set::Pinned => holds(&self.personal.pinned),
            Set::Named(name) => self.personal.collections.get(name).is_some_and(holds),
        }
    }

    fn shown(&self, state: &ProjectsState) -> Vec<&ProjectRow> {
        let rows = self
            .rows
            .iter()
            .filter(|row| self.is_in(&state.set, &row.id));
        let mut rows: Vec<_> = rows.collect();
        rows.sort_by(|a, b| {
            let order = a.rank(state.column).cmp(&b.rank(state.column));
            match state.is_reversed {
                true => order.reverse(),
                false => order,
            }
        });
        rows.sort_by_key(|row| !self.is_in(&Set::Pinned, &row.id));
        rows
    }
}

pub(crate) fn projects_table(
    ui: &mut Ui,
    page: &ProjectsPage<'_>,
    (keys, is_focused): (&[NavKey], bool),
    (state, cursor): (&mut ProjectsState, &mut Cursor),
    theme: &Theme,
) -> (PageOutput, Option<String>) {
    let mut output = PageOutput::default();
    let mut picked = None;
    let gone =
        matches!(&state.set, Set::Named(name) if !page.personal.collections.contains_key(name));
    if gone {
        state.set = Set::All;
    }
    output.event = sets(ui, page, state, theme);
    let rows = page.shown(state);
    let stops: Vec<_> = rows.iter().map(|row| flat(row.id.clone())).collect();
    let before = cursor.key().map(str::to_owned);
    if let Some(id) = output.walk(cursor, keys, &stops) {
        output.event = open(&id);
    }
    if !keys.is_empty() && cursor.key() != before.as_deref() {
        picked = cursor.key().map(str::to_owned);
    }
    if rows.is_empty() {
        let (title, hint) = (tr_studio!(no_projects), tr_studio!(no_projects_hint));
        empty_state(ui, IconKind::Folder, title, hint, theme);
        return (output, picked);
    }
    let width = ui.available_width();
    let columns = match width < NARROW {
        true => &Column::NARROW[..],
        false => &Column::ALL,
    };
    let whole: f32 = columns.iter().map(|column| column.weight()).sum();
    let mut widths = vec![PIN];
    widths.extend(
        columns
            .iter()
            .map(|column| column.weight() * (width - PIN) / whole),
    );
    let (bar, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
    for (column, place) in columns
        .iter()
        .zip(split_row(bar, &widths).into_iter().skip(1))
    {
        let (text, hint) = column.title();
        let is_sorted = *column == state.column;
        let item = Heading {
            text,
            hint,
            order: is_sorted.then_some(!state.is_reversed),
        };
        if heading(ui, place, &item, theme) {
            state.is_reversed = is_sorted && !state.is_reversed;
            state.column = *column;
        }
    }
    let follow = cursor.take_follow();
    let gap = std::mem::take(&mut ui.spacing_mut().item_spacing.y);
    for row in rows {
        let is_here = cursor.is_at(&row.id);
        let start = ui.cursor().min;
        let place = Rect::from_min_size(start, Vec2::new(width, ROW));
        if is_here {
            output.focused = Some((place, row.id.clone()));
            if follow {
                ui.scroll_to_rect(place, None);
            }
        }
        let id = ui.make_persistent_id(("project-row", &row.id));
        ui.advance_cursor_after_rect(place);
        if !ui.is_rect_visible(place) {
            continue;
        }
        let response = ui.interact(place, id, Sense::CLICK);
        response.widget_info(|| WidgetInfo::selected(Role::Row, true, is_here, &row.name));
        list_row(ui, (place, is_here, is_focused), response.hovered(), theme);
        let cells = split_row(place, &widths);
        let is_pinned = page.is_in(&Set::Pinned, &row.id);
        let event = pin(ui, (cells[0], is_pinned), row, page, theme);
        let hint = draw(ui, (columns, &cells[1..]), row, theme);
        let menu = organize_menu(&response, page, row);
        let hovers = hint.filter(|_| response.hovered());
        if response.double_clicked() {
            output.event = open(&row.id);
            output.keeps = true;
        } else if response.clicked() {
            cursor.put(row.id.clone());
            cursor.take_follow();
            picked = Some(row.id.clone());
        }
        if let Some(hint) = hovers {
            response.on_hover_text_at_pointer(hint);
        }
        output.event = event.or(menu).or(output.event.take());
    }
    ui.spacing_mut().item_spacing.y = gap;
    (output, picked)
}

fn open(id: &str) -> Option<UiEvent> {
    let id = ProjectId::try_from(id.to_owned()).ok()?;
    Some(UiEvent::Open(NavigationTarget::Entity(AnyEntityId::from(
        id,
    ))))
}

fn draw(
    ui: &Ui,
    (columns, cells): (&[Column], &[Rect]),
    row: &ProjectRow,
    theme: &Theme,
) -> Option<String> {
    let mut hint = None;
    let pointer = ui.input(|input| input.pointer.hover_pos());
    for (column, place) in columns.iter().zip(cells) {
        let number = |count: usize| match count {
            0 => "·".to_owned(),
            _ => count.to_string(),
        };
        let (text, color) = match column {
            Column::Title => (row.name.clone(), theme.text),
            Column::Status => (row.status.clone(), theme.text_dim),
            Column::Uses => (named(&row.uses, &row.unresolved), theme.accent),
            Column::UsedBy => (row.used_by.join(", "), theme.text),
            Column::Loadouts => (row.loadouts.join(", "), theme.text),
            Column::Repositories => (row.repositories.join(", "), theme.text_dim),
            Column::Findings if row.findings > 0 => (number(row.findings), theme.warn),
            Column::Changed if row.changed > 0 => (number(row.changed), theme.accent2),
            Column::Findings | Column::Changed => (number(0), theme.text_faint),
        };
        let is_cut = cell(ui, *place, &text, color);
        let is_over = pointer.is_some_and(|pos| place.contains(pos));
        if is_over && *column == Column::Uses && !row.unresolved.is_empty() {
            let names = row.unresolved.join(", ");
            hint = Some(format!(tr_studio!(unresolved_fmt), names = names));
        } else if is_over && is_cut {
            hint = Some(text);
        }
    }
    hint
}

fn pin(
    ui: &mut Ui,
    (place, is_pinned): (Rect, bool),
    row: &ProjectRow,
    page: &ProjectsPage<'_>,
    theme: &Theme,
) -> Option<UiEvent> {
    let id = ui.make_persistent_id(("pin", &row.id));
    let place = Rect::from_center_size(place.center() + Vec2::new(5.0, 0.0), Vec2::splat(18.0));
    let response = ui.interact(place, id, Sense::CLICK);
    let label = match is_pinned {
        true => tr_studio!(unpin),
        false => tr_studio!(pin),
    };
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, is_pinned, label));
    let color = match (is_pinned, response.hovered()) {
        (true, _) => theme.accent,
        (false, true) => theme.text,
        (false, false) => theme.stroke,
    };
    paint_icon(ui.painter(), place.shrink(2.0), IconKind::Pin, color, 1.4);
    let is_clicked = response.on_hover_text(label).clicked();
    let project = page.project(&row.id).filter(|_| is_clicked)?;
    Some(UiEvent::Organize(Organize::Pin(project, !is_pinned)))
}

fn organize_menu(
    response: &egui::Response,
    page: &ProjectsPage<'_>,
    row: &ProjectRow,
) -> Option<UiEvent> {
    let project = page.project(&row.id)?;
    let mut chosen = None;
    response.context_menu(|ui| {
        let is_pinned = page.is_in(&Set::Pinned, &row.id);
        let label = match is_pinned {
            true => tr_studio!(unpin),
            false => tr_studio!(pin),
        };
        if ui.button(label).clicked() {
            chosen = Some(Organize::Pin(project.clone(), !is_pinned));
            ui.close();
        }
        if page.personal.collections.is_empty() {
            return;
        }
        ui.separator();
        ui.label(tr_studio!(set_edit));
        for (name, members) in &page.personal.collections {
            let mut is_in = members.contains(&project);
            if ui.checkbox(&mut is_in, name).changed() {
                chosen = Some(Organize::Collect {
                    collection: name.clone(),
                    project: project.clone(),
                    is_in,
                });
            }
        }
    });
    chosen.map(UiEvent::Organize)
}

fn sets(
    ui: &mut Ui,
    page: &ProjectsPage<'_>,
    state: &mut ProjectsState,
    theme: &Theme,
) -> Option<UiEvent> {
    let mut event = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        let personal = page.personal;
        let count = |set: &Set| {
            let rows = page.rows.iter().filter(|row| page.is_in(set, &row.id));
            rows.count().to_string()
        };
        let mut offered = vec![
            (Set::All, tr_studio!(set_all), None),
            (Set::Pinned, tr_studio!(set_pinned), Some(IconKind::Pin)),
        ];
        let names = personal.collections.keys();
        offered
            .extend(names.map(|name| (Set::Named(name.clone()), &**name, Some(IconKind::Bundle))));
        for (set, name, icon) in offered {
            let label = [name, &count(&set)].join(" · ");
            let is_on = state.set == set;
            let button = pill_button(ui, icon, &label, is_on, theme);
            if button.on_hover_text(tr_studio!(set_hint)).clicked() {
                state.set = set;
            }
        }
        if let Set::Named(name) = &state.set {
            let label = tr_studio!(set_drop);
            if icon_button(ui, IconKind::Close, 24.0, false, label, theme).clicked() {
                event = Some(UiEvent::Organize(Organize::DropCollection(name.clone())));
            }
        }
        event = new_collection(ui, page, state, theme).or(event.take());
        ui.add_space(14.0);
        event = views(ui, page, theme).or(event.take());
    });
    event
}

fn new_collection(
    ui: &mut Ui,
    page: &ProjectsPage<'_>,
    state: &mut ProjectsState,
    theme: &Theme,
) -> Option<UiEvent> {
    let button = pill_button(ui, Some(IconKind::More), tr_studio!(set_new), false, theme);
    let button = button.on_hover_text(tr_studio!(set_hint));
    let mut added = None;
    Popup::menu(&button)
        .id(Id::unique("awp-new-collection"))
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(230.0);
            let field = TextEdit::singleline(&mut state.draft)
                .hint_text(tr_studio!(set_new_hint))
                .desired_width(f32::INFINITY);
            let field = ui.add(field);
            if !field.has_focus() && !field.lost_focus() {
                field.request_focus();
            }
            let has_entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            let is_clicked =
                pill_button(ui, Some(IconKind::Check), tr_studio!(set_add), true, theme).clicked();
            let name = state.draft.trim();
            let is_new = !name.is_empty() && !page.personal.collections.contains_key(name);
            if (has_entered || is_clicked) && is_new {
                added = Some(name.to_owned());
                ui.close();
            }
        });
    let name = added?;
    state.draft.clear();
    Some(UiEvent::Organize(Organize::AddCollection(name)))
}

fn views(ui: &mut Ui, page: &ProjectsPage<'_>, theme: &Theme) -> Option<UiEvent> {
    let mut event = None;
    ui.label(meta(tr_studio!(saved_views), theme));
    for (name, target) in &page.personal.views {
        let button = pill_button(ui, Some(IconKind::Route), name, false, theme);
        button.context_menu(|ui| {
            if ui.button(tr_studio!(view_drop)).clicked() {
                event = Some(UiEvent::Organize(Organize::DropView(name.clone())));
                ui.close();
            }
        });
        if button.clicked() {
            event = Some(UiEvent::Open(target.clone()));
        }
    }
    let is_saved = |tab: &NavigationTarget| page.personal.views.values().any(|saved| saved == tab);
    let tabs = page.open_tabs.iter().filter(|(_, tab)| !is_saved(tab));
    let tabs: Vec<_> = tabs.collect();
    if tabs.is_empty() {
        return event;
    }
    let save = tr_studio!(save_view);
    let button = pill_button(ui, Some(IconKind::More), save, false, theme);
    let button = button.on_hover_text(tr_studio!(save_view_hint));
    Popup::menu(&button)
        .id(Id::unique("awp-save-view"))
        .show(|ui| {
            for (name, target) in tabs {
                if ui.button(name).clicked() {
                    let view = Organize::SaveView(name.clone(), target.clone());
                    event = Some(UiEvent::Organize(view));
                    ui.close();
                }
            }
        });
    event
}

pub(crate) fn dependency_map(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    page: &ProjectsPage<'_>,
    state: &mut ProjectsState,
    theme: &Theme,
) -> Option<UiEvent> {
    let rows = page.shown(state).into_iter();
    let shown: BTreeSet<_> = rows.filter_map(|row| page.project(&row.id)).collect();
    let hidden = &mut state.hidden_links;
    let id = project_map(ui, (snapshot, &shown), page.links, hidden, theme)?;
    open(id.as_str())
}
