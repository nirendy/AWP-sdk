use crate::icons::{IconKind, paint_icon};
use crate::theme::{Theme, cr, with_alpha};
use crate::widgets::{elided, empty_state, meta, paint_left};
use crate::{labels, tr};
use awp_core::{AnyEntityId, FileId, WorkspaceSnapshot};
use egui::{
    Align, Align2, CursorIcon, FontId, Id, Key, Margin, Modifiers, Pos2, Rect, Response, Role,
    ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, WidgetInfo,
};

const ROW_HEIGHT: f32 = 34.0;
const VISIBLE_ROWS: f32 = 9.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteEntry<T> {
    pub value: T,
    pub title: String,
    pub detail: String,
    pub icon: IconKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaletteState {
    pub open: bool,
    pub query: String,
    pub selected: usize,
}

impl PaletteState {
    pub fn toggle(&mut self) {
        *self = Self {
            open: !self.open,
            ..Self::default()
        };
    }

    fn step(&mut self, down: usize, up: usize, count: usize) {
        if count > 0 {
            let start = self.selected.min(count - 1) + down;
            self.selected = (start + count - up % count) % count;
        } else {
            self.selected = 0;
        }
    }
}

pub fn symbol_entries(snapshot: &WorkspaceSnapshot) -> Vec<PaletteEntry<AnyEntityId>> {
    snapshot
        .symbols
        .iter()
        .map(|symbol| PaletteEntry {
            value: symbol.id.clone(),
            title: symbol.label().to_owned(),
            detail: [
                labels::symbol_kind(symbol.kind),
                symbol.display_name.as_ref().map_or("", |_| &symbol.symbol),
                symbol.module.as_str(),
                &symbol.summary,
            ]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
            icon: IconKind::for_symbol(symbol.kind),
        })
        .collect()
}

pub fn document_entries(snapshot: &WorkspaceSnapshot) -> Vec<PaletteEntry<FileId>> {
    snapshot
        .documents
        .iter()
        .map(|document| PaletteEntry {
            value: document.id.clone(),
            title: document.title.clone(),
            detail: [
                labels::document_kind(document.kind),
                &labels::scope(&document.scope, Some(snapshot)),
                document.id.as_str(),
            ]
            .join(" · "),
            icon: IconKind::Document,
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Match {
    Exact,
    Prefix,
    Word,
    Substring,
    Letters(usize),
    Detail,
}

fn title_match(title: &str, query: &str) -> Option<Match> {
    let lower = title.to_lowercase();
    if lower == query {
        return Some(Match::Exact);
    }
    if lower.starts_with(query) {
        return Some(Match::Prefix);
    }
    let words = awp_core::kebab_slug(title).replace('-', " ");
    if words.split(' ').any(|word| word.starts_with(query)) || words.contains(query) {
        return Some(Match::Word);
    }
    if lower.contains(query) {
        return Some(Match::Substring);
    }
    let mut letters = lower.chars().enumerate();
    let mut first = None;
    let mut last = 0;
    for wanted in query.chars().filter(|c| !c.is_whitespace()) {
        let (index, _) = letters.find(|&(_, letter)| letter == wanted)?;
        first.get_or_insert(index);
        last = index;
    }
    first.map(|first| Match::Letters(last - first))
}

fn matching<T>(entries: &[PaletteEntry<T>], query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return (0..entries.len()).collect();
    }
    let mut found: Vec<_> = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            title_match(&entry.title, &query)
                .or_else(|| {
                    entry
                        .detail
                        .to_lowercase()
                        .contains(&query)
                        .then_some(Match::Detail)
                })
                .map(|rank| (rank, index))
        })
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, index)| index).collect()
}

pub fn command_palette_modal<T: Clone>(
    ctx: &egui::Context,
    state: &mut PaletteState,
    entries: &[PaletteEntry<T>],
    theme: &Theme,
) -> Option<T> {
    if !state.open {
        return None;
    }
    let (up, down, enter) = ctx.input_mut(|input| {
        (
            input.count_and_consume_key(Modifiers::NONE, Key::ArrowUp),
            input.count_and_consume_key(Modifiers::NONE, Key::ArrowDown),
            input.consume_key(Modifiers::NONE, Key::Enter),
        )
    });
    let id = Id::unique("awp-command-palette");
    let width = (ctx.content_rect().width() - 32.0).clamp(200.0, 620.0);
    let modal = egui::Modal::new(id)
        .area(egui::Modal::default_area(id).anchor(Align2::CENTER_TOP, Vec2::new(0.0, 72.0)))
        .frame(
            egui::Frame::new()
                .fill(theme.surface)
                .stroke(Stroke::new(1.0_f32, theme.stroke))
                .corner_radius(cr(12.0))
                .inner_margin(Margin::same(10)),
        )
        .show(ctx, |ui| {
            ui.set_width(width);
            let changed = query_field(ui, id, &mut state.query, theme);
            let found = matching(entries, &state.query);
            if changed {
                state.selected = 0;
            }
            state.step(down, up, found.len());
            let mut chosen = enter.then(|| found.get(state.selected).copied()).flatten();
            ui.add_space(6.0);
            if found.is_empty() {
                empty_state(
                    ui,
                    IconKind::Search,
                    tr!(command_palette_empty),
                    tr!(command_palette_empty_hint),
                    theme,
                );
            } else {
                chosen = result_list(ui, entries, &found, state, up + down > 0 || changed, theme)
                    .or(chosen);
            }
            ui.add_space(4.0);
            ui.label(meta(tr!(command_palette_keys), theme).color(theme.text_faint));
            chosen
        });
    let chosen = modal.inner.map(|index| entries[index].value.clone());
    if chosen.is_some() || modal.should_close() {
        *state = PaletteState::default();
        ctx.request_repaint();
    }
    chosen
}

fn query_field(ui: &mut Ui, id: Id, query: &mut String, theme: &Theme) -> bool {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
        paint_icon(
            ui.painter(),
            rect.shrink(6.0),
            IconKind::Search,
            theme.accent,
            1.5,
        );
        let response = ui.add(
            TextEdit::singleline(query)
                .id(id.with("query"))
                .hint_text(tr!(command_palette_hint))
                .font(FontId::proportional(15.0))
                .frame(egui::Frame::NONE)
                .desired_width(f32::INFINITY),
        );
        response.request_focus();
        response.changed()
    })
    .inner
}

fn result_list<T>(
    ui: &mut Ui,
    entries: &[PaletteEntry<T>],
    found: &[usize],
    state: &mut PaletteState,
    follow: bool,
    theme: &Theme,
) -> Option<usize> {
    let mut chosen = None;
    let spacing = 2.0;
    ui.spacing_mut().item_spacing.y = spacing;
    let mut area = ScrollArea::vertical()
        .id_salt("results")
        .max_height((ROW_HEIGHT + spacing) * VISIBLE_ROWS)
        .auto_shrink([false, true]);
    if follow {
        let above = state.selected as f32 - (VISIBLE_ROWS - 1.0) * 0.5;
        area = area.vertical_scroll_offset(above.max(0.0) * (ROW_HEIGHT + spacing));
    }
    area.show_rows(ui, ROW_HEIGHT, found.len(), |ui, rows| {
        for row in rows {
            let response = result_row(ui, &entries[found[row]], row == state.selected, theme);
            if response.hovered() && ui.input(|input| input.pointer.is_moving()) {
                state.selected = row;
            }
            if response.clicked() {
                chosen = Some(found[row]);
            }
        }
    });
    chosen
}

fn result_row<T>(ui: &mut Ui, entry: &PaletteEntry<T>, selected: bool, theme: &Theme) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HEIGHT), Sense::click());
    response.widget_info(|| {
        WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, &entry.title)
    });
    let painter = ui.painter();
    if selected {
        painter.rect(
            rect,
            cr(7.0),
            with_alpha(theme.accent, 0.18),
            Stroke::new(1.0_f32, with_alpha(theme.accent, 0.45)),
            StrokeKind::Inside,
        );
    }
    let center = rect.center().y;
    paint_icon(
        painter,
        Rect::from_center_size(Pos2::new(rect.left() + 18.0, center), Vec2::splat(15.0)),
        entry.icon,
        if selected {
            theme.accent
        } else {
            theme.text_dim
        },
        1.4,
    );
    let left = rect.left() + 34.0;
    let space = rect.right() - 10.0 - left;
    let title = elided(
        painter,
        &entry.title,
        FontId::proportional(13.0),
        theme.text,
        space * 0.6,
    );
    let detail_left = left + title.size().x + 12.0;
    paint_left(painter, Pos2::new(left, center), title);
    let detail = elided(
        painter,
        &entry.detail,
        FontId::proportional(11.5),
        theme.text_dim,
        rect.right() - 10.0 - detail_left,
    );
    let size = detail.size();
    let pos = Align2([Align::Max, Align::Center]).anchor_size(rect.right_center(), size);
    paint_left(
        painter,
        Pos2::new(pos.left().max(detail_left + 10.0) - 10.0, center),
        detail,
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, detail: &str) -> PaletteEntry<()> {
        PaletteEntry {
            value: (),
            title: title.into(),
            detail: detail.into(),
            icon: IconKind::Skill,
        }
    }

    fn titles(query: &str) -> Vec<String> {
        let entries = [
            entry("CodeReview", "Skill · sample"),
            entry("Preview", "Skill · sample"),
            entry("Review", "Workflow · sample"),
            entry("ReviewNotes", "Skill · sample"),
            entry("Glossary", "Term · review"),
        ];
        matching(&entries, query)
            .into_iter()
            .map(|index| entries[index].title.clone())
            .collect()
    }

    #[test]
    fn stronger_title_matches_come_first() {
        assert_eq!(
            titles(" review "),
            ["Review", "ReviewNotes", "CodeReview", "Preview", "Glossary"]
        );
        assert_eq!(titles(&["code", "review"].join(" ")), ["CodeReview"]);
        assert_eq!(titles("cdrv"), ["CodeReview"]);
        assert!(titles("zzz").is_empty());
        assert_eq!(titles("").len(), 5);
    }

    #[test]
    fn selection_wraps_and_survives_a_shorter_result_list() {
        let mut state = PaletteState::default();
        state.step(0, 1, 3);
        assert_eq!(state.selected, 2);
        state.step(1, 0, 3);
        assert_eq!(state.selected, 0);
        state.selected = 9;
        state.step(0, 0, 2);
        assert_eq!(state.selected, 1);
        state.step(1, 0, 0);
        assert_eq!(state.selected, 0);
    }
}
