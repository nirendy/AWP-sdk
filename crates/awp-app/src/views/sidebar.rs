use super::peek::{Peeked, Subject};
use super::rows::{Hits, Line, Row, Target, place_key, places, section_key, tree_lines};
use crate::layout::Showing;
use crate::scope::Filter;
use crate::state::{Action, Pane, Studio};
use awp_ui::{
    Anchor, IconKind, NavKey, Step, Stop, TREE_ROW, Theme, TreeItem, UiEvent, avoid_hits,
    claim_pane, empty_state, tr_delivery, tree_row,
};
use egui::{Rect, RichText, ScrollArea, Ui, Vec2};

pub fn sidebar(
    ui: &mut Ui,
    studio: &mut Studio,
    keys: &[NavKey],
    theme: &Theme,
    actions: &mut Vec<Action>,
) -> Option<Peeked> {
    let space = ui.max_rect();
    let mut places = places(studio);
    let session = studio.session.as_mut()?;
    let follows = std::mem::take(&mut session.follow_selection);
    let session = studio.session.as_ref()?;
    let usages = session.relations().glossary.iter();
    let usages = usages.map(|(id, usages)| (id.clone(), usages.avoided_hits.len()));
    let mut hits: Hits = usages.collect();
    for (id, found) in avoid_hits(&session.snapshot) {
        let count = hits.entry(id.clone()).or_default();
        *count = found.len().max(*count);
    }
    let lines = tree_lines(studio, session, &hits);
    let rows = || places.iter().chain(lines.iter().filter_map(Line::row));
    let stops: Vec<Stop> = rows().map(|row| row.stop.clone()).collect();
    if follows && let Some(row) = lines.iter().filter_map(Line::row).find(|row| row.is_active) {
        studio.sidebar.put(row.stop.key.clone());
    }
    let mut folds = Vec::new();
    for key in keys {
        match studio.sidebar.step(*key, &stops) {
            Some(Step::Fold(key, is_open)) => folds.push((key, is_open)),
            Some(Step::Open(key)) => {
                if let Some(row) = rows().find(|row| row.stop.key == key) {
                    open(row, true, &mut folds, actions);
                }
            }
            Some(Step::Into(key)) => {
                let entered = rows().find(|row| row.stop.key == key);
                match entered.map(|row| &row.target) {
                    Some(Target::Place(place)) if *place == studio.browsed().place() => {
                        studio.sidebar.put(section_key(place.sections()[0]));
                    }
                    Some(Target::Place(place)) => actions.push(Action::Place(*place)),
                    _ => {}
                }
            }
            Some(Step::Out) => studio.sidebar.put(place_key(studio.browsed().place())),
            Some(Step::Peek) => studio.peek = !studio.peek,
            Some(Step::Escape) if studio.peek => studio.peek = false,
            Some(Step::Escape) if studio.layout.showing(Pane::Sidebar) == Showing::Drawer => {
                actions.push(Action::Focus(Pane::Workbench));
            }
            Some(Step::Escape | Step::Above) | None => {}
        }
    }
    studio.sidebar.settle(&stops);
    let is_focused = studio.pane == Pane::Sidebar;
    let name = rows().find(|row| studio.sidebar.is_at(&row.stop.key));
    let name = name.map_or(tr_delivery!(places), |row| &row.label);
    claim_pane(ui, Pane::Sidebar.id(), space, name);
    let follow = studio.sidebar.take_follow();
    let mut here = None;
    ui.spacing_mut().item_spacing.y = 1.0;
    let mut listed = ui.available_rect_before_wrap();
    let label = RichText::new(tr_delivery!(places)).size(11.0);
    ui.label(label.color(theme.text_faint));
    let place = studio.browsed().place();
    let mut draw = |ui: &mut Ui, row: &mut Row| {
        let is_here = studio.sidebar.is_at(&row.stop.key);
        let size = Vec2::new(ui.available_width(), TREE_ROW);
        let rect = Rect::from_min_size(ui.cursor().min, size);
        if is_here {
            here = Some((rect, row.target.clone(), row.hint.clone()));
        }
        if is_here && follow {
            ui.scroll_to_rect(rect, None);
        } else if !ui.is_rect_visible(rect) {
            ui.allocate_space(size);
            return;
        }
        let item = TreeItem {
            icon: row.icon,
            label: &row.label,
            trailing: row.trailing.as_deref(),
            depth: row.stop.depth,
            is_open: row.stop.is_open,
            is_active: row.is_active,
            is_focused: is_here && is_focused,
            is_strong: matches!(row.target, Target::Place(_) | Target::Section(_)),
        };
        let id = ui.make_persistent_id(("tree", &row.stop.key));
        let shown = tree_row(ui, id, item, theme);
        let response = match row.hint.is_empty() {
            true => shown.response,
            false => shown.response.on_hover_text(&row.hint),
        };
        if shown.folded {
            folds.push((row.stop.key.clone(), row.stop.is_open == Some(false)));
        } else if response.clicked() {
            studio.pane = Pane::Sidebar;
            open(row, false, &mut folds, actions);
            actions.extend(response.double_clicked().then_some(Action::Keep));
            studio.sidebar.put(row.stop.key.clone());
        }
    };
    for row in &mut places {
        draw(ui, row);
    }
    listed.set_bottom(ui.cursor().top());
    ui.add_space(4.0);
    ui.separator();
    let tree = ui.available_rect_before_wrap();
    if lines.is_empty() {
        empty_state(ui, place.icon(), place.title(), place.question(), theme);
    }
    ScrollArea::vertical()
        .id_salt(("tree", place.title()))
        .auto_shrink(false)
        .show(ui, |ui| {
            for line in lines {
                match line {
                    Line::Row(mut row) => draw(ui, &mut row),
                    Line::Label(text) => {
                        ui.horizontal(|ui| {
                            ui.add_space(22.0);
                            let text = RichText::new(text).size(11.0);
                            ui.label(text.color(theme.text_faint));
                        });
                    }
                }
            }
        });
    if ui.input(|input| input.pointer.any_pressed()) && ui.rect_contains_pointer(space) {
        studio.pane = Pane::Sidebar;
    }
    studio.anchors.mark(Anchor::PlacesList, listed);
    studio.anchors.mark(Anchor::SidebarTree, tree);
    if let Some(session) = &mut studio.session {
        session.folders.extend(folds);
    }
    let (row, target, hint) = here.filter(|_| is_focused)?;
    let subject = match target {
        Target::Symbol(id) => Subject::Entity(id),
        Target::Place(place) => Subject::Note(place.title().into(), vec![place.question().into()]),
        Target::Section(section) => Subject::Note(
            section.title().into(),
            vec![section.place().question().into()],
        ),
        Target::Harness(id) => {
            let session = studio.session.as_ref()?;
            Subject::Note(awp_ui::part_name(&session.snapshot, &id), vec![hint])
        }
        Target::Document(id) => Subject::Note(id.to_string(), vec![hint]),
        Target::Folder | Target::Hidden => return None,
    };
    Some(Peeked {
        row,
        is_beside: true,
        subject,
    })
}

fn open(row: &Row, moves: bool, folds: &mut Vec<(String, bool)>, actions: &mut Vec<Action>) {
    actions.push(match &row.target {
        Target::Place(place) => {
            actions.push(Action::Place(*place));
            return;
        }
        Target::Folder => {
            folds.push((row.stop.key.clone(), row.stop.is_open == Some(false)));
            return;
        }
        Target::Hidden => {
            actions.push(Action::Filter(Filter::default()));
            return;
        }
        Target::Section(section) => Action::Section(*section),
        Target::Symbol(id) => Action::Ui(UiEvent::Select(id.clone())),
        Target::Document(id) => Action::Ui(UiEvent::OpenDocument(id.clone())),
        Target::Harness(id) => Action::Ui(UiEvent::OpenHarness(id.clone())),
    });
    actions.push(match moves {
        true => Action::Focus(Pane::Workbench),
        false => Action::CloseDrawer,
    });
    actions.extend(moves.then_some(Action::Keep));
}

pub fn empty_workspace(ui: &mut Ui, is_federated: bool, is_syncing: bool, theme: &Theme) {
    use awp_ui::{tr, tr_remote};
    let (title, hint) = match (is_federated, is_syncing) {
        (false, _) => (tr!(no_files), tr!(no_files_hint)),
        (true, true) => (tr_remote!(first_sync), tr_remote!(first_sync_hint)),
        (true, false) => (tr_remote!(nothing_synced), tr_remote!(nothing_synced_hint)),
    };
    empty_state(ui, IconKind::Folder, title, hint, theme);
}
