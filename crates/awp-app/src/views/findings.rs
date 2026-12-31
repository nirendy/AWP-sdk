use super::finding_groups::{Entry, Findings, Group, show_everything};
use super::peek::{Peeked, Subject};
use crate::memo::{Memo, Stamp};
use crate::scope::Filter;
use crate::session::Session;
use crate::state::{Action, Pane, Studio};
use awp_core::PremiseId;
use awp_ui::{
    IconKind, NavKey, Step, Stop, TREE_ROW, Theme, TreeItem, UiEvent, diagnostic_row, empty_state,
    paint_focus, tr_delivery, tree_row,
};
use egui::{Rect, ScrollArea, Ui, Vec2};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

const DIAGNOSTIC: f32 = 30.0;
const HIDDEN: &str = "findings/hidden";

enum Line<'a> {
    Title(Group, usize, bool),
    Entry(&'a Entry),
    Hidden(String),
}

struct Row<'a> {
    stop: Stop,
    line: Line<'a>,
}

type Asked = (Stamp, Filter, String, Option<PremiseId>);

#[derive(Default)]
pub struct FindingsMemo(RefCell<Memo<Asked, Rc<Findings>>>);

fn found(studio: &Studio) -> Option<Rc<Findings>> {
    let session = studio.session.as_ref()?;
    let (filter, today) = (&studio.filter, studio.today());
    let falsified = session.falsified.clone();
    let asked = (session.stamp(), filter.clone(), today.clone(), falsified);
    let mut memo = studio.findings.0.borrow_mut();
    let found = memo.get(asked, || Rc::new(Findings::of(session, filter, &today)));
    Some(found.clone())
}

fn rows<'a>(session: &Session, found: &'a Findings) -> Vec<Row<'a>> {
    let mut rows = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for (group, entries) in &found.groups {
        let is_open = group.is_open(session, entries.len());
        rows.push(Row {
            stop: Stop {
                key: group.key(),
                depth: 0,
                is_open: Some(is_open),
            },
            line: Line::Title(*group, entries.len(), is_open),
        });
        for entry in entries.iter().filter(|_| is_open) {
            let mut key = entry.key();
            let twins = seen.entry(key.clone()).or_default();
            if *twins > 0 {
                key = [key.as_str(), &twins.to_string()].join("|");
            }
            *twins += 1;
            rows.push(Row {
                stop: Stop {
                    key,
                    depth: 1,
                    is_open: None,
                },
                line: Line::Entry(entry),
            });
        }
    }
    if found.hidden > 0 {
        rows.push(Row {
            stop: Stop {
                key: HIDDEN.to_owned(),
                depth: 0,
                is_open: None,
            },
            line: Line::Hidden(awp_ui::labels::hidden(found.hidden)),
        });
    }
    rows
}

pub fn finding_count(studio: &Studio) -> usize {
    found(studio).map_or(0, |found| found.count())
}

fn with_entry<R>(studio: &Studio, read: impl FnOnce(&Session, &Entry) -> R) -> Option<R> {
    let session = studio.session.as_ref()?;
    let key = studio.list.key()?;
    let found = found(studio)?;
    let rows = rows(session, &found);
    match &rows.iter().find(|row| row.stop.key == key)?.line {
        Line::Entry(entry) => Some(read(session, entry)),
        Line::Title(..) | Line::Hidden(_) => None,
    }
}

fn detail(session: &Session, entry: &Entry) -> Subject {
    let (title, lines) = entry.detail(session);
    Subject::Note(title, lines)
}

pub fn finding_detail(studio: &Studio) -> Option<Subject> {
    with_entry(studio, detail)
}

pub fn finding_event(studio: &Studio) -> Option<UiEvent> {
    with_entry(studio, |session, entry| entry.definition(session)).flatten()
}

pub fn findings(
    ui: &mut Ui,
    studio: &mut Studio,
    keys: &[NavKey],
    theme: &Theme,
    actions: &mut Vec<Action>,
) -> Option<Peeked> {
    let session = studio.session.as_ref()?;
    let found = found(studio)?;
    let rows = rows(session, &found);
    if rows.is_empty() {
        let hint = tr_delivery!(no_findings_hint);
        let title = tr_delivery!(no_findings);
        empty_state(ui, IconKind::Check, title, hint, theme);
        return None;
    }
    let stops: Vec<_> = rows.iter().map(|row| row.stop.clone()).collect();
    if studio.list.key().is_none()
        && let Some(first) = stops.get(1)
    {
        studio.list.put(first.key.clone());
    }
    let mut folds = Vec::new();
    for key in keys {
        match studio.list.step(*key, &stops) {
            Some(Step::Open(key)) => {
                match rows.iter().find(|row| row.stop.key == key).map(|r| &r.line) {
                    Some(Line::Title(_, _, is_open)) => folds.push((key, !is_open)),
                    Some(Line::Entry(entry)) => actions.extend(entry.opened().map(Action::Ui)),
                    Some(Line::Hidden(_)) => actions.push(show_everything()),
                    None => {}
                }
            }
            Some(Step::Fold(key, is_open)) => folds.push((key, is_open)),
            Some(Step::Peek) => studio.peek = !studio.peek,
            Some(Step::Escape) => studio.peek = false,
            _ => {}
        }
    }
    studio.list.settle(&stops);
    let follow = studio.list.take_follow();
    let is_focused = studio.pane == Pane::Workbench;
    let mut here = None;
    let mut chosen = None;
    ScrollArea::vertical()
        .id_salt("findings")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for row in &rows {
                let is_here = studio.list.is_at(&row.stop.key);
                let height = match row.line {
                    Line::Entry(Entry::Problem(_)) => DIAGNOSTIC,
                    _ => TREE_ROW,
                };
                let size = Vec2::new(ui.available_width(), height);
                let rect = Rect::from_min_size(ui.cursor().min, size);
                if is_here && let Line::Entry(entry) = &row.line {
                    here = Some((rect, detail(session, entry)));
                }
                if is_here && follow {
                    ui.scroll_to_rect(rect, None);
                } else if !ui.is_rect_visible(rect) {
                    ui.allocate_space(size);
                    continue;
                }
                let is_ringed = is_here && is_focused;
                let is_clicked = draw(ui, session, (row, is_ringed), &mut folds, theme, actions);
                if is_clicked {
                    chosen = Some(row.stop.key.clone());
                }
            }
        });
    if let Some(key) = chosen {
        studio.list.put(key);
    }
    if let Some(session) = &mut studio.session {
        session.folders.extend(folds);
    }
    let (row, subject) = here.filter(|_| is_focused)?;
    Some(Peeked {
        row,
        is_beside: false,
        subject,
    })
}

fn draw(
    ui: &mut Ui,
    session: &Session,
    (row, is_focused): (&Row<'_>, bool),
    folds: &mut Vec<(String, bool)>,
    theme: &Theme,
    actions: &mut Vec<Action>,
) -> bool {
    let (icon, label, trailing) = match &row.line {
        Line::Title(group, count, _) => (group.icon(), group.title().to_owned(), count.to_string()),
        Line::Entry(Entry::Problem(problem)) => {
            let size = Vec2::new(ui.available_width(), DIAGNOSTIC);
            let rect = Rect::from_min_size(ui.cursor().min, size);
            let path = problem.span.file.as_str();
            let event = diagnostic_row(ui, problem, path, theme);
            if is_focused {
                paint_focus(ui, rect, theme);
            }
            let is_clicked = event.is_some();
            actions.extend(event.map(Action::Ui));
            return is_clicked;
        }
        Line::Entry(entry) => entry.label(session),
        Line::Hidden(label) => (IconKind::Filter, label.clone(), String::new()),
    };
    let item = TreeItem {
        icon,
        label: &label,
        trailing: Some(&trailing),
        depth: row.stop.depth,
        is_open: row.stop.is_open,
        is_active: false,
        is_focused,
        is_strong: !matches!(row.line, Line::Entry(_)),
    };
    let id = ui.make_persistent_id(("finding", &row.stop.key));
    let shown = tree_row(ui, id, item, theme);
    let is_clicked = shown.folded || shown.response.clicked();
    if is_clicked {
        match &row.line {
            Line::Title(_, _, is_open) => folds.push((row.stop.key.clone(), !is_open)),
            Line::Entry(entry) => actions.extend(entry.opened().map(Action::Ui)),
            Line::Hidden(_) => actions.push(show_everything()),
        }
    }
    is_clicked
}
