use super::changes::{changes, file_proposals};
use super::findings::findings;
use super::inspector::scrolled;
use super::menu::{Entry, menu};
use super::peek::{Peeked, Subject};
use super::{group::group, sidebar::empty_workspace, tools::tool, visual::visual};
use crate::layout::Showing;
use crate::session::{Session, harness_choices};
use crate::state::{Action, CenterTab, Pane, Section, Studio};
use awp_core::{AnyEntityId, NavigationTarget, Scope};
use awp_ui::{
    Anchor, DeliveryOutput, DeliveryPage, EditorOptions, IconKind, NavKey, TabAction, TabLabel,
    Theme, TutorialAnchors, UiEvent, awp_editor_for, badge, claim_pane, delivery_view,
    highlight_kind_for_path, icon_button, labels, lock_badge, part_name, patch_editor, pill_button,
    scope_badge, skill_preview, tab_strip, tr, tr_delivery, tr_remote, tr_studio,
};
use egui::{Align, CursorIcon, Label, Layout, Rect, RichText, ScrollArea, Sense, Ui, Vec2};

const BESIDE: f32 = 640.0;
const ONE_ROW: f32 = 820.0;

pub fn workbench(
    ui: &mut Ui,
    studio: &mut Studio,
    keys: &[NavKey],
    theme: &Theme,
    actions: &mut Vec<Action>,
) -> Option<Peeked> {
    ui.spacing_mut().interact_size.y = 26.0;
    let space = ui.max_rect();
    let title = trail(studio)
        .pop()
        .map_or_else(String::new, |(name, _)| name);
    claim_pane(ui, Pane::Workbench.id(), space, &title);
    if ui.input(|input| input.pointer.any_pressed()) && ui.rect_contains_pointer(space) {
        studio.pane = Pane::Workbench;
    }
    let mut page = space;
    page.set_top(strip(ui, studio, theme, actions));
    studio.anchors.mark(Anchor::WorkbenchMain, page);
    let active = studio.tabs.active;
    let Some(beside) = studio.tabs.beside else {
        return ui
            .push_id(active, |ui| side(ui, studio, keys, theme, actions))
            .inner;
    };
    let is_right = studio.tabs.is_right;
    let is_wide = ui.available_width() >= BESIDE;
    let whole = ui.available_rect_before_wrap();
    let frame = |first: bool| {
        let gap = if is_wide == first { 6 } else { 0 };
        let margin = match (is_wide, first) {
            (true, true) => egui::Margin {
                right: gap,
                ..egui::Margin::ZERO
            },
            (true, false) => egui::Margin {
                left: 6,
                ..egui::Margin::ZERO
            },
            (false, true) => egui::Margin {
                bottom: 6,
                ..egui::Margin::ZERO
            },
            (false, false) => egui::Margin {
                top: 6,
                ..egui::Margin::ZERO
            },
        };
        egui::Frame::new().inner_margin(margin)
    };
    let mut peeked = None;
    let mut show = |ui: &mut Ui, studio: &mut Studio, is_first: bool| {
        if is_first == is_right {
            other(ui, studio, beside, theme, actions);
        } else {
            let shown = ui.push_id(active, |ui| side(ui, studio, keys, theme, actions));
            peeked = shown.inner;
        }
    };
    let ratio = studio.tabs.ratio;
    let panel = match is_wide {
        true => egui::Panel::left("awp_compare")
            .default_size(whole.width() * ratio)
            .size_range(260.0..=(whole.width() - 260.0)),
        false => egui::Panel::top("awp_compare_stacked")
            .default_size(whole.height() * ratio)
            .size_range(120.0..=(whole.height() - 120.0).max(120.0)),
    };
    let first = panel
        .resizable(true)
        .frame(frame(true))
        .show(ui, |ui| show(ui, studio, true));
    let size = first.response.rect.size() / whole.size();
    let ratio = if is_wide { size.x } else { size.y };
    studio.tabs.ratio = ratio.clamp(0.1, 0.9);
    egui::CentralPanel::default()
        .frame(frame(false))
        .show(ui, |ui| show(ui, studio, false));
    peeked
}

fn other(ui: &mut Ui, studio: &mut Studio, id: u64, theme: &Theme, actions: &mut Vec<Action>) {
    let space = ui.max_rect();
    let is_pressed = ui.input(|input| input.pointer.any_pressed());
    let is_pressed = is_pressed && ui.rect_contains_pointer(space);
    let mut asked = Vec::new();
    ui.push_id(id, |ui| {
        studio.beside(|studio| {
            studio.is_beside = true;
            side(ui, studio, &[], theme, &mut asked);
            studio.is_beside = false;
        })
    });
    if is_pressed || !asked.is_empty() {
        actions.push(Action::Tabs(TabAction::Open(id)));
    }
    actions.extend(asked);
}

fn strip(ui: &mut Ui, studio: &mut Studio, theme: &Theme, actions: &mut Vec<Action>) -> f32 {
    let shown = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (is_forward, icon, label, action) in [
            (false, IconKind::Back, tr_delivery!(back), Action::Back),
            (
                true,
                IconKind::Forward,
                tr_delivery!(forward),
                Action::Forward,
            ),
        ] {
            ui.add_enabled_ui(studio.history.can_travel(is_forward), |ui| {
                if icon_button(ui, icon, 26.0, false, label, theme).clicked() {
                    actions.push(action);
                }
            });
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let is_shown = studio.layout.showing(Pane::Inspector) != Showing::Hidden;
            let label = tr_delivery!(toggle_inspector);
            if icon_button(ui, IconKind::Panel, 26.0, is_shown, label, theme).clicked() {
                actions.push(Action::Toggle(Pane::Inspector));
            }
            let labels = studio.tab_labels();
            compare(ui, studio, &labels, theme, actions);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let shown = (studio.tabs.active, studio.tabs.beside);
                let action = tab_strip(ui, &labels, shown, theme);
                actions.extend(action.map(Action::Tabs));
            });
        });
    });
    let place = shown.response.rect;
    studio.anchors.mark(Anchor::TabStrip, place);
    ui.add_space(2.0);
    ui.cursor().top()
}

fn compare(
    ui: &mut Ui,
    studio: &Studio,
    labels: &[TabLabel],
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let is_split = studio.tabs.beside.is_some();
    let label = match is_split {
        true => tr_studio!(compare_end),
        false => tr_studio!(compare),
    };
    let button = icon_button(ui, IconKind::Split, 26.0, is_split, label, theme);
    if is_split {
        if button.clicked() {
            actions.push(Action::Tabs(TabAction::EndCompare));
        }
        return;
    }
    egui::Popup::menu(&button)
        .id(egui::Id::unique("awp-compare"))
        .show(|ui| {
            ui.set_width(260.0);
            let harnesses = studio.other_harnesses().into_iter().map(|harness| {
                let session = studio.session.as_ref();
                let name = harness.as_ref().zip(session);
                let name = name.map(|(id, session)| part_name(&session.snapshot, id));
                let name = name.unwrap_or_else(|| tr_delivery!(no_harness).to_owned());
                Entry::Choice(IconKind::Bolt, name, Action::CompareHarness(harness))
            });
            let others = labels.iter().filter(|tab| tab.id != studio.tabs.active);
            let others = others.map(|tab| {
                let action = Action::Tabs(TabAction::Compare(tab.id));
                Entry::Choice(tab.icon, tab.title.clone(), action)
            });
            let entries: Vec<_> = harnesses.chain(others).collect();
            let title = match entries.is_empty() {
                true => tr_studio!(compare_none),
                false => tr_studio!(compare_with),
            };
            let title = Entry::Label(title);
            let entries: Vec<_> = std::iter::once(title).chain(entries).collect();
            actions.extend(menu(ui, "compare", &entries, theme));
        });
}

fn side(
    ui: &mut Ui,
    studio: &mut Studio,
    keys: &[NavKey],
    theme: &Theme,
    actions: &mut Vec<Action>,
) -> Option<Peeked> {
    header(ui, studio, theme, actions);
    if studio.section.tool().is_some() {
        tool(ui, studio, keys, theme, actions);
        return None;
    }
    if studio.is_page() {
        if studio.section == Section::Findings {
            return findings(ui, studio, keys, theme, actions);
        }
        changes(ui, studio, keys, theme, actions);
        return None;
    }
    body(ui, studio, keys, theme, actions)
}

fn mark_rows(anchors: &mut TutorialAnchors, row: Option<Rect>, table: Option<Rect>) {
    let Some((row, table)) = row.zip(table) else {
        return;
    };
    let near = row.expand2(Vec2::new(0.0, row.height())).intersect(table);
    if near.is_positive() {
        anchors.mark(Anchor::Rows, near);
    }
}

fn body(
    ui: &mut Ui,
    studio: &mut Studio,
    keys: &[NavKey],
    theme: &Theme,
    actions: &mut Vec<Action>,
) -> Option<Peeked> {
    let tab = studio.shown_tab();
    let today = studio.today();
    let is_syncing = studio.is_syncing();
    let is_focused = studio.pane == Pane::Workbench && !studio.is_beside;
    let beside = studio.tabs.beside.filter(|_| studio.is_beside);
    let shown = (beside.unwrap_or(studio.tabs.active), tab);
    let target = studio.group_target();
    let open_views = match studio.shows_group() {
        true => studio.open_views(),
        false => Vec::new(),
    };
    let session = studio.session.as_mut()?;
    if session.snapshot.files.is_empty() {
        empty_workspace(ui, session.manifest().is_some(), is_syncing, theme);
        return None;
    }
    if tab == CenterTab::Effective {
        let output = effective(ui, session, (keys, is_focused), theme)?;
        if beside.is_none() {
            mark_rows(&mut studio.anchors, output.focused_row, output.table);
        }
        actions.extend(output.event.map(Action::Ui));
        studio.peek = (output.explain || studio.peek != output.peek) && !output.escape;
        let row = output.focused_row.filter(|_| is_focused)?;
        return Some(Peeked {
            row,
            is_beside: false,
            subject: Subject::Delivery,
        });
    }
    if keys.contains(&NavKey::Escape) {
        studio.peek = false;
    }
    if let Some(target) = target.filter(|_| tab == CenterTab::Group) {
        let own = (&studio.personal, open_views.as_slice());
        let shown = (&target, today.as_str());
        let space = ui.max_rect();
        let output = group(ui, session, shown, own, (keys, is_focused), theme);
        if beside.is_none() {
            let row = output.focused.as_ref().map(|(row, _)| *row);
            mark_rows(&mut studio.anchors, row, Some(space));
        }
        actions.extend(output.event.map(Action::Ui));
        actions.extend(output.keeps.then_some(Action::Keep));
        studio.peek = (output.explain || studio.peek != output.peek) && !output.escape;
        let (row, key) = output.focused.filter(|_| is_focused)?;
        let subject = match session.entity_named(&key) {
            Some(id) => Subject::Entity(id.clone()),
            None if target == awp_core::GroupTarget::AllSurfaces => Subject::Surface(key),
            None => Subject::Note(key, Vec::new()),
        };
        return Some(Peeked {
            row,
            is_beside: false,
            subject,
        });
    }
    let scope = (studio.section, &studio.filter);
    let edits = keys.contains(&NavKey::Open);
    match tab {
        CenterTab::Group | CenterTab::Effective | CenterTab::Visual => {
            let walk = (keys, is_focused, today.as_str());
            let space = ui.max_rect();
            let output = visual(ui, session, scope, walk, theme, actions);
            if beside.is_none() {
                let row = output.focused.as_ref().map(|(row, _)| *row);
                mark_rows(&mut studio.anchors, row, Some(space));
            }
            actions.extend(output.event.map(Action::Ui));
            studio.peek = (output.explain || studio.peek != output.peek) && !output.escape;
            let (row, key) = output.focused.filter(|_| is_focused)?;
            let subject = match studio.section {
                Section::Surfaces => Subject::Surface(key),
                _ => {
                    let mut symbols = session.snapshot.symbols.iter();
                    Subject::Entity(symbols.find(|item| item.id.as_str() == key)?.id.clone())
                }
            };
            return Some(Peeked {
                row,
                is_beside: false,
                subject,
            });
        }
        CenterTab::Source => source(ui, session, (edits, is_focused, shown), theme, actions),
        CenterTab::Compiled => compiled(ui, session, keys, theme),
        CenterTab::Split => {
            let width = ui.available_width();
            let has_compiled = !session.variants().is_empty();
            egui::Panel::right("awp_split")
                .resizable(true)
                .default_size(width * 0.54)
                .size_range(260.0..=(width - 260.0).max(260.0))
                .frame(egui::Frame::new().inner_margin(egui::Margin {
                    left: 8,
                    ..egui::Margin::ZERO
                }))
                .show(ui, |ui| {
                    if has_compiled {
                        ui.horizontal(|ui| {
                            for (compiled, tab) in
                                [(false, CenterTab::Visual), (true, CenterTab::Compiled)]
                            {
                                let active = studio.split_compiled == compiled;
                                if pill_button(ui, None, tab.title(), active, theme).clicked() {
                                    studio.split_compiled = compiled;
                                }
                            }
                        });
                    }
                    if studio.split_compiled && has_compiled {
                        compiled(ui, session, keys, theme);
                    } else {
                        let walk = (keys, is_focused, today.as_str());
                        visual(ui, session, scope, walk, theme, actions);
                    }
                });
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    source(ui, session, (edits, is_focused, shown), theme, actions)
                });
        }
    }
    None
}

fn trail(studio: &Studio) -> Vec<(String, Action)> {
    let place = studio.section.place();
    let mut trail = vec![(place.title().to_owned(), Action::Place(place))];
    if place.title() != studio.section.title() {
        let title = studio.section.title().to_owned();
        trail.push((title, Action::Section(studio.section)));
    }
    let Some(session) = studio.session.as_ref().filter(|_| !place.is_page()) else {
        return trail;
    };
    if let Some(document) = session.document() {
        let open = Action::Ui(UiEvent::OpenDocument(document.id.clone()));
        trail.push((document.title.clone(), open));
    } else if let Some(harness) = session.opened_harness() {
        let open = Action::Ui(UiEvent::OpenHarness(harness.id.clone()));
        trail.push((harness.name.clone(), open));
    } else if let Some(symbol) = session.selected_symbol() {
        let open = match &symbol.span {
            Some(span) => UiEvent::Reveal(span.clone()),
            None => UiEvent::Select(symbol.id.clone()),
        };
        trail.push((symbol.label().to_owned(), Action::Ui(open)));
    } else if let Some(file) = session
        .active_source()
        .filter(|_| studio.shows_loose_file())
    {
        let target = NavigationTarget::Document(file.id.clone());
        let open = Action::Ui(UiEvent::Open(target));
        trail.push((file.id.to_string(), open));
    }
    trail
}

fn header(ui: &mut Ui, studio: &Studio, theme: &Theme, actions: &mut Vec<Action>) {
    let tabs = studio.tabs();
    let has_tabs = !studio.is_page() && tabs.len() > 1;
    let is_wide = ui.available_width() >= ONE_ROW;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if studio.is_outside_view() {
                badge(ui, tr_delivery!(outside_view), theme.warn, theme)
            }
            if let Some(session) = studio.session.as_ref().filter(|_| has_tabs) {
                owner(ui, session, theme, actions);
            }
            if has_tabs && is_wide {
                for tab in tabs.iter().rev() {
                    center_tab(ui, studio, *tab, theme, actions);
                }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                crumbs(ui, studio, theme, actions);
            });
        });
    });
    if has_tabs && !is_wide {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for tab in tabs {
                center_tab(ui, studio, tab, theme, actions);
            }
        });
    }
    ui.add_space(2.0);
}

fn center_tab(
    ui: &mut Ui,
    studio: &Studio,
    tab: CenterTab,
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let is_shown = tab == studio.shown_tab();
    let button = pill_button(ui, Some(tab.icon()), tab.title(), is_shown, theme);
    if button.on_hover_text(tab.hint()).clicked() {
        actions.push(Action::Tab(tab));
    }
}

fn crumbs(ui: &mut Ui, studio: &Studio, theme: &Theme, actions: &mut Vec<Action>) {
    let trail = trail(studio);
    let last = trail.len() - 1;
    for (place, (name, action)) in trail.into_iter().enumerate() {
        if place > 0 {
            ui.label(RichText::new("/").color(theme.text_faint));
        }
        if place == last {
            let name = RichText::new(name).size(14.0).strong().color(theme.text);
            ui.add(Label::new(name).truncate());
            continue;
        }
        let name = RichText::new(name).color(theme.text_dim);
        let link = Label::new(name).sense(Sense::CLICK);
        let link = ui.add(link).on_hover_cursor(CursorIcon::PointingHand);
        if link.clicked() {
            actions.push(action);
        }
    }
}

fn owner(ui: &mut Ui, session: &Session, theme: &Theme, actions: &mut Vec<Action>) {
    let source = session.active_source();
    if source.is_some_and(|file| !awp_workspace::is_editable(file)) {
        lock_badge(ui, theme);
    }
    let scope = if let Some(document) = session.document() {
        let kind = labels::document_kind(document.kind);
        badge(ui, kind, theme.accent, theme);
        &document.scope
    } else if let Some(symbol) = session.selected_symbol() {
        if Section::owning(&symbol.scope) != Section::holding(symbol.kind) {
            badge(ui, labels::symbol_kind(symbol.kind), theme.accent, theme);
        }
        &symbol.scope
    } else {
        return;
    };
    if *scope != Scope::Workspace {
        let opened = scope_badge(ui, scope, &session.snapshot, theme);
        actions.extend(opened.map(Action::Ui));
    }
}

fn effective(
    ui: &mut Ui,
    session: &mut Session,
    (keys, is_focused): (&[NavKey], bool),
    theme: &Theme,
) -> Option<DeliveryOutput> {
    let receiver = session.receiver()?;
    let mut state = std::mem::take(&mut session.delivery);
    let snapshot = &session.snapshot;
    let choices = harness_choices(snapshot, &receiver).into_iter();
    let harnesses = choices.map(|id| id.and_then(|id| snapshot.harness(&id)));
    let harnesses: Vec<_> = harnesses.collect();
    let chosen = session.chosen_harness();
    let output = session.delivered().map(|report| {
        let page = DeliveryPage {
            snapshot,
            report: report.as_ref().map_err(String::as_str),
            chosen: chosen.as_deref(),
            harnesses: &harnesses,
            is_focused,
        };
        delivery_view(ui, &page, keys, &mut state, theme)
    });
    if output.is_none() {
        ui.ctx().request_repaint();
    }
    session.delivery = state;
    output
}

fn source(
    ui: &mut Ui,
    session: &mut Session,
    (edits, is_focused, (tab, view)): (bool, bool, (u64, CenterTab)),
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let Some(file) = session.active_source() else {
        empty_workspace(ui, session.manifest().is_some(), false, theme);
        return;
    };
    let id = file.id.clone();
    let is_patch = session.is_patch(&id);
    let mut salt = session.editor_salt(&id);
    ui.horizontal(|ui| {
        let path = RichText::new(id.as_str()).monospace().color(theme.text_dim);
        if session.dirty().contains(&id) {
            badge(ui, tr!(unsaved), theme.warn, theme);
        }
        for (shown, text, hint) in [
            (
                session.is_diverged(&id),
                tr_remote!(changed_at_source),
                tr_remote!(changed_at_source_hint),
            ),
            (
                session.is_detached(&id),
                tr_remote!(draft_detached),
                tr_remote!(publish_detached_hint),
            ),
        ] {
            if shown {
                ui.scope(|ui| badge(ui, text, theme.accent2, theme))
                    .response
                    .on_hover_text(hint);
            }
        }
        if (session.is_diverged(&id) || session.is_detached(&id))
            && pill_button(ui, None, tr_remote!(discard_draft), false, theme).clicked()
        {
            actions.push(Action::AskDiscard(id.clone()));
        }
        file_proposals(ui, session, &id, theme, actions);
        ui.add(Label::new(path).truncate());
    });
    let saved = is_patch.then(|| session.saved_text(&id).to_owned());
    let Some(file) = session.snapshot.file(&id) else {
        return;
    };
    let patch = saved.as_deref().and_then(|saved| {
        patch_editor(
            ui,
            &session.snapshot,
            file,
            saved,
            &mut session.panes.upstream,
            theme,
        )
    });
    let read_only = !awp_workspace::is_editable(file) || (is_patch && patch.is_none());
    let (kind, mut text) = if let Some(edit) = &patch {
        salt.push_str(&format!("/{}", edit.file.path));
        (
            highlight_kind_for_path(&edit.file.path),
            edit.file.after_selected.clone(),
        )
    } else {
        (highlight_kind_for_path(id.as_str()), file.content.clone())
    };
    let diagnostics: Vec<_> = session
        .snapshot
        .diagnostics_for_file(&id)
        .filter(|_| !is_patch)
        .cloned()
        .collect();
    let layer = ui.layer_id();
    let focusable = ui.memory(|memory| memory.allows_interaction(layer))
        && !ui.input(|input| input.pointer.any_click());
    let line = if focusable {
        session.scroll_to_line.take()
    } else {
        ui.ctx().request_repaint();
        None
    };
    let options = EditorOptions {
        kind,
        read_only,
        focus: edits || (is_focused && line.is_some()),
        view: view as u64,
    };
    let shared = egui::UiBuilder::new().scope_id(egui::Id::unique(("awp-source", tab)));
    let output = ui
        .scope_builder(shared, |ui| {
            awp_editor_for(ui, &salt, &mut text, &diagnostics, line, options, theme)
        })
        .inner;
    if output.changed {
        let content = match patch {
            Some(edit) => edit.derive(&text),
            None => text,
        };
        session.type_text(&id, content, ui.ctx());
        actions.push(Action::Keep);
    }
    actions.extend(output.event.map(Action::Ui));
}

fn compiled(ui: &mut Ui, session: &mut Session, keys: &[NavKey], theme: &Theme) {
    let variants = session.variants();
    let Some(mut skill) = variants
        .iter()
        .copied()
        .find(|variant| variant.loadout_id == session.compiled_loadout)
        .or_else(|| variants.first().copied())
    else {
        return;
    };
    let mut chosen = None;
    if variants.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            for variant in variants {
                let loadout = variant.loadout_id.as_ref();
                let label = loadout.map_or(tr!(standalone), |id| {
                    let loadout = AnyEntityId::from(id.clone());
                    let loadout = session.snapshot.symbol(&loadout);
                    loadout.map_or(id.as_str(), |loadout| loadout.label())
                });
                let active = variant.relative_path == skill.relative_path;
                if pill_button(ui, None, label, active, theme)
                    .on_hover_text(&variant.relative_path)
                    .clicked()
                {
                    skill = variant;
                    chosen = Some(variant.loadout_id.clone());
                }
            }
        });
    }
    ScrollArea::vertical()
        .id_salt(("compiled", &skill.relative_path))
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.scroll_with_delta(scrolled(keys));
            skill_preview(ui, skill, theme);
        });
    if let Some(loadout) = chosen {
        session.compiled_loadout = loadout;
    }
}
