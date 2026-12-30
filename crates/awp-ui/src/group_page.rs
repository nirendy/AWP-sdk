use crate::cursor::{Cursor, NavKey, PageOutput, flat};
use crate::delivery_why::entity_facts;
use crate::icons::{IconKind, paint_icon};
use crate::policies_view::policy_card;
use crate::projects_table::{ProjectsPage, ProjectsState, dependency_map, projects_table};
use crate::reasons_view::list_row;
use crate::studio_parts::{Heading, cell, columns_row, heading, split_row};
use crate::theme::{Theme, cr, with_alpha};
use crate::tiles::{Tile, tiles};
use crate::widgets::{card, elided, empty_state, meta, paint_left, pill_button};
use crate::{UiEvent, tr_studio};
use awp_core::{AnyEntityId, GroupTarget, LoadoutId, NavigationTarget, WorkspaceSnapshot};
use egui::{
    Color32, CursorIcon, FontId, Pos2, Rect, Role, ScrollArea, Sense, Ui, Vec2, WidgetInfo,
};
use std::collections::{BTreeMap, BTreeSet};

const ROW: f32 = 25.0;
const BESIDE: f32 = 900.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Summary,
    Composition,
    Members,
    Map,
    Detail,
}

impl Level {
    fn title(self) -> (&'static str, &'static str) {
        match self {
            Self::Summary => ("1", tr_studio!(level_summary)),
            Self::Composition => ("2", tr_studio!(level_composition)),
            Self::Members => ("3", tr_studio!(level_members)),
            Self::Map => ("", tr_studio!(map)),
            Self::Detail => ("4", tr_studio!(level_detail)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupRow {
    pub id: String,
    pub label: String,
    pub kind: &'static str,
    pub icon: IconKind,
    pub tokens: u64,
    pub findings: usize,
    pub target: NavigationTarget,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupData {
    pub tokens: u64,
    pub findings: usize,
    pub hidden: usize,
    pub loadouts: Vec<(LoadoutId, usize)>,
    pub harnesses: Vec<(String, usize)>,
    pub members: Vec<GroupRow>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Sort {
    #[default]
    Name,
    Tokens,
    Findings,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupState {
    pub cursor: Cursor,
    pub projects: ProjectsState,
    picked: Option<String>,
    kind: Option<&'static str>,
    sort: Sort,
    is_reversed: bool,
    folds: BTreeMap<Level, bool>,
}

impl GroupState {
    pub fn picked(&self) -> Option<&str> {
        self.picked.as_deref()
    }

    pub fn point_at(&mut self, id: &str) {
        self.cursor.put(id);
        self.picked = Some(id.to_owned());
    }
}

pub struct GroupPage<'a> {
    pub snapshot: &'a WorkspaceSnapshot,
    pub today: &'a str,
    pub data: Option<&'a GroupData>,
    pub projects: Option<ProjectsPage<'a>>,
    pub is_focused: bool,
}

struct Share<'a> {
    icon: IconKind,
    label: String,
    count: usize,
    is_on: bool,
    hint: &'a str,
}

fn level(ui: &mut Ui, state: &mut GroupState, (level, note): (Level, &str), theme: &Theme) -> bool {
    let (number, title) = level.title();
    let starts_open = level != Level::Composition || !note.is_empty();
    let is_open = state.folds.get(&level).copied().unwrap_or(starts_open);
    ui.add_space(4.0);
    let size = Vec2::new(ui.available_width(), 24.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, is_open, title));
    let middle = rect.center().y;
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, cr(6.0), theme.surface_hi);
    }
    let arrow = Rect::from_center_size(Pos2::new(rect.left() + 10.0, middle), Vec2::splat(9.0));
    let icon = match is_open {
        true => IconKind::ChevronDown,
        false => IconKind::ChevronRight,
    };
    paint_icon(ui.painter(), arrow, icon, theme.text_dim, 1.4);
    let mut left = rect.left() + 22.0;
    for (text, size, color) in [
        (number, 12.0, theme.accent),
        (title, 13.5, theme.text),
        (note, 11.5, theme.text_dim),
    ] {
        if text.is_empty() {
            continue;
        }
        let font = FontId::proportional(size);
        let galley = elided(ui.painter(), text, font, color, rect.right() - left);
        let width = galley.size().x;
        paint_left(ui.painter(), Pos2::new(left, middle), galley);
        left += width + 8.0;
    }
    let line = egui::Stroke::new(1.0_f32, with_alpha(theme.stroke, 0.7));
    ui.painter().hline(left + 4.0..=rect.right(), middle, line);
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if response.on_hover_text(tr_studio!(level_hint)).clicked() {
        state.folds.insert(level, !is_open);
    }
    is_open
}

fn shares(ui: &mut Ui, name: &str, items: &[Share<'_>], theme: &Theme) -> Option<usize> {
    ui.label(meta(name, theme));
    let most = items.iter().map(|item| item.count).max().unwrap_or(1);
    let mut chosen = None;
    ScrollArea::vertical()
        .id_salt(name)
        .max_height(170.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (place, item) in items.iter().enumerate() {
                let size = Vec2::new(ui.available_width(), 22.0);
                let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                response.widget_info(|| {
                    WidgetInfo::selected(Role::Button, true, item.is_on, &item.label)
                });
                list_row(ui, (rect, item.is_on, false), response.hovered(), theme);
                let parts = split_row(
                    rect.shrink2(Vec2::new(4.0, 0.0)),
                    &[20.0, (size.x * 0.42).min(220.0), size.x, 0.0],
                );
                let middle = rect.center().y;
                let icon = Pos2::new(parts[0].left() + 7.0, middle);
                let icon = Rect::from_center_size(icon, Vec2::splat(12.0));
                paint_icon(ui.painter(), icon, item.icon, theme.text_dim, 1.3);
                cell(ui, parts[1], &item.label, theme.text);
                let track = Rect::from_x_y_ranges(
                    parts[2].left()..=rect.right() - 44.0,
                    middle - 4.0..=middle + 4.0,
                );
                if track.is_positive() {
                    let fill = with_alpha(theme.stroke, 0.5);
                    ui.painter().rect_filled(track, cr(4.0), fill);
                    let mut bar = track;
                    let part = item.count as f32 / most as f32;
                    bar.set_width((track.width() * part).max(3.0));
                    let color = with_alpha(theme.accent, 0.8);
                    ui.painter().rect_filled(bar, cr(4.0), color);
                }
                ui.painter().text(
                    Pos2::new(rect.right() - 6.0, middle),
                    egui::Align2::RIGHT_CENTER,
                    item.count,
                    FontId::proportional(12.0),
                    theme.text,
                );
                let response = response.on_hover_cursor(CursorIcon::PointingHand);
                if response.on_hover_text(item.hint).clicked() {
                    chosen = Some(place);
                }
            }
        });
    chosen
}

fn kinds(data: &GroupData) -> Vec<(&'static str, IconKind, usize)> {
    let mut kinds: Vec<(&'static str, IconKind, usize)> = Vec::new();
    for row in &data.members {
        match kinds.iter_mut().find(|(kind, ..)| *kind == row.kind) {
            Some((.., count)) => *count += 1,
            None => kinds.push((row.kind, row.icon, 1)),
        }
    }
    kinds.sort_by_key(|&(kind, _, count)| (std::cmp::Reverse(count), kind));
    kinds
}

fn summary(ui: &mut Ui, data: &GroupData, theme: &Theme) {
    let capped = |value: u64| usize::try_from(value).unwrap_or(usize::MAX);
    let tile = |icon, label, count, color| Tile {
        icon,
        label,
        count,
        color,
        event: None,
    };
    let trouble = if data.findings > 0 {
        theme.warn
    } else {
        theme.ok
    };
    let mut shown = vec![
        tile(
            IconKind::Bundle,
            tr_studio!(stat_items),
            data.members.len(),
            theme.accent,
        ),
        tile(
            IconKind::Compile,
            tr_studio!(stat_tokens),
            capped(data.tokens),
            theme.accent2,
        ),
        tile(
            IconKind::Warning,
            tr_studio!(stat_findings),
            data.findings,
            trouble,
        ),
        tile(
            IconKind::Module,
            tr_studio!(stat_kinds),
            kinds(data).len(),
            theme.neutral,
        ),
    ];
    if data.hidden > 0 {
        let label = tr_studio!(stat_hidden);
        shown.push(tile(IconKind::Filter, label, data.hidden, theme.neutral));
    }
    let hint = [tr_studio!(stat_tokens_hint), tr_studio!(stat_findings_hint)].join("\n");
    ui.scope(|ui| tiles(ui, shown, theme))
        .response
        .on_hover_text(hint);
}

fn composition(
    ui: &mut Ui,
    page: &GroupPage<'_>,
    data: &GroupData,
    state: &mut GroupState,
    theme: &Theme,
) -> Option<UiEvent> {
    let kinds = kinds(data);
    let snapshot = page.snapshot;
    let mut charts = vec![(
        tr_studio!(by_kind),
        kinds
            .iter()
            .map(|&(kind, icon, count)| Share {
                icon,
                label: kind.to_owned(),
                count,
                is_on: state.kind == Some(kind),
                hint: tr_studio!(share_hint),
            })
            .collect::<Vec<_>>(),
    )];
    let loadouts = data.loadouts.iter().map(|(id, count)| Share {
        icon: IconKind::Loadout,
        label: snapshot
            .symbol(&id.clone().into())
            .map_or(id.as_str(), |item| item.label())
            .to_owned(),
        count: *count,
        is_on: false,
        hint: tr_studio!(open_member),
    });
    charts.push((tr_studio!(by_loadout), loadouts.collect()));
    let harnesses = data.harnesses.iter().map(|(id, count)| Share {
        icon: IconKind::Bolt,
        label: snapshot
            .harness(id)
            .map_or(id.as_str(), |item| &item.name)
            .to_owned(),
        count: *count,
        is_on: false,
        hint: tr_studio!(open_member),
    });
    charts.push((tr_studio!(by_harness), harnesses.collect()));
    let shown: Vec<_> = (0..charts.len())
        .filter(|&chart| !charts[chart].1.is_empty())
        .collect();
    let width = ui.available_width();
    let columns = ((width / 260.0) as usize).clamp(1, shown.len());
    let mut picked = None;
    for charts_here in shown.chunks(columns) {
        columns_row(ui, &vec![width / columns as f32; columns], |ui, place| {
            if let Some(&chart) = charts_here.get(place) {
                let (name, items) = &charts[chart];
                let found = shares(ui, name, items, theme);
                picked = found.map(|item| (chart, item)).or(picked);
            }
        });
    }
    match picked? {
        (0, item) => {
            let kind = kinds[item].0;
            state.kind = (state.kind != Some(kind)).then_some(kind);
            None
        }
        (1, item) => {
            let group = GroupTarget::Loadout(data.loadouts[item].0.clone());
            Some(UiEvent::Open(NavigationTarget::Group(group)))
        }
        (_, item) => Some(UiEvent::OpenHarness(data.harnesses[item].0.clone())),
    }
}

fn members<'a>(data: &'a GroupData, state: &GroupState) -> Vec<&'a GroupRow> {
    let kept = |row: &&GroupRow| state.kind.is_none_or(|kind| kind == row.kind);
    let mut rows: Vec<_> = data.members.iter().filter(kept).collect();
    rows.sort_by(|a, b| {
        let name = a.label.to_lowercase().cmp(&b.label.to_lowercase());
        let order = match state.sort {
            Sort::Name => name,
            Sort::Tokens => b.tokens.cmp(&a.tokens).then(name),
            Sort::Findings => b.findings.cmp(&a.findings).then(name),
        };
        match state.is_reversed {
            true => order.reverse(),
            false => order,
        }
    });
    rows
}

fn list(
    ui: &mut Ui,
    (rows, total): (&[&GroupRow], u64),
    (state, is_focused): (&mut GroupState, bool),
    height: f32,
    theme: &Theme,
) -> PageOutput {
    let mut output = PageOutput::default();
    let width = ui.available_width();
    let widths = [22.0, width - 282.0, 110.0, 70.0, 80.0];
    let (bar, _) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
    let places = split_row(bar, &widths);
    for (place, sort, text, hint) in [
        (1, Sort::Name, tr_studio!(sort_name), ""),
        (
            3,
            Sort::Tokens,
            tr_studio!(sort_tokens),
            tr_studio!(stat_tokens_hint),
        ),
        (
            4,
            Sort::Findings,
            tr_studio!(sort_findings),
            tr_studio!(stat_findings_hint),
        ),
    ] {
        let is_sorted = state.sort == sort;
        let item = Heading {
            text,
            hint,
            order: is_sorted.then_some(!state.is_reversed),
        };
        if heading(ui, places[place], &item, theme) {
            state.is_reversed = is_sorted && !state.is_reversed;
            state.sort = sort;
        }
    }
    let follow = state.cursor.take_follow();
    ScrollArea::vertical()
        .id_salt("awp-group-members")
        .max_height(height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for row in rows {
                let is_here = state.cursor.is_at(&row.id);
                let start = ui.cursor().min;
                let place = Rect::from_min_size(start, Vec2::new(ui.available_width(), ROW));
                if is_here && follow {
                    ui.scroll_to_rect(place, None);
                }
                let id = ui.make_persistent_id(("member", &row.id));
                ui.advance_cursor_after_rect(place);
                if is_here {
                    output.focused = Some((place, row.id.clone()));
                }
                if !ui.is_rect_visible(place) {
                    continue;
                }
                let response = ui.interact(place, id, Sense::CLICK);
                response.widget_info(|| WidgetInfo::selected(Role::Row, true, is_here, &row.label));
                list_row(ui, (place, is_here, is_focused), response.hovered(), theme);
                member(ui, row, &split_row(place, &widths), theme);
                if response.double_clicked() {
                    output.event = Some(UiEvent::Open(row.target.clone()));
                    output.keeps = true;
                } else if response.clicked() {
                    state.point_at(&row.id);
                    state.cursor.take_follow();
                }
                if row.tokens > 0 && total > 0 {
                    let share = (row.tokens * 100 / total).to_string();
                    let share = format!(tr_studio!(share_fmt), share = share);
                    response.on_hover_text(share);
                }
            }
        });
    output
}

fn member(ui: &Ui, row: &GroupRow, cells: &[Rect], theme: &Theme) {
    let icon = Rect::from_center_size(cells[0].center() + Vec2::new(6.0, 0.0), Vec2::splat(12.0));
    paint_icon(ui.painter(), icon, row.icon, theme.accent, 1.3);
    let number = |count: u64, color: Color32| match count {
        0 => ("·".to_owned(), theme.text_faint),
        _ => (count.to_string(), color),
    };
    let tokens = number(row.tokens, theme.text);
    let findings = number(row.findings as u64, theme.warn);
    for (place, (text, color)) in cells[1..].iter().zip([
        (row.label.clone(), theme.text),
        (row.kind.to_owned(), theme.text_dim),
        tokens,
        findings,
    ]) {
        cell(ui, *place, &text, color);
    }
}

fn detail(ui: &mut Ui, page: &GroupPage<'_>, row: &GroupRow, theme: &Theme) -> Option<UiEvent> {
    let shown = (page.snapshot, page.today);
    let button = pill_button(
        ui,
        Some(IconKind::Forward),
        tr_studio!(open_member),
        true,
        theme,
    );
    let opened = button.on_hover_text(&row.label).clicked();
    let opened = opened.then(|| UiEvent::Open(row.target.clone()));
    let event = match &row.target {
        NavigationTarget::Entity(AnyEntityId::Policy(id)) => policy_card(ui, shown, id, theme),
        NavigationTarget::Entity(id) => {
            card(ui, theme, |ui| {
                ui.set_width(ui.available_width());
                entity_facts(ui, shown, id, theme);
            });
            None
        }
        NavigationTarget::Document(id) => {
            let document = page.snapshot.document(id)?;
            card(ui, theme, |ui| {
                ui.set_width(ui.available_width());
                ui.label(meta(row.kind, theme));
                ui.label(&document.title);
                ui.label(meta(&document.relative_path, theme).monospace());
            });
            None
        }
        _ => None,
    };
    opened.or(event)
}

pub fn group_page(
    ui: &mut Ui,
    page: &GroupPage<'_>,
    keys: &[NavKey],
    state: &mut GroupState,
    theme: &Theme,
) -> PageOutput {
    let Some(data) = page.data else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(meta(tr_studio!(group_wait), theme));
        });
        return PageOutput::default();
    };
    if data.members.is_empty() && page.projects.is_none() {
        let (title, hint) = (tr_studio!(group_empty), tr_studio!(group_empty_hint));
        empty_state(ui, IconKind::Bundle, title, hint, theme);
        return PageOutput::default();
    }
    let names: BTreeSet<_> = data.members.iter().map(|row| row.kind).collect();
    if state.kind.is_some_and(|kind| !names.contains(kind)) {
        state.kind = None;
    }
    let screen = ui.available_height();
    let shown = ScrollArea::vertical()
        .id_salt("awp-group")
        .auto_shrink(false)
        .show(ui, |ui| {
            if level(ui, state, (Level::Summary, ""), theme) {
                summary(ui, data, theme);
            }
            let mut event = None;
            let kinds = kinds(data);
            let parts = kinds.iter().take(4);
            let parts = parts.map(|(kind, _, count)| [*kind, &count.to_string()].join(" "));
            let note = match page.projects {
                Some(_) => String::new(),
                None => parts.collect::<Vec<_>>().join(" · "),
            };
            if level(ui, state, (Level::Composition, &note), theme) {
                event = composition(ui, page, data, state, theme);
            }
            let mut output = match &page.projects {
                Some(projects) => overview(ui, page, projects, (keys, state), theme),
                None => browse(ui, (page, data), (keys, state), screen, theme),
            };
            output.event = event.or(output.event);
            output
        });
    shown.inner
}

fn overview(
    ui: &mut Ui,
    page: &GroupPage<'_>,
    projects: &ProjectsPage<'_>,
    (keys, state): (&[NavKey], &mut GroupState),
    theme: &Theme,
) -> PageOutput {
    let mut output = PageOutput::default();
    if level(ui, state, (Level::Members, ""), theme) {
        let walk = (keys, page.is_focused);
        let held = (&mut state.projects, &mut state.cursor);
        let (shown, picked) = projects_table(ui, projects, walk, held, theme);
        output = shown;
        state.picked = picked.or(state.picked.take());
    }
    if level(ui, state, (Level::Map, ""), theme) {
        let event = dependency_map(ui, page.snapshot, projects, &mut state.projects, theme);
        output.event = event.or(output.event);
    }
    let rows = page.data.map_or(&[][..], |data| &data.members);
    let event = picked_detail(ui, page, rows.iter(), state, theme);
    output.event = event.or(output.event);
    output
}

fn picked_detail<'a>(
    ui: &mut Ui,
    page: &GroupPage<'_>,
    mut rows: impl ExactSizeIterator<Item = &'a GroupRow>,
    state: &mut GroupState,
    theme: &Theme,
) -> Option<UiEvent> {
    let is_alone = rows.len() == 1;
    let picked = state.picked.clone();
    let row = rows.find(|row| is_alone || Some(&row.id) == picked.as_ref());
    let note = row.map_or("", |row| &row.label);
    if !level(ui, state, (Level::Detail, note), theme) {
        return None;
    }
    let Some(row) = row else {
        ui.label(meta(tr_studio!(detail_pick), theme));
        return None;
    };
    detail(ui, page, row, theme)
}

fn browse(
    ui: &mut Ui,
    (page, data): (&GroupPage<'_>, &GroupData),
    (keys, state): (&[NavKey], &mut GroupState),
    screen: f32,
    theme: &Theme,
) -> PageOutput {
    let rows = members(data, state);
    let stops: Vec<_> = rows.iter().map(|row| flat(row.id.clone())).collect();
    let mut walked = PageOutput::default();
    let before = state.cursor.key().map(str::to_owned);
    if let Some(id) = walked.walk(&mut state.cursor, keys, &stops) {
        let row = rows.iter().find(|row| row.id == id);
        walked.event = row.map(|row| UiEvent::Open(row.target.clone()));
    }
    if !keys.is_empty() && state.cursor.key() != before.as_deref() {
        state.picked = state.cursor.key().map(str::to_owned);
    }
    let width = ui.available_width();
    let widths = match width >= BESIDE {
        true => vec![width * 0.46, width * 0.54],
        false => vec![width],
    };
    let height = (screen * 0.55).clamp(150.0, 520.0);
    let note = rows.len().to_string();
    let mut shown = PageOutput::default();
    let mut event = None;
    let focus = page.is_focused;
    columns_row(ui, &widths, |ui, place| {
        if place == 0 && level(ui, state, (Level::Members, &note), theme) {
            shown = list(ui, (&rows, data.tokens), (state, focus), height, theme);
        }
        if place + 1 == widths.len() {
            let found = picked_detail(ui, page, rows.iter().copied(), state, theme);
            event = found.or(event.take());
        }
    });
    PageOutput {
        event: walked.event.or(shown.event).or(event),
        focused: shown.focused,
        keeps: shown.keeps,
        ..walked
    }
}
