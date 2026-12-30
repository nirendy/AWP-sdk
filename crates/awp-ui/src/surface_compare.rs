use crate::delivery_rows::part_name;
use crate::diff_rows::wrapped;
use crate::icons::IconKind;
use crate::surfaces_view::{SurfacesPage, pair_name, surface_source};
use crate::theme::{Theme, cr, with_alpha};
use crate::widgets::{badge, elided, meta, pill_button};
use crate::{UiEvent, labels, tr_relations};
use awp_core::{
    DiffLine, DiffLineKind, InstructionSurface, OverlapDecision, OverlapRuling, SurfaceFinding,
    SurfaceFindingKind,
};
use egui::{FontId, Label, Pos2, Rect, Role, ScrollArea, Sense, Stroke, Ui, Vec2, WidgetInfo};
use std::ops::Range;

const LINE: f32 = 17.0;
const TALLEST: f32 = 300.0;

pub fn is_rulable(kind: SurfaceFindingKind) -> bool {
    matches!(
        kind,
        SurfaceFindingKind::OverlapCandidate | SurfaceFindingKind::ExactCopyWithoutSharedOrigin
    )
}

pub fn is_about(ruling: &OverlapRuling, finding: &SurfaceFinding) -> bool {
    let right = finding.right.as_deref();
    let is_pair = (ruling.left == finding.left && Some(&*ruling.right) == right)
        || (ruling.right == finding.left && Some(&*ruling.left) == right);
    is_pair && (ruling.topic.is_none() || ruling.topic == finding.topic)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pair<'a> {
    pub left: Option<&'a str>,
    pub right: Option<&'a str>,
}

impl Pair<'_> {
    fn is_shared(&self) -> bool {
        self.left.is_some() && self.left == self.right
    }
}

pub(crate) fn side_by_side(lines: &[DiffLine]) -> Vec<Pair<'_>> {
    let mut pairs: Vec<Pair<'_>> = Vec::new();
    let mut open = 0;
    for line in lines {
        let text = Some(line.text.as_str());
        match line.kind {
            DiffLineKind::Context => {
                pairs.push(Pair {
                    left: text,
                    right: text,
                });
                open = pairs.len();
            }
            DiffLineKind::Removed => {
                let free = pairs[open..].iter_mut().find(|pair| pair.left.is_none());
                match free {
                    Some(pair) => pair.left = text,
                    None => pairs.push(Pair {
                        left: text,
                        right: None,
                    }),
                }
            }
            DiffLineKind::Added => {
                let free = pairs[open..].iter_mut().find(|pair| pair.right.is_none());
                match free {
                    Some(pair) => pair.right = text,
                    None => pairs.push(Pair {
                        left: None,
                        right: text,
                    }),
                }
            }
        }
    }
    pairs
}

struct VisualLine<'a> {
    parts: [Option<&'a str>; 2],
    is_marked: [bool; 2],
}

fn visual_lines<'a>(pairs: &[Pair<'a>], columns: usize, marks_shared: bool) -> Vec<VisualLine<'a>> {
    let mut lines = Vec::new();
    for pair in pairs {
        let sides = [pair.left, pair.right];
        let is_blank = |side: Option<&str>| side.is_none_or(|text| text.trim().is_empty());
        let is_marked = sides.map(|side| !is_blank(side) && pair.is_shared() == marks_shared);
        let parts: [Vec<Range<usize>>; 2] =
            sides.map(|side| side.map_or_else(Vec::new, |text| wrapped(text, columns)));
        let count = parts[0].len().max(parts[1].len());
        for row in 0..count {
            let part = |side: usize| {
                let range = parts[side].get(row)?;
                sides[side]?.get(range.clone())
            };
            lines.push(VisualLine {
                parts: [part(0), part(1)],
                is_marked,
            });
        }
    }
    lines
}

fn side_head(
    ui: &mut Ui,
    page: &SurfacesPage<'_>,
    surface: &InstructionSurface,
    topic: Option<&String>,
    theme: &Theme,
) -> Option<UiEvent> {
    let source = surface_source(page.snapshot, surface);
    let mut event = None;
    ui.horizontal_wrapped(|ui| {
        let icon = Some(IconKind::Document);
        ui.add_enabled_ui(source.is_some(), |ui| {
            if pill_button(ui, icon, &surface.name, false, theme).clicked() {
                event = source.clone();
            }
        });
        let owner = part_name(page.snapshot, &surface.owner);
        badge(ui, &owner, theme.accent2, theme);
        if topic.is_some_and(|topic| surface.defines.contains(topic)) {
            badge(ui, tr_relations!(cell_defines), theme.warn, theme);
        }
        badge(
            ui,
            labels::surface_origin(surface.origin),
            theme.neutral,
            theme,
        );
    });
    if let Some(path) = surface.path() {
        ui.add(Label::new(meta(path, theme).monospace()).truncate());
    }
    event
}

fn text_pair(ui: &mut Ui, lines: &[DiffLine], marks_shared: bool, theme: &Theme) {
    let font = FontId::monospace(11.5);
    let zero = "0".to_owned();
    let zero = ui.painter().layout_no_wrap(zero, font.clone(), theme.text);
    let letter = zero.size().x;
    let gap = 10.0;
    let half = (ui.available_width() - gap) * 0.5;
    let columns = (((half - 16.0) / letter).floor() as usize).max(16);
    let pairs = side_by_side(lines);
    let shown = visual_lines(&pairs, columns, marks_shared);
    let height = (shown.len() as f32 * LINE + 12.0).min(TALLEST);
    ScrollArea::vertical()
        .id_salt("surface-text")
        .max_height(height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let size = Vec2::new(ui.available_width(), shown.len() as f32 * LINE + 12.0);
            let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
            let spoken = tr_relations!(overlaps);
            response.widget_info(|| WidgetInfo::labeled(Role::Label, true, spoken));
            let sides = [rect.left(), rect.left() + half + gap].map(|left| {
                let place = Pos2::new(left, rect.top());
                Rect::from_min_size(place, Vec2::new(half, rect.height()))
            });
            for side in sides {
                let line = Stroke::new(1.0_f32, theme.stroke);
                let inside = egui::StrokeKind::Inside;
                ui.painter()
                    .rect(side, cr(6.0), theme.bg_bottom, line, inside);
            }
            let seen = ui.clip_rect();
            for (row, line) in shown.iter().enumerate() {
                let top = rect.top() + 6.0 + row as f32 * LINE;
                if top + LINE < seen.top() || top > seen.bottom() {
                    continue;
                }
                for (place, side) in sides.iter().enumerate() {
                    let Some(text) = line.parts[place] else {
                        continue;
                    };
                    let strip = Rect::from_min_size(
                        Pos2::new(side.left() + 1.0, top),
                        Vec2::new(half - 2.0, LINE),
                    );
                    if line.is_marked[place] {
                        let fill = with_alpha(theme.warn, 0.16);
                        ui.painter().rect_filled(strip, cr(0.0), fill);
                    }
                    let color = match line.is_marked[place] {
                        true => theme.text,
                        false => theme.text_dim,
                    };
                    let text = text.replace('\t', "    ");
                    let text = elided(ui.painter(), &text, font.clone(), color, half - 12.0);
                    let place = Pos2::new(side.left() + 8.0, top + 1.0);
                    ui.painter().galley(place, text, color);
                }
            }
        });
}

pub(crate) fn compare(
    ui: &mut Ui,
    page: &SurfacesPage<'_>,
    finding: &SurfaceFinding,
    picks_owner: &mut bool,
    theme: &Theme,
) -> Option<UiEvent> {
    let [left, right] = page.surfaces.sides(finding);
    let left = left?;
    let topic = finding.topic.as_ref();
    let Some(right) = right else {
        return side_head(ui, page, left, topic, theme);
    };
    let mut event = None;
    ui.columns(2, |columns| {
        for (ui, surface) in columns.iter_mut().zip([left, right]) {
            event = side_head(ui, page, surface, topic, theme).or(event.take());
        }
    });
    let marks_shared = is_rulable(finding.kind);
    if page.compared.is_empty() {
        ui.label(meta(tr_relations!(no_text), theme));
    } else {
        text_pair(ui, page.compared, marks_shared, theme);
        let is_same =
            |line: &DiffLine| line.kind == DiffLineKind::Context && !line.text.trim().is_empty();
        let hint = match marks_shared {
            true if page.compared.iter().any(is_same) => tr_relations!(shared_lines),
            true => tr_relations!(no_shared_lines),
            false => tr_relations!(changed_lines),
        };
        ui.label(meta(hint, theme));
    }
    let owners = [left, right].map(|surface| surface.owner.as_str());
    ruling_row(ui, (page, finding), owners, picks_owner, theme).or(event)
}

fn ruling_row(
    ui: &mut Ui,
    (page, finding): (&SurfacesPage<'_>, &SurfaceFinding),
    owners: [&str; 2],
    picks_owner: &mut bool,
    theme: &Theme,
) -> Option<UiEvent> {
    if !is_rulable(finding.kind) {
        ui.label(meta(tr_relations!(no_ruling_needed), theme));
        return None;
    }
    let mut rulings = page.report.rulings.iter();
    let ruled = rulings.find(|ruling| is_about(ruling, finding));
    let current = ruled.map(|ruling| &ruling.decision);
    let is_kept = matches!(current, Some(OverlapDecision::KeepOneOwner { .. }));
    let mut decision = None;
    ui.add_enabled_ui(page.problem.is_none(), |ui| {
        ui.horizontal_wrapped(|ui| {
            let label = tr_relations!(keep_owner);
            let is_on = is_kept || *picks_owner;
            if pill_button(ui, Some(IconKind::Profile), label, is_on, theme).clicked() {
                *picks_owner = !*picks_owner;
            }
            for (icon, choice) in [
                (IconKind::Check, OverlapDecision::IntendedCopy),
                (IconKind::Close, OverlapDecision::NotTheSame),
                (IconKind::Refresh, OverlapDecision::Later),
            ] {
                let label = labels::overlap_decision(&choice);
                let is_on = current == Some(&choice);
                if pill_button(ui, Some(icon), &label, is_on, theme).clicked() {
                    decision = Some(choice);
                }
            }
        });
        if *picks_owner || is_kept {
            ui.horizontal_wrapped(|ui| {
                ui.label(meta(tr_relations!(which_owner), theme));
                let count = if owners[0] == owners[1] { 1 } else { 2 };
                for owner in &owners[..count] {
                    let choice = OverlapDecision::KeepOneOwner {
                        owner: (*owner).to_owned(),
                    };
                    let is_on = current == Some(&choice);
                    let name = part_name(page.snapshot, owner);
                    if pill_button(ui, None, &name, is_on, theme).clicked() {
                        decision = Some(choice);
                    }
                }
            });
        }
    });
    if let Some(problem) = page.problem {
        ui.label(meta(problem, theme).color(theme.warn));
    }
    let decision = decision?;
    *picks_owner = false;
    Some(UiEvent::Rule(OverlapRuling {
        left: finding.left.clone(),
        right: finding.right.clone()?,
        topic: finding.topic.clone(),
        reason: ruled.and_then(|ruling| ruling.reason.clone()),
        decision,
    }))
}

pub(crate) fn settled(ui: &mut Ui, page: &SurfacesPage<'_>, theme: &Theme) -> Option<UiEvent> {
    let surfaces = page.surfaces;
    let is_settled = |ruling: &&OverlapRuling| {
        matches!(
            ruling.decision,
            OverlapDecision::IntendedCopy | OverlapDecision::NotTheSame
        ) && surfaces.shows(&ruling.left, Some(&ruling.right))
    };
    let rulings: Vec<_> = page.report.rulings.iter().filter(is_settled).collect();
    if rulings.is_empty() {
        return None;
    }
    let mut event = None;
    ui.add_space(4.0);
    let title = [tr_relations!(settled), &rulings.len().to_string()].join(" · ");
    ui.label(meta(title, theme).strong());
    for (place, ruling) in rulings.into_iter().enumerate() {
        ui.push_id(("settled", place), |ui| {
            ui.horizontal_wrapped(|ui| {
                let decision = labels::overlap_decision(&ruling.decision);
                badge(ui, &decision, theme.ok, theme);
                let (left, right) = (ruling.left.as_str(), ruling.right.as_str());
                let sides = [left, right].map(|id| surfaces.get(id));
                let names = pair_name((left, Some(right)), sides);
                let topic = ruling.topic.iter().map(String::as_str);
                let texts: Vec<_> = [names.as_str()].into_iter().chain(topic).collect();
                ui.label(meta(texts.join(" · "), theme));
                ui.add_enabled_ui(page.problem.is_none(), |ui| {
                    let label = tr_relations!(reopen);
                    if pill_button(ui, None, label, false, theme).clicked() {
                        event = Some(UiEvent::Rule(OverlapRuling {
                            decision: OverlapDecision::Later,
                            ..ruling.clone()
                        }));
                    }
                });
                if let Some(reason) = &ruling.reason {
                    ui.label(meta(reason, theme));
                }
            });
        });
    }
    event
}
