use crate::cursor::{NavKey, Step, Stop};
use crate::delivery_rows::{
    DeliveryRow, DeliveryState, RowKind, guard_summary, kind_icon, kind_name, owner_of, part_name,
    place_name,
};
use crate::icons::{IconKind, paint_icon};
use crate::theme::{Theme, cr, with_alpha};
use crate::tree_row::{fold_arrow, paint_focus};
use crate::widgets::{badge_text, elided, empty_state, meta, paint_badge, paint_left, pill_button};
use crate::{UiEvent, tr_delivery, tr_relations};
use awp_core::{
    DeliveryItem, DeliveryReport, DeliveryStatus, HarnessRecord, LoadedState, WorkspaceSnapshot,
};
use egui::{
    Align, Color32, CursorIcon, FontId, Layout, Pos2, Rect, RichText, Role, ScrollArea, Sense, Ui,
    Vec2, WidgetInfo,
};

const ROW: f32 = 28.0;
const INDENT: f32 = 18.0;
const REVISION: usize = 10;

pub struct DeliveryPage<'a> {
    pub snapshot: &'a WorkspaceSnapshot,
    pub report: Result<&'a DeliveryReport, &'a str>,
    pub chosen: Option<&'a str>,
    pub harnesses: &'a [Option<&'a HarnessRecord>],
    pub is_focused: bool,
}

#[derive(Default)]
pub struct DeliveryOutput {
    pub event: Option<UiEvent>,
    pub peek: bool,
    pub explain: bool,
    pub escape: bool,
    pub focused_row: Option<Rect>,
    pub table: Option<Rect>,
}

struct Columns {
    source: Option<Rect>,
    installed: Rect,
    loaded: Option<Rect>,
    tokens: Rect,
    on_demand: Rect,
    item: Rect,
}

impl Columns {
    fn of(row: Rect) -> Self {
        let widths = match row.width() {
            wide if wide > 860.0 => [130.0, 180.0, 110.0, 80.0, 96.0],
            middle if middle > 640.0 => [94.0, 150.0, 82.0, 62.0, 80.0],
            small if small > 480.0 => [0.0, 122.0, 72.0, 54.0, 74.0],
            _ => [0.0, 84.0, 0.0, 50.0, 74.0],
        };
        let mut right = row.right() - 10.0;
        let mut next = |width: f32| {
            let cell = Rect::from_min_max(
                Pos2::new(right - width, row.top()),
                Pos2::new(right - 6.0, row.bottom()),
            );
            right -= width;
            cell
        };
        let [source, installed, loaded, tokens, on_demand] = widths;
        let on_demand = next(on_demand);
        let tokens = next(tokens);
        let loaded = (loaded > 0.0).then(|| next(loaded));
        let installed = next(installed);
        let source = (source > 0.0).then(|| next(source));
        Self {
            source,
            installed,
            loaded,
            tokens,
            on_demand,
            item: Rect::from_min_max(row.min, Pos2::new(right - 8.0, row.bottom())),
        }
    }
}

pub(crate) fn short(revision: &str) -> &str {
    revision
        .char_indices()
        .nth(REVISION)
        .map_or(revision, |(end, _)| &revision[..end])
}

fn cell(ui: &Ui, rect: Rect, text: &str, color: Color32, is_code: bool) {
    let font = match is_code {
        true => FontId::monospace(11.5),
        false => FontId::proportional(12.0),
    };
    let galley = elided(ui.painter(), text, font, color, rect.width());
    paint_left(ui.painter(), rect.left_center(), galley);
}

fn number(ui: &Ui, rect: Rect, value: Option<u64>, theme: &Theme) {
    let (text, color) = match value {
        Some(value) => (value.to_string(), theme.text),
        None => (tr_delivery!(unknown).to_owned(), theme.text_faint),
    };
    let font = match value {
        Some(_) => FontId::monospace(11.5),
        None => FontId::proportional(12.0),
    };
    let galley = elided(ui.painter(), &text, font, color, rect.width());
    let left = rect.right() - galley.size().x;
    paint_left(ui.painter(), Pos2::new(left, rect.center().y), galley);
}

pub(crate) fn status_mark(
    status: DeliveryStatus,
    theme: &Theme,
) -> Option<(IconKind, &'static str, Color32)> {
    match status {
        DeliveryStatus::Drifted => Some((IconKind::Warning, tr_delivery!(drifted), theme.warn)),
        DeliveryStatus::Missing => Some((IconKind::Error, tr_delivery!(missing), theme.danger)),
        DeliveryStatus::Current | DeliveryStatus::Unknown => None,
    }
}

fn mark(ui: &Ui, rect: Rect, (icon, text, color): (IconKind, &str, Color32)) -> f32 {
    let center = rect.left_center() + Vec2::new(6.5, 0.0);
    let place = Rect::from_center_size(center, Vec2::splat(12.0));
    paint_icon(ui.painter(), place, icon, color, 1.4);
    let font = FontId::proportional(11.5);
    let galley = elided(ui.painter(), text, font, color, rect.width() - 17.0);
    let width = galley.size().x;
    paint_left(
        ui.painter(),
        rect.left_center() + Vec2::new(17.0, 0.0),
        galley,
    );
    width + 17.0
}

fn installed(ui: &Ui, rect: Rect, item: &DeliveryItem, theme: &Theme) {
    let mut rest = rect;
    let status = status_mark(item.status, theme);
    let has_room = status.is_none() || rect.width() > 100.0;
    if let Some(revision) = item.installed_rev.as_ref().filter(|_| has_room) {
        let galley = elided(
            ui.painter(),
            short(revision),
            FontId::monospace(11.5),
            theme.text,
            rect.width() * if status.is_some() { 0.5 } else { 1.0 },
        );
        *rest.left_mut() += galley.size().x + 8.0;
        paint_left(ui.painter(), rect.left_center(), galley);
    }
    if let Some(found) = status {
        mark(ui, rest, found);
    } else if item.installed_rev.is_none() {
        cell(ui, rect, tr_delivery!(unknown), theme.text_faint, false);
    }
}

fn title(ui: &Ui, rect: Rect, (name, note): (&str, &str), theme: &Theme) -> f32 {
    let font = FontId::proportional(12.5);
    let name = elided(ui.painter(), name, font, theme.text, rect.width());
    let mut left = rect.left() + name.size().x + 8.0;
    paint_left(ui.painter(), rect.left_center(), name);
    let space = rect.right() - left;
    if space > 40.0 {
        let font = FontId::proportional(11.0);
        let note = elided(ui.painter(), note, font, theme.text_faint, space);
        let width = note.size().x;
        paint_left(ui.painter(), Pos2::new(left, rect.center().y), note);
        left += width + 10.0;
    }
    left
}

fn item_cells(ui: &Ui, row: Rect, left: f32, item: &DeliveryItem, theme: &Theme) -> Option<Rect> {
    let columns = Columns::of(row);
    let icon = Pos2::new(left + 7.0, row.center().y);
    let icon = Rect::from_center_size(icon, Vec2::splat(13.0));
    paint_icon(
        ui.painter(),
        icon,
        kind_icon(item.kind),
        theme.text_dim,
        1.3,
    );
    let mut name = columns.item;
    *name.left_mut() = left + 20.0;
    let over = (IconKind::Warning, tr_delivery!(over_limit), theme.warn);
    let mut shown = name;
    let is_patched = !item.skill_patches.is_empty();
    for (is_marked, width) in [(item.exceeds_limit, 104.0), (is_patched, 66.0)] {
        if is_marked {
            *shown.right_mut() = (shown.right() - width).max(name.left() + 40.0);
        }
    }
    let end = title(ui, shown, (&item.name, kind_name(item.kind)), theme);
    *name.left_mut() = end.min(shown.right());
    if item.exceeds_limit {
        *name.left_mut() += mark(ui, name, over) + 8.0;
    }
    let patched = is_patched.then(|| patch_mark(ui, name, item.skill_patches.len(), theme));
    if let Some(source) = columns.source {
        match &item.source_rev {
            Some(revision) => cell(ui, source, short(revision), theme.text_dim, true),
            None => cell(ui, source, tr_delivery!(unknown), theme.text_faint, false),
        }
    }
    installed(ui, columns.installed, item, theme);
    if let Some(place) = columns.loaded {
        let (loaded, color) = loaded_name(item.loaded_state, theme);
        cell(ui, place, loaded, color, false);
    }
    number(ui, columns.tokens, item.owned_tokens, theme);
    number(ui, columns.on_demand, item.on_demand_tokens, theme);
    patched
}

fn patch_mark(ui: &Ui, rect: Rect, count: usize, theme: &Theme) -> Rect {
    let text = match count {
        1 => tr_relations!(skill_patch).to_owned(),
        count => [tr_relations!(skill_patch), &count.to_string()].join(" "),
    };
    let font = FontId::proportional(10.5);
    let color = badge_text(theme.accent2, theme);
    let text = elided(ui.painter(), &text, font, color, rect.width() - 12.0);
    let size = text.size() + Vec2::new(12.0, 4.0);
    let place = Pos2::new(rect.left(), rect.center().y - size.y * 0.5);
    let place = Rect::from_min_size(place, size);
    paint_badge(ui.painter(), place, text, theme.accent2);
    place
}

pub(crate) fn loaded_name(state: LoadedState, theme: &Theme) -> (&'static str, Color32) {
    match state {
        LoadedState::Unknown => (tr_delivery!(unknown), theme.text_faint),
        LoadedState::Loaded => (tr_delivery!(loaded_yes), theme.text),
        LoadedState::NotLoaded => (tr_delivery!(loaded_no), theme.warn),
    }
}

fn row_name(snapshot: &WorkspaceSnapshot, row: &DeliveryRow<'_>) -> String {
    match &row.kind {
        RowKind::Item(item) => item.name.clone(),
        RowKind::Path(_, path) => {
            let place = place_name(snapshot, owner_of(path));
            format!(tr_delivery!(also_through_fmt), place = place)
        }
        RowKind::LeftOut(count) => format!(tr_delivery!(left_out_fmt), count = count),
        RowKind::Omission(omission) => part_name(snapshot, &omission.id),
    }
}

fn row_cells(
    ui: &Ui,
    snapshot: &WorkspaceSnapshot,
    (rect, row): (Rect, &DeliveryRow<'_>),
    theme: &Theme,
) -> Option<Rect> {
    let left = rect.left() + 24.0 + f32::from(row.stop.depth) * INDENT;
    let name = row_name(snapshot, row);
    let plain = Rect::from_min_max(Pos2::new(left, rect.top()), rect.max);
    match &row.kind {
        RowKind::Item(item) => return item_cells(ui, rect, left, item, theme),
        RowKind::Path(item, _) => {
            let first = item.counted_at().map(owner_of).unwrap_or_default();
            let counted = first.last().map(|id| part_name(snapshot, id));
            let note = counted.unwrap_or_default();
            let note = format!(tr_delivery!(counted_in_fmt), place = note);
            let font = FontId::proportional(12.0);
            let note = elided(
                ui.painter(),
                &note,
                font,
                theme.text_dim,
                rect.width() * 0.4,
            );
            let place = rect.right() - 16.0 - note.size().x;
            paint_left(ui.painter(), Pos2::new(place, rect.center().y), note);
            let mut plain = plain;
            *plain.right_mut() = place - 12.0;
            cell(ui, plain, &name, theme.text_dim, false);
        }
        RowKind::LeftOut(_) => cell(ui, plain, &name, theme.text, false),
        RowKind::Omission(omission) => {
            let note = guard_summary(snapshot, &omission.id);
            let note = note.unwrap_or_else(|| omission.reason.clone());
            let end =
                Rect::from_center_size(Pos2::new(left + 7.0, rect.center().y), Vec2::splat(13.0));
            let icon = match omission.id.contains("guard:") {
                true => IconKind::Guard,
                false => IconKind::Principle,
            };
            paint_icon(ui.painter(), end, icon, theme.text_dim, 1.3);
            let mut plain = plain;
            *plain.left_mut() += 20.0;
            title(ui, plain, (&name, &note), theme);
        }
    }
    None
}

fn header(ui: &mut Ui, theme: &Theme) {
    let size = Vec2::new(ui.available_width(), 22.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let columns = Columns::of(rect);
    let mut item = columns.item;
    *item.left_mut() += 24.0;
    for (place, text) in [
        (Some(item), tr_delivery!(item)),
        (columns.source, tr_delivery!(source)),
        (Some(columns.installed), tr_delivery!(installed)),
        (columns.loaded, tr_delivery!(loaded)),
    ] {
        if let Some(place) = place {
            cell(ui, place, text, theme.text_faint, false);
        }
    }
    for (place, text) in [
        (columns.tokens, tr_delivery!(tokens)),
        (columns.on_demand, tr_delivery!(on_demand)),
    ] {
        let font = FontId::proportional(12.0);
        let text = elided(ui.painter(), text, font, theme.text_faint, place.width());
        let left = place.right() - text.size().x;
        paint_left(ui.painter(), Pos2::new(left, place.center().y), text);
    }
    let line = egui::Stroke::new(1.0_f32, theme.stroke);
    ui.painter().hline(rect.x_range(), rect.bottom(), line);
}

fn harness_picker(
    ui: &mut Ui,
    page: &DeliveryPage<'_>,
    state: &mut DeliveryState,
    theme: &Theme,
) -> Option<UiEvent> {
    let chosen = page.chosen;
    let record = page.harnesses.iter().flatten();
    let record = record.into_iter().find(|item| Some(&*item.id) == chosen);
    let mut event = None;
    ui.horizontal(|ui| {
        ui.label(meta(tr_delivery!(harness), theme));
        if page.harnesses.iter().flatten().count() == 0 {
            ui.label(meta(tr_delivery!(no_harness), theme))
                .on_hover_text(tr_delivery!(no_harness_hint));
            return;
        }
        for harness in page.harnesses {
            let id = harness.map(|item| item.id.as_str());
            let name = harness.map_or(tr_delivery!(no_harness), |item| &item.name);
            let button = pill_button(ui, None, name, id == chosen, theme);
            if id == chosen && state.on_harness && page.is_focused {
                paint_focus(ui, button.rect.expand(2.0), theme);
            }
            if button.clicked() {
                event = Some(UiEvent::UseHarness(id.map(str::to_owned)));
            }
        }
        if let Some(record) = record {
            let limit = record
                .file_char_limit
                .map(|limit| format!(tr_delivery!(chars_fmt), count = limit));
            let facts = [
                (tr_delivery!(file_limit), limit),
                (tr_delivery!(trust_rule), record.trust_rule.clone()),
            ];
            let facts = facts.into_iter();
            let facts = facts.filter_map(|(name, value)| Some([name, &value?].join(": ")));
            let facts: Vec<_> = facts.collect();
            let text = meta(facts.join(" · "), theme).color(theme.text_faint);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(egui::Label::new(text).truncate());
            });
        }
    });
    event
}

fn budget_strip(ui: &mut Ui, report: &DeliveryReport, theme: &Theme) {
    let is_over = report
        .owned_budget
        .is_some_and(|budget| report.owned_tokens > budget);
    let or_unknown = |size: Option<u64>| {
        size.map_or_else(|| tr_delivery!(unknown).to_owned(), |size| size.to_string())
    };
    let owned = match (report.known_owned(), report.owned_budget) {
        (Some(used), Some(budget)) => {
            format!(tr_delivery!(of_budget_fmt), used = used, budget = budget)
        }
        (used, _) => or_unknown(used),
    };
    let total = match report.known_total() {
        Some(known) if report.is_lower_bound() => {
            format!(tr_delivery!(at_least_fmt), count = known)
        }
        known => or_unknown(known),
    };
    let runtime = report.runtime_tokens;
    let runtime = runtime.map_or_else(|| "?".to_owned(), |tokens| tokens.to_string());
    let on_demand = or_unknown(report.known_on_demand());
    let size = Vec2::new(ui.available_width(), 46.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        cr(8.0),
        theme.surface,
        egui::Stroke::new(1.0_f32, theme.stroke),
        egui::StrokeKind::Inside,
    );
    let width = rect.width() / 4.0;
    let mut spoken = Vec::new();
    for (place, (name, value)) in [
        (tr_delivery!(our_text), &owned),
        (tr_delivery!(on_demand), &on_demand),
        (tr_delivery!(runtime), &runtime),
        (tr_delivery!(total), &total),
    ]
    .into_iter()
    .enumerate()
    {
        let left = rect.left() + width * place as f32 + 12.0;
        let is_warned = place == 0 && is_over;
        let color = if is_warned { theme.danger } else { theme.text };
        let small = FontId::proportional(11.0);
        let name = match is_warned {
            true => [name, tr_delivery!(over_budget)].join(" · "),
            false => name.to_owned(),
        };
        let label = elided(painter, &name, small, theme.text_dim, width - 16.0);
        paint_left(painter, Pos2::new(left, rect.top() + 14.0), label);
        let font = FontId::proportional(14.0);
        let text = elided(painter, value, font, color, width - 16.0);
        paint_left(painter, Pos2::new(left, rect.top() + 31.0), text);
        spoken.push([&name, value.as_str()].map(str::to_owned).join(" "));
    }
    if let Some(budget) = report.owned_budget.filter(|budget| *budget > 0) {
        let share = (report.owned_tokens as f32 / budget as f32).min(1.0);
        let track = Rect::from_min_size(
            Pos2::new(rect.left() + 12.0, rect.bottom() - 6.0),
            Vec2::new(width - 24.0, 3.0),
        );
        painter.rect_filled(track, cr(1.5), with_alpha(theme.neutral, 0.6));
        let mut used = track;
        used.set_width(track.width() * share);
        let color = if is_over { theme.danger } else { theme.accent };
        painter.rect_filled(used, cr(1.5), color);
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, spoken.join(", ")));
}

fn move_harness(page: &DeliveryPage<'_>, is_next: bool) -> Option<UiEvent> {
    let ids = page.harnesses.iter();
    let ids: Vec<_> = ids.map(|item| item.map(|item| item.id.as_str())).collect();
    let place = ids.iter().position(|id| *id == page.chosen)?;
    let next = match is_next {
        true => place + 1,
        false => place.checked_sub(1)?,
    };
    let harness = ids.get(next)?.map(str::to_owned);
    Some(UiEvent::UseHarness(harness))
}

pub(crate) fn opened(row: &DeliveryRow<'_>) -> Option<UiEvent> {
    let (id, span) = match &row.kind {
        RowKind::Item(item) | RowKind::Path(item, _) => (&item.id, &item.span),
        RowKind::Omission(omission) => (&omission.id, &omission.span),
        RowKind::LeftOut(_) => return None,
    };
    Some(UiEvent::OpenSource {
        id: id.clone(),
        span: span.clone()?,
    })
}

fn press(
    page: &DeliveryPage<'_>,
    rows: &[DeliveryRow<'_>],
    (keys, state): (&[NavKey], &mut DeliveryState),
    output: &mut DeliveryOutput,
) {
    let stops: Vec<Stop> = rows.iter().map(|row| row.stop.clone()).collect();
    for key in keys {
        if state.on_harness {
            match key {
                NavKey::Left => output.event = move_harness(page, false),
                NavKey::Right => output.event = move_harness(page, true),
                NavKey::Down | NavKey::Open => state.on_harness = false,
                NavKey::Escape => output.escape = true,
                _ => {}
            }
            continue;
        }
        match state.cursor.step(*key, &stops) {
            Some(Step::Fold(key, is_open)) => state.fold(key, is_open),
            Some(Step::Open(key)) => {
                let row = rows.iter().find(|row| row.stop.key == key);
                if let Some(row) = row.filter(|row| matches!(row.kind, RowKind::LeftOut(_))) {
                    state.fold(key, row.stop.is_open == Some(false));
                } else {
                    output.event = row.and_then(opened);
                    output.explain = output.event.is_none();
                }
            }
            Some(Step::Peek) => output.peek = true,
            Some(Step::Above) => state.on_harness = page.harnesses.len() > 1,
            Some(Step::Escape) => output.escape = true,
            Some(Step::Into(_) | Step::Out) | None => {}
        }
    }
}

pub fn delivery_view(
    ui: &mut Ui,
    page: &DeliveryPage<'_>,
    keys: &[NavKey],
    state: &mut DeliveryState,
    theme: &Theme,
) -> DeliveryOutput {
    let mut output = DeliveryOutput::default();
    let report = match page.report {
        Ok(report) => report,
        Err(detail) => {
            state.on_harness = page.harnesses.len() > 1;
            press(page, &[], (keys, state), &mut output);
            output.event = harness_picker(ui, page, state, theme).or(output.event);
            unresolved(ui, detail, theme);
            return output;
        }
    };
    press(page, &state.rows(report), (keys, state), &mut output);
    let picked = harness_picker(ui, page, state, theme);
    budget_strip(ui, report, theme);
    let rows = state.rows(report);
    let stops: Vec<Stop> = rows.iter().map(|row| row.stop.clone()).collect();
    state.cursor.settle(&stops);
    if rows.is_empty() {
        let hint = tr_delivery!(nothing_delivered_hint);
        let title = tr_delivery!(nothing_delivered);
        empty_state(ui, IconKind::Loadout, title, hint, theme);
        output.event = picked.or(output.event);
        return output;
    }
    header(ui, theme);
    let follow = state.cursor.take_follow();
    let mut folded = None;
    let salt = ("delivery", report.receiver.id());
    let shown = ScrollArea::vertical()
        .id_salt(salt)
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for row in &rows {
                let size = Vec2::new(ui.available_width(), ROW);
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let is_here = state.cursor.is_at(&row.stop.key);
                if is_here && follow {
                    ui.scroll_to_rect(rect, None);
                }
                if is_here {
                    output.focused_row = Some(rect);
                }
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let id = ui.make_persistent_id(("delivery-row", &row.stop.key));
                let response = ui
                    .interact(rect, id, Sense::CLICK)
                    .on_hover_cursor(CursorIcon::PointingHand);
                response.widget_info(|| {
                    let name = row_name(page.snapshot, row);
                    WidgetInfo::selected(Role::Row, true, is_here, name)
                });
                if response.hovered() {
                    let fill = with_alpha(theme.surface_hi, 0.6);
                    ui.painter().rect_filled(rect, cr(6.0), fill);
                }
                if is_here {
                    let fill = with_alpha(theme.accent, 0.14);
                    ui.painter().rect_filled(rect, cr(6.0), fill);
                    if page.is_focused && !state.on_harness {
                        paint_focus(ui, rect, theme);
                    }
                }
                if let Some(is_open) = row.stop.is_open {
                    let left = rect.left() + 2.0;
                    let place = Pos2::new(left + 9.0, rect.center().y);
                    if fold_arrow(ui, (id, place), is_open, theme) {
                        folded = Some((row.stop.key.clone(), !is_open));
                    }
                }
                let patched = row_cells(ui, page.snapshot, (rect, row), theme);
                let patches = match &row.kind {
                    RowKind::Item(item) => item.skill_patches.as_slice(),
                    _ => &[],
                };
                if let (Some(place), Some(patch)) = (patched, patches.first()) {
                    let link = ui.interact(place, id.with("patch"), Sense::click());
                    let name = tr_relations!(skill_patch_hint);
                    link.widget_info(|| WidgetInfo::labeled(Role::Link, true, name));
                    let link = link.on_hover_cursor(CursorIcon::PointingHand);
                    if link.on_hover_text(name).clicked() {
                        output.event = Some(UiEvent::Select(patch.clone().into()));
                    }
                }
                if response.clicked() {
                    state.cursor.put(row.stop.key.clone());
                    state.cursor.take_follow();
                    state.on_harness = false;
                }
                if response.double_clicked() {
                    output.event = opened(row);
                    output.explain = output.event.is_none();
                }
            }
        });
    let mut table = shown.inner_rect;
    table.set_height(table.height().min(shown.content_size.y));
    output.table = Some(table);
    if let Some((key, is_open)) = folded {
        state.fold(key, is_open);
    }
    output.event = picked.or(output.event);
    output
}

fn unresolved(ui: &mut Ui, detail: &str, theme: &Theme) {
    let title = tr_delivery!(cannot_resolve);
    empty_state(ui, IconKind::Error, title, detail, theme);
}

pub(crate) fn heading(ui: &mut Ui, text: &str, theme: &Theme) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).size(12.5).strong().color(theme.text));
}
