use super::peek::{Peeked, Subject};
use crate::scope::Filter;
use crate::session::{Finding, FindingKind, Session};
use crate::state::{Action, Pane, Studio};
use awp_core::{DeliveryReceiver, Diagnostic, WorkspaceSnapshot};
use awp_ui::{
    IconKind, NavKey, Step, Stop, Theme, TreeItem, UiEvent, diagnostic_row, empty_state, labels,
    paint_focus, part_name, receiver_name, tr_delivery, tree_row,
};
use egui::{Rect, RichText, ScrollArea, Ui, Vec2};

const DIAGNOSTIC: f32 = 30.0;

enum Entry<'a> {
    Title(&'static str, usize),
    Problem(&'a Diagnostic),
    Finding(&'a Finding, Vec<&'a DeliveryReceiver>),
    Hidden(usize),
}

fn concerned<'a>(
    snapshot: &WorkspaceSnapshot,
    filter: &Filter,
    finding: &'a Finding,
) -> Vec<&'a DeliveryReceiver> {
    let mut receivers: Vec<_> = finding.receivers.iter().collect();
    if filter.is_open() {
        return receivers;
    }
    let harness = finding.harness.as_ref();
    let is_chosen = harness.is_some_and(|id| filter.names(&DeliveryReceiver::Harness(id.clone())));
    let file = finding
        .span
        .as_ref()
        .and_then(|span| snapshot.file(&span.file));
    let is_owned = file.is_some_and(|file| filter.focus().contains(&file.scope));
    let reach = filter.reach();
    let is_loaded = harness.is_none_or(|id| reach.contains(id));
    let is_reached = |receiver: &DeliveryReceiver| is_loaded && reach.contains(receiver.id());
    receivers.retain(|item| is_chosen || is_owned || filter.names(item) || is_reached(item));
    receivers.sort_by_key(|item| (!filter.names(item), !is_reached(item)));
    receivers
}

fn entries<'a>(session: &'a Session, filter: &Filter) -> Vec<Entry<'a>> {
    let snapshot = &session.snapshot;
    let is_visible = filter.visible_files(snapshot);
    let (mut problems, others): (Vec<_>, Vec<_>) = snapshot
        .diagnostics
        .iter()
        .partition(|item| is_visible(&item.span.file));
    problems.sort_by_key(|item| item.severity as u8);
    let findings = session.findings().iter();
    let findings = findings.map(|finding| (finding, concerned(snapshot, filter, finding)));
    let (kept, away): (Vec<_>, Vec<_>) = findings.partition(|(_, found)| !found.is_empty());
    let (mut unresolved, mut omitted, mut differing) = (Vec::new(), Vec::new(), Vec::new());
    for (finding, found) in kept {
        let group = match finding.kind {
            FindingKind::Unresolved => &mut unresolved,
            FindingKind::LeftOut => &mut omitted,
            _ => &mut differing,
        };
        group.push(Entry::Finding(finding, found));
    }
    let mut entries = Vec::new();
    for (title, findings) in [
        (tr_delivery!(unresolved), unresolved),
        (tr_delivery!(differences), differing),
        (tr_delivery!(omissions), omitted),
    ] {
        if !findings.is_empty() {
            entries.push(Entry::Title(title, findings.len()));
            entries.extend(findings);
        }
    }
    if !problems.is_empty() {
        entries.push(Entry::Title(tr_delivery!(problems), problems.len()));
        entries.extend(problems.into_iter().map(Entry::Problem));
    }
    let hidden = others.len() + away.len();
    if hidden > 0 {
        entries.push(Entry::Hidden(hidden));
    }
    entries
}

pub fn finding_count(studio: &Studio) -> usize {
    studio.session.as_ref().map_or(0, |session| {
        let entries = entries(session, &studio.filter);
        let is_finding =
            |entry: &&Entry<'_>| matches!(entry, Entry::Problem(_) | Entry::Finding(..));
        entries.iter().filter(is_finding).count()
    })
}

fn word(kind: FindingKind) -> (&'static str, IconKind) {
    match kind {
        FindingKind::Unresolved => (tr_delivery!(unresolved), IconKind::Error),
        FindingKind::Drifted => (tr_delivery!(drifted), IconKind::Warning),
        FindingKind::Missing => (tr_delivery!(missing), IconKind::Error),
        FindingKind::OverLimit => (tr_delivery!(over_limit), IconKind::Warning),
        FindingKind::LeftOut => (tr_delivery!(left_out), IconKind::Lock),
    }
}

fn title(snapshot: &WorkspaceSnapshot, finding: &Finding) -> String {
    let name = finding.name.clone();
    name.unwrap_or_else(|| part_name(snapshot, &finding.item))
}

fn receivers(
    snapshot: &WorkspaceSnapshot,
    finding: &Finding,
    found: &[&DeliveryReceiver],
) -> String {
    let first = found.first();
    let mut name = first.map_or(String::new(), |item| receiver_name(snapshot, item));
    if let Some(harness) = &finding.harness {
        name = [name, part_name(snapshot, harness)].join(" · ");
    }
    match found.len() {
        0 | 1 => name,
        count => format!(
            tr_delivery!(more_receivers_fmt),
            name = name,
            count = count - 1
        ),
    }
}

fn opened(entry: &Entry<'_>) -> Option<Action> {
    Some(match entry {
        Entry::Title(..) => return None,
        Entry::Hidden(_) => Action::Filter(Filter::default()),
        Entry::Problem(problem) => Action::Ui(UiEvent::Reveal(problem.span.clone())),
        Entry::Finding(finding, _) if finding.kind == FindingKind::LeftOut => {
            Action::Ui(UiEvent::OpenSource {
                id: finding.item.clone(),
                span: finding.span.clone()?,
            })
        }
        Entry::Finding(finding, found) => Action::Ui(UiEvent::OpenDelivery {
            receiver: (*found.first()?).clone(),
            harness: finding.harness.clone(),
            item: finding.item.clone(),
        }),
    })
}

fn detail(snapshot: &WorkspaceSnapshot, entry: &Entry<'_>) -> Option<Subject> {
    Some(match entry {
        Entry::Problem(problem) => {
            let place = format!(
                tr_delivery!(location_fmt),
                path = problem.span.file,
                line = problem.span.start_line
            );
            Subject::Note(labels::diagnostic(problem), vec![place])
        }
        Entry::Finding(finding, found) => {
            let names = found.iter().map(|item| receiver_name(snapshot, item));
            let lines = finding.detail.iter().cloned().chain(names).collect();
            let name = title(snapshot, finding);
            Subject::Note([&name, word(finding.kind).0].join(" · "), lines)
        }
        Entry::Title(..) | Entry::Hidden(_) => return None,
    })
}

pub fn finding_detail(studio: &Studio) -> Option<Subject> {
    let session = studio.session.as_ref()?;
    let place: usize = studio.list.key()?.parse().ok()?;
    let entries = entries(session, &studio.filter);
    detail(&session.snapshot, entries.get(place)?)
}

pub fn findings(
    ui: &mut Ui,
    studio: &mut Studio,
    keys: &[NavKey],
    theme: &Theme,
    actions: &mut Vec<Action>,
) -> Option<Peeked> {
    let session = studio.session.as_ref()?;
    let snapshot = &session.snapshot;
    let entries = entries(session, &studio.filter);
    if entries.is_empty() {
        let hint = tr_delivery!(no_findings_hint);
        let title = tr_delivery!(no_findings);
        empty_state(ui, IconKind::Check, title, hint, theme);
        return None;
    }
    let is_stop = |entry: &Entry<'_>| !matches!(entry, Entry::Title(..));
    let numbered = entries.iter().enumerate();
    let stops: Vec<_> = numbered
        .filter(|(_, entry)| is_stop(entry))
        .map(|(place, _)| Stop {
            key: place.to_string(),
            depth: 0,
            is_open: None,
        })
        .collect();
    for key in keys {
        match studio.list.step(*key, &stops) {
            Some(Step::Open(key)) => {
                let entry = key.parse::<usize>().ok().and_then(|at| entries.get(at));
                actions.extend(entry.and_then(opened));
            }
            Some(Step::Peek) => studio.peek = !studio.peek,
            Some(Step::Escape) => studio.peek = false,
            _ => {}
        }
    }
    studio.list.settle(&stops);
    let follow = studio.list.take_follow();
    let is_focused = studio.pane == Pane::Workbench;
    let mut here = None;
    ScrollArea::vertical()
        .id_salt("findings")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (place, entry) in entries.iter().enumerate() {
                let is_here = studio.list.is_at(&place.to_string());
                let size = Vec2::new(ui.available_width(), DIAGNOSTIC);
                let rect = Rect::from_min_size(ui.cursor().min, size);
                if is_here {
                    here = detail(snapshot, entry).map(|subject| (rect, subject));
                }
                if is_here && follow {
                    ui.scroll_to_rect(rect, None);
                } else if !ui.is_rect_visible(rect) {
                    ui.allocate_space(size);
                    continue;
                }
                let is_ringed = is_here && is_focused;
                let action = entry_row(ui, snapshot, (place, entry), is_ringed, theme);
                actions.extend(action);
                if is_ringed && matches!(entry, Entry::Problem(_)) {
                    paint_focus(ui, rect, theme);
                }
            }
        });
    let (row, subject) = here.filter(|_| is_focused)?;
    Some(Peeked {
        row,
        is_beside: false,
        subject,
    })
}

fn entry_row(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    (place, entry): (usize, &Entry<'_>),
    is_focused: bool,
    theme: &Theme,
) -> Option<Action> {
    let (icon, label, trailing) = match entry {
        Entry::Title(title, count) => {
            ui.allocate_ui(Vec2::new(ui.available_width(), DIAGNOSTIC), |ui| {
                ui.set_min_height(DIAGNOSTIC);
                ui.horizontal_centered(|ui| {
                    let title = RichText::new(*title).size(13.0).strong();
                    ui.label(title.color(theme.text));
                    let count = RichText::new(count.to_string()).color(theme.text_dim);
                    ui.label(count);
                });
            });
            return None;
        }
        Entry::Problem(problem) => {
            let path = problem.span.file.as_str();
            return diagnostic_row(ui, problem, path, theme).map(Action::Ui);
        }
        Entry::Hidden(count) => {
            let label = format!(tr_delivery!(hidden_fmt), count = count);
            (IconKind::Filter, label, String::new())
        }
        Entry::Finding(finding, found) => {
            let (word, icon) = word(finding.kind);
            let label = match &finding.detail {
                Some(detail) => detail.clone(),
                None => [&title(snapshot, finding), word].join(" · "),
            };
            (icon, label, receivers(snapshot, finding, found))
        }
    };
    let item = TreeItem {
        icon,
        label: &label,
        trailing: Some(&trailing),
        depth: 0,
        is_open: None,
        is_active: false,
        is_focused,
        is_strong: true,
    };
    let id = ui.make_persistent_id(("finding", place));
    let is_clicked = tree_row(ui, id, item, theme).response.clicked();
    is_clicked.then(|| opened(entry)).flatten()
}
