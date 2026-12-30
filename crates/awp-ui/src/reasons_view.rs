use crate::cursor::{Cursor, NavKey, PageOutput, flat};
use crate::icons::{IconKind, paint_icon};
use crate::standing::{Standing, group_color};
use crate::theme::{Theme, cr, with_alpha};
use crate::tree_row::paint_focus;
use crate::view_filter::{Index, ViewFilter};
use crate::widgets::{badge_text, elided, empty_state, meta, paint_badge, paint_left, pill_button};
use crate::{UiEvent, labels, tr, tr_delivery, tr_relations};
use awp_core::{AnyEntityId, ApprovalGroup, WorkspaceSnapshot};
use egui::{
    CursorIcon, FontId, Pos2, Rect, RichText, Role, ScrollArea, Sense, Stroke, Ui, Vec2, WidgetInfo,
};
use std::cmp::{Ordering, Reverse};

const ROW: f32 = 28.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ReasonSort {
    #[default]
    Default,
    Priority,
    Confidence,
    ReviewDue,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReasonsState {
    pub sort: ReasonSort,
    pub shows_map: bool,
    pub cursor: Cursor,
}

const GROUPS: [ApprovalGroup; 4] = [
    ApprovalGroup::InForce,
    ApprovalGroup::WaitingForRuling,
    ApprovalGroup::NoStatus,
    ApprovalGroup::Retired,
];

fn known_first<T: Ord>(a: Option<T>, b: Option<T>) -> Ordering {
    (a.is_none(), a).cmp(&(b.is_none(), b))
}

impl ReasonSort {
    const ALL: [(Self, &'static str, &'static str); 4] = [
        (Self::Default, tr_relations!(sort_default), ""),
        (
            Self::Priority,
            tr_relations!(sort_priority),
            tr_relations!(sort_priority_hint),
        ),
        (
            Self::Confidence,
            tr_relations!(sort_confidence),
            tr_relations!(sort_confidence_hint),
        ),
        (
            Self::ReviewDue,
            tr_relations!(sort_review),
            tr_relations!(sort_review_hint),
        ),
    ];

    fn compare(self, a: &Standing<'_>, b: &Standing<'_>) -> Ordering {
        match self {
            Self::Default => Ordering::Equal,
            Self::Priority => known_first(a.priority, b.priority),
            Self::Confidence => known_first(a.confidence.map(Reverse), b.confidence.map(Reverse)),
            Self::ReviewDue => known_first(a.review_by, b.review_by),
        }
    }
}

pub(crate) fn ranked<'a, T>(
    items: Vec<T>,
    sort: ReasonSort,
    standing: impl Fn(&T) -> Standing<'a>,
) -> Vec<(ApprovalGroup, Vec<T>)> {
    let mut groups: Vec<_> = GROUPS.map(|group| (group, Vec::new())).into();
    for item in items {
        let group = standing(&item).group;
        let place = groups.iter_mut().find(|(known, _)| *known == group);
        if let Some((_, members)) = place {
            members.push(item);
        }
    }
    groups.retain(|(_, members)| !members.is_empty());
    for (_, members) in &mut groups {
        members.sort_by(|a, b| sort.compare(&standing(a), &standing(b)));
    }
    groups
}

pub(crate) fn sort_picker(ui: &mut Ui, sort: &mut ReasonSort, theme: &Theme) {
    ui.label(meta(tr_relations!(sort), theme));
    for (kind, title, hint) in ReasonSort::ALL {
        let button = pill_button(ui, None, title, *sort == kind, theme);
        let button = match hint.is_empty() {
            true => button,
            false => button.on_hover_text(hint),
        };
        if button.clicked() {
            *sort = kind;
        }
    }
}

struct Reason<'a> {
    id: AnyEntityId,
    name: String,
    statement: &'a str,
    standing: Standing<'a>,
}

fn reasons<'a>(snapshot: &'a WorkspaceSnapshot, filter: ViewFilter<'_>) -> Vec<Reason<'a>> {
    let index = Index::new(snapshot);
    let mut found = Vec::new();
    macro_rules! collect {
        ($($items:ident: $text:ident),+) => {
            $(for item in &snapshot.$items {
                let id = AnyEntityId::from(item.id.clone());
                if filter.holds_entity(&index, &id, &item.span.file) {
                    found.push(Reason {
                        name: index.label(&id),
                        statement: &item.$text,
                        standing: item.into(),
                        id,
                    });
                }
            })+
        };
    }
    collect!(visions: statement, premises: statement, principles: rule);
    found
}

struct Columns {
    name: Rect,
    status: Rect,
    priority: Rect,
    confidence: Rect,
    review_by: Rect,
    review_when: Rect,
}

impl Columns {
    fn of(row: Rect, has_triggers: bool) -> Self {
        let trigger = if has_triggers { 170.0 } else { 0.0 };
        let widths = match row.width() {
            wide if wide > 780.0 => [96.0, 62.0, 104.0, 176.0, trigger],
            middle if middle > 600.0 => [92.0, 56.0, 86.0, 172.0, 0.0],
            _ => [0.0, 50.0, 76.0, 168.0, 0.0],
        };
        let mut right = row.right() - 8.0;
        let mut next = |width: f32| {
            let left = right - width;
            let inner = (right - 8.0).max(left);
            let cell =
                Rect::from_min_max(Pos2::new(left, row.top()), Pos2::new(inner, row.bottom()));
            right = left;
            cell
        };
        let [status, priority, confidence, review_by, review_when] = widths;
        let review_when = next(review_when);
        let review_by = next(review_by);
        let confidence = next(confidence);
        let priority = next(priority);
        let status = next(status);
        Self {
            name: Rect::from_min_max(row.min, Pos2::new(right - 8.0, row.bottom())),
            status,
            priority,
            confidence,
            review_by,
            review_when,
        }
    }
}

fn cell(ui: &Ui, rect: Rect, text: &str, color: egui::Color32) -> f32 {
    if rect.width() < 10.0 {
        return 0.0;
    }
    let font = FontId::proportional(12.0);
    let text = elided(ui.painter(), text, font, color, rect.width());
    let width = text.size().x;
    paint_left(ui.painter(), rect.left_center(), text);
    width
}

fn heading(ui: &mut Ui, has_triggers: bool, theme: &Theme) {
    let size = Vec2::new(ui.available_width(), 22.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let columns = Columns::of(rect, has_triggers);
    let mut name = columns.name;
    *name.left_mut() += 28.0;
    for (place, text) in [
        (name, tr_delivery!(item)),
        (columns.status, tr_relations!(status)),
        (columns.priority, tr_delivery!(priority)),
        (columns.confidence, tr_delivery!(confidence)),
        (columns.review_by, tr_relations!(review_by)),
        (columns.review_when, tr_delivery!(review_when)),
    ] {
        cell(ui, place, text, theme.text_faint);
    }
    let line = Stroke::new(1.0_f32, theme.stroke);
    ui.painter().hline(rect.x_range(), rect.bottom(), line);
}

fn cells(
    ui: &Ui,
    (rect, has_triggers): (Rect, bool),
    reason: &Reason<'_>,
    today: &str,
    theme: &Theme,
) {
    let columns = Columns::of(rect, has_triggers);
    let standing = &reason.standing;
    let icon = Pos2::new(rect.left() + 16.0, rect.center().y);
    let icon = Rect::from_center_size(icon, Vec2::splat(13.0));
    let kind = reason.id.kind();
    let painter = ui.painter();
    paint_icon(
        painter,
        icon,
        IconKind::for_symbol(kind),
        theme.text_dim,
        1.3,
    );
    let mut name = columns.name;
    *name.left_mut() += 28.0;
    let noted = (name.width() * 0.28).min(200.0);
    let mut side = name;
    *side.left_mut() = name.right() - noted;
    *name.right_mut() = side.left() - 10.0;
    if name.width() < 160.0 {
        *name.right_mut() = side.right();
        side.set_width(0.0);
    }
    cell(ui, name, reason.statement, theme.text);
    cell(ui, side, &reason.name, theme.text_faint);
    let status = match standing.status.is_empty() {
        true => labels::approval_group(standing.group),
        false => standing.status,
    };
    let color = badge_text(group_color(standing.group, theme), theme);
    cell(ui, columns.status, status, color);
    let unset = "–";
    let priority = standing.priority.map(|value| value.to_string());
    let (text, color) = match &priority {
        Some(value) => (value.as_str(), theme.text),
        None => (unset, theme.text_faint),
    };
    cell(ui, columns.priority, text, color);
    if let Some(value) = standing.confidence {
        let text = format!(tr_relations!(percent_fmt), value = value);
        cell(ui, columns.confidence, &text, theme.text);
        let track = Rect::from_min_max(
            Pos2::new(columns.confidence.left() + 38.0, rect.center().y - 2.0),
            Pos2::new(columns.confidence.right(), rect.center().y + 2.0),
        );
        painter.rect_filled(track, cr(2.0), with_alpha(theme.neutral, 0.35));
        let mut sure = track;
        sure.set_width(track.width() * f32::from(value.min(100)) / 100.0);
        painter.rect_filled(sure, cr(2.0), theme.accent);
    } else {
        cell(ui, columns.confidence, unset, theme.text_faint);
    }
    let is_overdue = standing.is_overdue(today);
    let date = standing.review_by.unwrap_or(unset);
    let color = match (standing.review_by, is_overdue) {
        (None, _) => theme.text_faint,
        (_, true) => badge_text(theme.danger, theme),
        (_, false) => theme.text,
    };
    let used = cell(ui, columns.review_by, date, color);
    if is_overdue {
        let text = tr_relations!(review_overdue).to_owned();
        let font = FontId::proportional(10.5);
        let text = painter.layout_no_wrap(text, font, badge_text(theme.danger, theme));
        let size = text.size() + Vec2::new(12.0, 4.0);
        let left = columns.review_by.left() + used + 8.0;
        let place = Pos2::new(left, rect.center().y - size.y * 0.5);
        paint_badge(
            painter,
            Rect::from_min_size(place, size),
            text,
            theme.danger,
        );
    }
    let review = standing.review_when.unwrap_or(unset);
    let color = match standing.review_when {
        Some(_) => theme.text_dim,
        None => theme.text_faint,
    };
    cell(ui, columns.review_when, review, color);
}

pub fn reason_modes(ui: &mut Ui, state: &mut ReasonsState, theme: &Theme) {
    ui.horizontal(|ui| {
        for (icon, title, is_map) in [
            (IconKind::Menu, tr_relations!(ranking), false),
            (IconKind::Lineage, tr_relations!(tenet_map), true),
        ] {
            let is_on = state.shows_map == is_map;
            if pill_button(ui, Some(icon), title, is_on, theme).clicked() {
                state.shows_map = is_map;
            }
        }
    });
}

pub fn reasons_overview(
    ui: &mut Ui,
    (snapshot, today): (&WorkspaceSnapshot, &str),
    filter: ViewFilter<'_>,
    (keys, is_focused, state): (&[NavKey], bool, &mut ReasonsState),
    theme: &Theme,
) -> PageOutput {
    let mut output = PageOutput::default();
    ui.horizontal_wrapped(|ui| sort_picker(ui, &mut state.sort, theme));
    let groups = ranked(reasons(snapshot, filter), state.sort, |item| item.standing);
    if groups.is_empty() {
        let (title, hint) = (tr!(no_items), tr!(no_items_hint));
        empty_state(ui, IconKind::Premise, title, hint, theme);
        return output;
    }
    let items = || groups.iter().flat_map(|(_, items)| items);
    let stops: Vec<_> = items().map(|item| flat(item.id.as_str())).collect();
    let opened = output.walk(&mut state.cursor, keys, &stops);
    let opened = opened.and_then(|key| items().find(|item| item.id.as_str() == key));
    output.event = opened.map(|item| UiEvent::Select(item.id.clone()));
    let follow = state.cursor.take_follow();
    let has_triggers = items().any(|item| item.standing.review_when.is_some());
    heading(ui, has_triggers, theme);
    ScrollArea::vertical()
        .id_salt("reasons")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (group, items) in &groups {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    let color = group_color(*group, theme);
                    ui.painter().circle_filled(dot.center(), 4.0, color);
                    let title = RichText::new(labels::approval_group(*group)).size(12.5);
                    ui.label(title.strong().color(theme.text));
                    ui.label(meta(items.len().to_string(), theme));
                });
                for item in items {
                    let is_here = state.cursor.is_at(item.id.as_str());
                    let size = Vec2::new(ui.available_width(), ROW);
                    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                    if is_here && follow {
                        ui.scroll_to_rect(rect, None);
                    }
                    if is_here {
                        output.focused = Some((rect, item.id.to_string()));
                    }
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let id = ui.make_persistent_id(("reason", item.id.as_str()));
                    let response = ui.interact(rect, id, Sense::CLICK);
                    response.widget_info(|| {
                        WidgetInfo::selected(Role::Row, true, is_here, item.statement)
                    });
                    list_row(ui, (rect, is_here, is_focused), response.hovered(), theme);
                    cells(ui, (rect, has_triggers), item, today, theme);
                    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        state.cursor.put(item.id.as_str());
                        output.event = Some(UiEvent::Select(item.id.clone()));
                    }
                }
            }
        });
    output
}

pub(crate) fn list_row(
    ui: &Ui,
    (rect, is_here, is_focused): (Rect, bool, bool),
    is_hovered: bool,
    theme: &Theme,
) {
    if is_hovered {
        let fill = with_alpha(theme.surface_hi, 0.6);
        ui.painter().rect_filled(rect, cr(6.0), fill);
    }
    if is_here {
        let fill = with_alpha(theme.accent, 0.14);
        ui.painter().rect_filled(rect, cr(6.0), fill);
        if is_focused {
            paint_focus(ui, rect, theme);
        }
    }
}
