use crate::highlight::{HighlightKind, highlight_kind_for_path, highlighted};
use crate::icons::IconKind;
use crate::markdown::markdown_preview;
use crate::remote::{scope_badge, scope_color};
use crate::theme::Theme;
use crate::widgets::{badge, card, meta, pill_button, section_header};
use crate::{UiEvent, labels, tr, tr_remote};
use awp_core::{
    Adviser, AnyEntityId, DocumentKind, FileId, Loadout, LoadoutId, Project, RuleDocument, Scope,
    Span, WorkspaceSnapshot,
};
use egui::{Label, RichText, ScrollArea, Ui};

const NAME_WIDTH: f32 = 116.0;

struct Link {
    label: String,
    icon: IconKind,
    event: Option<UiEvent>,
}

impl Link {
    fn document(snapshot: &WorkspaceSnapshot, id: &FileId) -> Self {
        let document = snapshot.document(id);
        Self {
            label: document.map_or(id.as_str(), |item| &item.title).to_owned(),
            icon: IconKind::Document,
            event: document.map(|_| UiEvent::OpenDocument(id.clone())),
        }
    }

    fn symbol(snapshot: &WorkspaceSnapshot, id: AnyEntityId) -> Self {
        let slug = id.as_str().rsplit(':').next().unwrap_or_default();
        let symbol = snapshot.symbol(&id);
        Self {
            label: symbol.map_or(slug, |item| &item.symbol).to_owned(),
            icon: IconKind::for_symbol(id.kind()),
            event: symbol.is_some().then_some(UiEvent::Select(id)),
        }
    }
}

fn row(ui: &mut Ui, name: &str, theme: &Theme, show: impl FnOnce(&mut Ui)) {
    ui.horizontal_top(|ui| {
        let left = ui.cursor().left();
        ui.label(RichText::new(name).color(theme.text_faint));
        ui.add_space((left + NAME_WIDTH - ui.cursor().left()).max(0.0));
        ui.vertical(show);
    });
}

fn fact(ui: &mut Ui, name: &str, value: &str, theme: &Theme) {
    if !value.is_empty() {
        row(ui, name, theme, |ui| {
            ui.label(RichText::new(value).color(theme.text));
        });
    }
}

fn links(ui: &mut Ui, name: &str, links: Vec<Link>, theme: &Theme) -> Option<UiEvent> {
    if links.is_empty() {
        return None;
    }
    let mut chosen = None;
    row(ui, name, theme, |ui| {
        ui.horizontal_wrapped(|ui| {
            for Link { label, icon, event } in links {
                if event.is_none() {
                    let text = format!(tr_remote!(not_found_fmt), name = label);
                    badge(ui, &text, theme.warn, theme);
                } else if pill_button(ui, Some(icon), &label, false, theme).clicked() {
                    chosen = event;
                }
            }
        });
    });
    chosen
}

fn names(ui: &mut Ui, name: &str, values: &[String], theme: &Theme) {
    if !values.is_empty() {
        row(ui, name, theme, |ui| {
            ui.horizontal_wrapped(|ui| {
                for value in values {
                    badge(ui, value, theme.neutral, theme);
                }
            });
        });
    }
}

fn loadouts(
    ui: &mut Ui,
    name: &str,
    ids: &[LoadoutId],
    snapshot: &WorkspaceSnapshot,
    theme: &Theme,
) -> Option<UiEvent> {
    let ids = ids.iter().cloned().map(AnyEntityId::from);
    let items = ids.map(|id| Link::symbol(snapshot, id)).collect();
    links(ui, name, items, theme)
}

pub(crate) fn composition_card(
    ui: &mut Ui,
    loadout: &Loadout,
    snapshot: &WorkspaceSnapshot,
    theme: &Theme,
) -> Option<UiEvent> {
    if loadout.nested_loadouts.is_empty() && loadout.add_ons.is_empty() {
        return None;
    }
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        section_header(ui, IconKind::Loadout, &loadout.symbol, None, theme);
        let nested = &loadout.nested_loadouts;
        let event = loadouts(ui, tr_remote!(nested_loadouts), nested, snapshot, theme);
        names(ui, tr_remote!(add_ons), &loadout.add_ons, theme);
        event
    })
}

fn title(
    ui: &mut Ui,
    id: AnyEntityId,
    name: &str,
    (scope, span): (&Scope, &Span),
    snapshot: &WorkspaceSnapshot,
    theme: &Theme,
) -> Option<UiEvent> {
    ui.horizontal(|ui| {
        let icon = IconKind::for_symbol(id.kind());
        let opened = pill_button(ui, Some(icon), name, true, theme).clicked();
        scope_badge(ui, scope, snapshot, theme);
        let revealed = snapshot.file(&span.file).is_some()
            && pill_button(
                ui,
                Some(IconKind::Code),
                tr_remote!(open_source),
                false,
                theme,
            )
            .clicked();
        if revealed {
            Some(UiEvent::Reveal(span.clone()))
        } else {
            opened.then_some(UiEvent::Select(id))
        }
    })
    .inner
}

pub fn project_card(
    ui: &mut Ui,
    project: &Project,
    snapshot: &WorkspaceSnapshot,
    theme: &Theme,
) -> Option<UiEvent> {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        let place = (&project.scope, &project.span);
        let id = project.id.clone().into();
        let mut event = title(ui, id, &project.name, place, snapshot, theme);
        let parts = [
            (project.has_tenets, tr_remote!(part_tenets)),
            (project.has_glossary, tr_remote!(part_glossary)),
            (project.has_guards, tr_remote!(part_guards)),
            (project.has_budgets, tr_remote!(part_budgets)),
        ];
        for (name, color, wanted) in [
            (tr_remote!(defines), theme.ok, true),
            (tr_remote!(not_defined), theme.neutral, false),
        ] {
            let parts = parts.iter().filter(|(present, _)| *present == wanted);
            let mut parts = parts.map(|(_, part)| part).peekable();
            if parts.peek().is_some() {
                row(ui, name, theme, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        parts.for_each(|part| badge(ui, part, color, theme))
                    });
                });
            }
        }
        if let Some(path) = &project.dispatcher {
            let own = project.workflow_files.iter().find(|id| {
                snapshot
                    .document(id)
                    .is_some_and(|item| item.relative_path.ends_with(path.as_str()))
            });
            match own {
                Some(id) => {
                    let mut link = Link::document(snapshot, id);
                    link.label.clone_from(path);
                    event = links(ui, tr_remote!(dispatcher), vec![link], theme).or(event);
                }
                None => fact(ui, tr_remote!(dispatcher), path, theme),
            }
        }
        names(
            ui,
            tr_remote!(bound_profiles),
            &project.bound_profiles,
            theme,
        );
        let name = tr_remote!(bound_loadouts);
        event = loadouts(ui, name, &project.bound_loadouts, snapshot, theme).or(event);
        let files = project.workflow_files.iter();
        let files = files.map(|id| Link::document(snapshot, id)).collect();
        links(ui, tr_remote!(workflow_files), files, theme).or(event)
    })
}

pub fn adviser_card(
    ui: &mut Ui,
    adviser: &Adviser,
    snapshot: &WorkspaceSnapshot,
    theme: &Theme,
) -> Option<UiEvent> {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        let place = (&adviser.scope, &adviser.span);
        let id = adviser.id.clone().into();
        let mut event = title(ui, id, &adviser.name, place, snapshot, theme);
        if !adviser.description.is_empty() {
            ui.label(
                RichText::new(&adviser.description)
                    .size(13.0)
                    .color(theme.text),
            );
        }
        fact(ui, tr_remote!(remit), &adviser.remit, theme);
        if let Some(soul) = &adviser.soul_file {
            let link = Link::document(snapshot, soul);
            event = links(ui, tr_remote!(soul_file), vec![link], theme).or(event);
        }
        let name = tr_remote!(mounted_loadouts);
        event = loadouts(ui, name, &adviser.loadouts, snapshot, theme).or(event);
        let skills = adviser.skills.iter().cloned().map(AnyEntityId::from);
        let skills = skills.map(|id| Link::symbol(snapshot, id)).collect();
        event = links(ui, tr_remote!(seat_skills), skills, theme).or(event);
        let (known, unknown): (Vec<_>, Vec<_>) = adviser
            .workflows
            .iter()
            .map(|name| (name, workflow(snapshot, name)))
            .partition(|(_, id)| id.is_some());
        let known = known.into_iter().filter_map(|(_, id)| id);
        let known = known.map(|id| Link::document(snapshot, id)).collect();
        event = links(ui, tr_remote!(seat_workflows), known, theme).or(event);
        let unknown: Vec<_> = unknown.into_iter().map(|(name, _)| name.clone()).collect();
        names(ui, tr_remote!(seat_workflows), &unknown, theme);
        names(ui, tr_remote!(adapters), &adviser.adapters, theme);
        names(ui, tr_remote!(watches), &adviser.watches, theme);
        event
    })
}

fn workflow<'a>(snapshot: &'a WorkspaceSnapshot, name: &str) -> Option<&'a FileId> {
    snapshot
        .documents
        .iter()
        .filter(|item| item.kind == DocumentKind::WorkflowDoc && item.scope == Scope::Global)
        .find(|item| {
            let file = item.relative_path.rsplit('/').next().unwrap_or_default();
            file.rsplit_once('.').is_some_and(|(stem, _)| stem == name)
        })
        .map(|item| &item.id)
}

pub fn document_preview(ui: &mut Ui, document: &RuleDocument, content: &str, theme: &Theme) {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            section_header(ui, IconKind::Document, &document.title, None, theme);
            badge(
                ui,
                labels::document_kind(document.kind),
                theme.accent,
                theme,
            );
            let scope = labels::scope(&document.scope, None);
            badge(ui, &scope, scope_color(&document.scope, theme), theme);
            let tokens = format!(tr!(tokens_fmt), count = document.token_count);
            badge(ui, &tokens, theme.neutral, theme);
        });
        let path = meta(&document.relative_path, theme).monospace();
        ui.add(Label::new(path).truncate());
    });
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        let kind = highlight_kind_for_path(&document.relative_path);
        if kind == HighlightKind::Markdown || content.is_empty() {
            markdown_preview(ui, content, theme);
        } else {
            ScrollArea::horizontal()
                .id_salt(document.id.as_str())
                .show(ui, |ui| {
                    ui.add(Label::new(highlighted(content, kind, theme)).extend());
                });
        }
    });
}
