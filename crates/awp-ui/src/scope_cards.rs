use crate::budget_view::budget_rows;
use crate::decision_map::status_color;
use crate::decision_view::area_counts;
use crate::facts::{Link, explore, fact, links, names, row};
use crate::highlight::{HighlightKind, highlight_kind_for_path, highlighted};
use crate::icons::IconKind;
use crate::markdown::markdown_preview;
use crate::overlay_records::Records;
use crate::remote::scope_badge;
use crate::theme::Theme;
use crate::view_filter::{Index, ViewFilter};
use crate::widgets::{badge, card, meta, pill_button, section_header};
use crate::{UiEvent, labels, tr, tr_remote, tr_views};
use awp_core::{
    Adviser, AnyEntityId, Decision, DecisionStatus, DocumentKind, FileId, Loadout, LoadoutId,
    Project, RuleDocument, Scope, Span, SymbolKind, WorkspaceSnapshot,
};
use egui::{Label, RichText, ScrollArea, Ui};

fn loadouts(
    ui: &mut Ui,
    name: &str,
    ids: &[LoadoutId],
    index: &Index<'_>,
    theme: &Theme,
) -> Option<UiEvent> {
    let ids = ids.iter().cloned().map(AnyEntityId::from);
    let items = ids.map(|id| Link::symbol(index, &id)).collect();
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
        let records = Records::new(snapshot, ViewFilter::everything());
        let title = records.index.label(&loadout.id.clone().into());
        section_header(ui, IconKind::Loadout, &title, None, theme);
        let nested = &loadout.nested_loadouts;
        let name = tr_remote!(nested_loadouts);
        let event = loadouts(ui, name, nested, &records.index, theme);
        add_ons(ui, &records, &loadout.add_ons, theme).or(event)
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

fn add_ons(ui: &mut Ui, records: &Records<'_>, ids: &[String], theme: &Theme) -> Option<UiEvent> {
    let items = ids.iter().map(|id| records.add_on_link(id));
    let (known, unknown): (Vec<_>, Vec<_>) = items.partition(|link| link.event.is_some());
    let event = links(ui, tr_remote!(add_ons), known, theme);
    let unknown: Vec<_> = unknown.into_iter().map(|link| link.label).collect();
    names(ui, tr_views!(other_add_ons), &unknown, theme);
    event
}

fn parts(ui: &mut Ui, project: &Project, theme: &Theme) {
    let parts = [
        (project.has_decisions, tr_views!(decisions)),
        (project.has_tenets, tr_remote!(part_tenets)),
        (project.has_glossary, tr_remote!(part_glossary)),
        (project.has_guards, tr_remote!(part_guards)),
        (project.has_budgets, tr_remote!(part_budgets)),
        (project.has_specs, tr_views!(specs)),
    ];
    for (name, color, wanted) in [
        (tr_remote!(defines), theme.ok, true),
        (tr_remote!(not_defined), theme.neutral, false),
    ] {
        let parts = parts.iter().filter(|(present, _)| *present == wanted);
        let mut parts = parts.map(|(_, part)| part).peekable();
        if parts.peek().is_some() {
            row(ui, name, theme, |ui| {
                ui.horizontal_wrapped(|ui| parts.for_each(|part| badge(ui, part, color, theme)));
            });
        }
    }
}

fn dispatcher(
    ui: &mut Ui,
    project: &Project,
    snapshot: &WorkspaceSnapshot,
    theme: &Theme,
) -> Option<UiEvent> {
    let path = project.dispatcher.as_deref()?;
    let bare = path.trim_start_matches("./").trim_start_matches(".awp/");
    let own = project
        .workflow_files
        .iter()
        .find(|id| id.as_str() == path || id.as_str().ends_with(bare));
    let link = match own {
        Some(id) => Link::document(snapshot, id),
        None => Link {
            label: path.to_owned(),
            icon: IconKind::Route,
            color: None,
            hint: String::new(),
            event: None,
        },
    };
    links(ui, tr_remote!(dispatcher), vec![link], theme)
}

fn adapter(ui: &mut Ui, project: &Project, theme: &Theme) {
    let Some(adapter) = &project.adapter else {
        return;
    };
    let entrypoint = adapter.entrypoint.as_deref().unwrap_or_default();
    fact(ui, tr_views!(entrypoint), entrypoint, theme);
    names(ui, tr_views!(markers), &adapter.markers, theme);
    if adapter.modules.is_empty() {
        return;
    }
    row(ui, tr_views!(modules), theme, |ui| {
        ui.horizontal_wrapped(|ui| {
            for module in &adapter.modules {
                let name = match module.label.is_empty() {
                    true => &module.id,
                    false => &module.label,
                };
                let count = module.resource_count;
                let text = format!(tr_views!(resources_fmt), name = name, count = count);
                let color = if module.enabled {
                    theme.ok
                } else {
                    theme.neutral
                };
                badge(ui, &text, color, theme);
            }
        });
    });
}

fn decisions(ui: &mut Ui, held: &[&Decision], theme: &Theme) {
    if held.is_empty() {
        return;
    }
    row(ui, tr_views!(decisions), theme, |ui| {
        ui.horizontal_wrapped(|ui| {
            for status in [
                DecisionStatus::Accepted,
                DecisionStatus::Proposed,
                DecisionStatus::Deprecated,
                DecisionStatus::Superseded,
            ] {
                let count = held.iter().filter(|item| item.status == status).count();
                if count > 0 {
                    let name = labels::decision_status(status);
                    let text = [name, &count.to_string()].join(" · ");
                    badge(ui, &text, status_color(status, theme), theme);
                }
            }
            for (area, count) in area_counts(held.iter().copied()) {
                if !area.is_empty() {
                    let text = [area, &count.to_string()].join(" · ");
                    badge(ui, &text, theme.accent2, theme);
                }
            }
        });
    });
}

fn jumps(ui: &mut Ui, project: &Project, theme: &Theme) -> Option<UiEvent> {
    let mut event = None;
    ui.horizontal_wrapped(|ui| {
        for (shown, kind, label) in [
            (
                project.has_tenets || project.has_decisions,
                SymbolKind::Principle,
                tr_views!(jump_tenets),
            ),
            (
                project.has_decisions,
                SymbolKind::Decision,
                tr_views!(jump_decisions),
            ),
            (
                project.has_glossary,
                SymbolKind::Term,
                tr_views!(jump_glossary),
            ),
            (
                !project.workflow_files.is_empty(),
                SymbolKind::Workflow,
                tr!(workflows),
            ),
            (project.has_guards, SymbolKind::Guard, tr!(guards)),
        ] {
            if shown {
                event = explore(ui, (&project.scope, kind), label, theme).or(event.take());
            }
        }
    });
    event
}

pub fn project_card(
    ui: &mut Ui,
    project: &Project,
    snapshot: &WorkspaceSnapshot,
    theme: &Theme,
) -> Option<UiEvent> {
    let records = Records::new(snapshot, ViewFilter::everything());
    let index = &records.index;
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 26.0;
        let place = (&project.scope, &project.span);
        let id = project.id.clone().into();
        let mut event = title(ui, id, &project.name, place, snapshot, theme);
        if !project.description.is_empty() {
            let text = RichText::new(&project.description).size(13.0);
            ui.label(text.color(theme.text));
        }
        event = jumps(ui, project, theme).or(event);
        let status = project.status.as_deref().unwrap_or_default();
        fact(ui, tr_views!(status), status, theme);
        let category = project.category.as_deref().unwrap_or_default();
        fact(ui, tr_views!(category), category, theme);
        names(ui, tr_views!(repositories), &project.repositories, theme);
        parts(ui, project, theme);
        let own = snapshot.decisions.iter();
        let own = own
            .filter(|item| index.scope(&item.id.clone().into(), &item.span.file) == project.scope);
        decisions(ui, &own.collect::<Vec<_>>(), theme);
        event = dispatcher(ui, project, snapshot, theme).or(event);
        adapter(ui, project, theme);
        let name = tr_remote!(bound_profiles);
        names(ui, name, &project.bound_profiles, theme);
        let name = tr_remote!(bound_loadouts);
        event = loadouts(ui, name, &project.bound_loadouts, index, theme).or(event);
        event = add_ons(ui, &records, &project.bound_add_ons, theme).or(event);
        for registry in snapshot.budgets.iter().filter(|b| b.scope == project.scope) {
            row(ui, tr_remote!(part_budgets), theme, |ui| {
                event = budget_rows(ui, registry, theme).or(event.take());
            });
        }
        let files = project.overview_file.iter().chain(&project.entity_file);
        let files = files.map(|id| Link::document(snapshot, id)).collect();
        event = links(ui, tr_views!(document_overview), files, theme).or(event);
        let files = project.workflow_files.iter();
        let files = files.map(|id| Link::document(snapshot, id)).collect();
        links(ui, tr_remote!(workflow_files), files, theme).or(event)
    })
}

fn seat_badges(ui: &mut Ui, adviser: &Adviser, theme: &Theme) {
    ui.horizontal_wrapped(|ui| {
        if let Some(presence) = &adviser.presence {
            let color = match AdviserGroup::of(adviser) {
                AdviserGroup::Live => theme.ok,
                _ => theme.neutral,
            };
            badge(ui, presence, color, theme);
        }
        match adviser.council_seat {
            Some(true) => badge(ui, tr_views!(council_seat), theme.accent, theme),
            Some(false) => badge(ui, tr_views!(no_council_seat), theme.neutral, theme),
            None => {}
        }
        if adviser.marketplace_only {
            badge(ui, tr_views!(advisers_market), theme.warn, theme);
        }
        match (&adviser.runtime_name, &adviser.bot_id) {
            (Some(name), _) => {
                let text = format!(tr_views!(bot_fmt), name = name);
                badge(ui, &text, theme.accent2, theme);
            }
            (None, Some(bot)) => {
                let text = format!(tr_views!(bot_fmt), name = bot);
                badge(ui, &text, theme.accent2, theme);
            }
            (None, None) => badge(ui, tr_views!(no_bot), theme.neutral, theme),
        }
    });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdviserGroup {
    Live,
    Quiet,
    MarketplaceOnly,
}

impl AdviserGroup {
    pub const ALL: [Self; 3] = [Self::Live, Self::Quiet, Self::MarketplaceOnly];

    pub fn of(adviser: &Adviser) -> Self {
        let presence = adviser.presence.as_deref().unwrap_or_default();
        if adviser.marketplace_only {
            Self::MarketplaceOnly
        } else if matches!(presence, "quiet" | "background" | "hidden") {
            Self::Quiet
        } else {
            Self::Live
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Live => tr_views!(advisers_live),
            Self::Quiet => tr_views!(advisers_quiet),
            Self::MarketplaceOnly => tr_views!(advisers_market),
        }
    }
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
        let index = &Index::new(snapshot);
        let mut event = title(ui, id, &adviser.name, place, snapshot, theme);
        seat_badges(ui, adviser, theme);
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
        event = loadouts(ui, name, &adviser.loadouts, index, theme).or(event);
        let skills = adviser.skills.iter().cloned().map(AnyEntityId::from);
        let skills = skills.map(|id| Link::symbol(index, &id)).collect();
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

pub fn document_preview(
    ui: &mut Ui,
    document: &RuleDocument,
    content: &str,
    snapshot: &WorkspaceSnapshot,
    theme: &Theme,
) {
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
            scope_badge(ui, &document.scope, snapshot, theme);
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
