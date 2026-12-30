use crate::delivery_rows::part_name;
use crate::icons::{IconKind, paint_icon};
use crate::theme::{Theme, cr, with_alpha};
use crate::widgets::{badge_text, elided, empty_state, paint_left};
use crate::{tr_relations, tr_views};
use awp_core::{Responsibility, WorkspaceSnapshot};
use egui::{FontId, Pos2, Rect, Role, ScrollArea, Sense, Stroke, Ui, Vec2, WidgetInfo};
use std::collections::{BTreeMap, BTreeSet};

const ROW: f32 = 28.0;
const TOPIC: f32 = 210.0;
const OWNER: f32 = 132.0;
const WARNING: f32 = 150.0;

pub(crate) type Topics<'a> = BTreeMap<&'a str, BTreeMap<&'a str, BTreeSet<Responsibility>>>;

fn word(role: Responsibility) -> &'static str {
    match role {
        Responsibility::Defines => tr_relations!(cell_defines),
        Responsibility::Uses => tr_relations!(cell_uses),
        Responsibility::Adapts => tr_relations!(cell_adapts),
    }
}

pub(crate) fn definers(owners: &BTreeMap<&str, BTreeSet<Responsibility>>) -> usize {
    let roles = owners.values();
    let defining = roles.filter(|roles| roles.contains(&Responsibility::Defines));
    defining.count()
}

pub(crate) fn responsibility_matrix(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    topics: &Topics<'_>,
    theme: &Theme,
) {
    if topics.is_empty() {
        let (title, hint) = (tr_relations!(no_topics), tr_relations!(no_topics_hint));
        empty_state(ui, IconKind::Route, title, hint, theme);
        return;
    }
    let owners: BTreeSet<_> = topics.values().flat_map(BTreeMap::keys).copied().collect();
    let width = ui.available_width();
    let rest = width - TOPIC - WARNING;
    let owner = (rest / owners.len() as f32).clamp(OWNER, 220.0);
    let total = TOPIC + WARNING + owner * owners.len() as f32;
    ScrollArea::horizontal()
        .id_salt("responsibilities")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let cell_at = |row: Rect, place: usize| {
                let left = row.left() + TOPIC + owner * place as f32;
                Rect::from_min_size(Pos2::new(left, row.top()), Vec2::new(owner, row.height()))
            };
            let write = |ui: &Ui, rect: Rect, text: &str, color| {
                let font = FontId::proportional(12.0);
                let text = elided(ui.painter(), text, font, color, rect.width() - 12.0);
                paint_left(ui.painter(), rect.left_center() + Vec2::new(6.0, 0.0), text);
            };
            let size = Vec2::new(total.max(width), 22.0);
            let (head, _) = ui.allocate_exact_size(size, Sense::hover());
            write(ui, head, tr_relations!(topic), theme.text_faint);
            for (place, name) in owners.iter().enumerate() {
                let name = part_name(snapshot, name);
                write(ui, cell_at(head, place), &name, theme.text_dim);
            }
            let line = Stroke::new(1.0_f32, theme.stroke);
            ui.painter().hline(head.x_range(), head.bottom(), line);
            for (topic, held) in topics {
                let count = definers(held);
                let size = Vec2::new(total.max(width), ROW);
                let (row, response) = ui.allocate_exact_size(size, Sense::hover());
                let spoken = owners.iter().filter_map(|name| {
                    let roles = held.get(name)?.iter().map(|role| word(*role));
                    let roles: Vec<_> = roles.collect();
                    Some([&part_name(snapshot, name), roles.join(", ").as_str()].join(" "))
                });
                let spoken = [(*topic).to_owned()].into_iter().chain(spoken);
                let spoken = spoken.collect::<Vec<_>>().join(", ");
                response.widget_info(|| WidgetInfo::labeled(Role::Row, true, &spoken));
                if !ui.is_rect_visible(row) {
                    continue;
                }
                let is_shared = count > 1;
                if is_shared {
                    let fill = with_alpha(theme.warn, 0.07);
                    ui.painter().rect_filled(row, cr(4.0), fill);
                }
                let mut name = row;
                name.set_width(TOPIC);
                write(ui, name, topic, theme.text);
                for (place, name) in owners.iter().enumerate() {
                    let Some(roles) = held.get(name) else {
                        continue;
                    };
                    let mut rest = cell_at(row, place);
                    for role in roles.iter() {
                        let is_definer = *role == Responsibility::Defines;
                        let color = match (is_definer, is_shared) {
                            (true, true) => theme.warn,
                            (true, false) => theme.ok,
                            (false, _) => theme.text_dim,
                        };
                        let font = FontId::proportional(11.5);
                        let tone = match is_definer {
                            true => badge_text(color, theme),
                            false => color,
                        };
                        let painter = ui.painter();
                        let text = elided(painter, word(*role), font, tone, rest.width() - 18.0);
                        let size = text.size() + Vec2::new(12.0, 5.0);
                        let place = Pos2::new(rest.left() + 4.0, row.center().y - size.y * 0.5);
                        let chip = Rect::from_min_size(place, size);
                        if is_definer {
                            painter.rect_filled(chip, cr(4.0), with_alpha(color, 0.2));
                        }
                        let start = chip.left_center() + Vec2::new(6.0, 0.0);
                        paint_left(painter, start, text);
                        *rest.left_mut() = chip.right() + 2.0;
                    }
                }
                if is_shared {
                    let left = row.left() + TOPIC + owner * owners.len() as f32 + 8.0;
                    let icon = Pos2::new(left + 7.0, row.center().y);
                    let icon = Rect::from_center_size(icon, Vec2::splat(12.0));
                    paint_icon(ui.painter(), icon, IconKind::Warning, theme.warn, 1.4);
                    let mut note = row;
                    *note.left_mut() = left + 12.0;
                    let text = format!(tr_relations!(owners_fmt), count = count);
                    write(ui, note, &text, theme.warn);
                }
            }
        });
    if total > width {
        ui.label(crate::widgets::meta(tr_views!(canvas_keys), theme));
    }
}
