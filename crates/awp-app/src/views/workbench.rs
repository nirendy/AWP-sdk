use super::changes::{changes, file_proposals};
use super::findings::findings;
use super::inspector::scrolled;
use super::peek::{Peeked, Subject};
use super::{sidebar::empty_workspace, visual::visual};
use crate::layout::Showing;
use crate::session::{Session, harness_choices};
use crate::state::{Action, CenterTab, Pane, Section, Studio};
use awp_core::{AnyEntityId, Scope};
use awp_ui::{
    DeliveryOutput, DeliveryPage, EditorOptions, IconKind, NavKey, Theme, UiEvent, awp_editor_for,
    badge, claim_pane, delivery_view, highlight_kind_for_path, icon_button, labels, lock_badge,
    pill_button, scope_badge, skill_preview, tr, tr_delivery, tr_remote,
};
use egui::{Align, CursorIcon, Label, Layout, RichText, ScrollArea, Sense, Ui};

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
    header(ui, studio, theme, actions);
    if studio.is_page() {
        if studio.section == Section::Findings {
            return findings(ui, studio, keys, theme, actions);
        }
        changes(ui, studio, keys, theme, actions);
        return None;
    }
    let tab = studio.shown_tab();
    let today = studio.today();
    let is_syncing = studio.is_syncing();
    let is_focused = studio.pane == Pane::Workbench;
    let session = studio.session.as_mut()?;
    if session.snapshot.files.is_empty() {
        empty_workspace(ui, session.manifest().is_some(), is_syncing, theme);
        return None;
    }
    if tab == CenterTab::Effective {
        let output = effective(ui, session, (keys, is_focused), theme)?;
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
    let scope = (studio.section, &studio.filter);
    let edits = keys.contains(&NavKey::Open);
    match tab {
        CenterTab::Effective | CenterTab::Visual => {
            let walk = (keys, is_focused, today.as_str());
            let output = visual(ui, session, scope, walk, theme, actions);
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
        CenterTab::Source => source(ui, session, (edits, is_focused), theme, actions),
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
                    source(ui, session, (edits, is_focused), theme, actions)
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
    }
    trail
}

fn header(ui: &mut Ui, studio: &mut Studio, theme: &Theme, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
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
            if studio.is_outside_view() {
                badge(ui, tr_delivery!(outside_view), theme.warn, theme);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                crumbs(ui, studio, theme, actions);
            });
        });
    });
    let tabs = studio.tabs();
    if studio.is_page() || tabs.len() < 2 {
        ui.add_space(2.0);
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let shown = studio.shown_tab();
        for tab in tabs {
            let icon = Some(tab.icon());
            if pill_button(ui, icon, tab.title(), tab == shown, theme).clicked() {
                actions.push(Action::Tab(tab));
            }
        }
        if let Some(session) = &studio.session {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                owner(ui, session, theme, actions);
            });
        }
    });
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
    (edits, is_focused): (bool, bool),
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let Some(file) = session.active_source() else {
        empty_workspace(ui, session.manifest().is_some(), false, theme);
        return;
    };
    let id = file.id.clone();
    let kind = highlight_kind_for_path(id.as_str());
    let read_only = !awp_workspace::is_editable(file);
    let salt = session.editor_salt(&id);
    let mut text = file.content.clone();
    let diagnostics: Vec<_> = session
        .snapshot
        .diagnostics_for_file(&id)
        .cloned()
        .collect();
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
    };
    let shared = egui::UiBuilder::new().scope_id(egui::Id::unique("awp-source"));
    let output = ui
        .scope_builder(shared, |ui| {
            awp_editor_for(ui, &salt, &mut text, &diagnostics, line, options, theme)
        })
        .inner;
    if output.changed {
        session.type_text(&id, text, ui.ctx());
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
