use crate::budget_view::budget_card;
use crate::facts::{Link, chips, lazily, links};
use crate::grouping::remembered;
use crate::highlight::{highlight_kind_for_path, highlighted};
use crate::icons::IconKind;
use crate::lookup::Lookup;
use crate::manifest_views::{manifest, node_rows, retired, rubric, verification};
use crate::markdown::markdown_preview;
use crate::record::Node;
use crate::remote::scope_badge;
use crate::scope_cards::project_card;
use crate::theme::Theme;
use crate::view_filter::ViewFilter;
use crate::widgets::{
    badge, card, empty_state, grade_color, meta, pill_button, section_header, token_stack,
};
use crate::workflow_overview::{exclusions, is_exclusions};
use crate::workflow_rail::skill_rail;
use crate::workflow_text::{body, mention_links, mentions};
use crate::{UiEvent, labels, tr, tr_remote, tr_views};
use awp_core::{
    AnyEntityId, DiagnosticCode, DocumentKind, FileId, RuleDocument, Scope, SkillId, Span,
    WorkspaceSnapshot,
};
use egui::{Align, Label, RichText, ScrollArea, Ui};

pub fn first_line(file: &FileId) -> Span {
    Span {
        file: file.clone(),
        start_byte: 0,
        end_byte: 0,
        start_line: 1,
        start_col: 1,
        end_line: 1,
        end_col: 1,
    }
}

pub(crate) fn source_button(ui: &mut Ui, file: &FileId, theme: &Theme) -> Option<UiEvent> {
    let label = tr_remote!(open_source);
    pill_button(ui, Some(IconKind::Code), label, false, theme)
        .clicked()
        .then_some(UiEvent::Reveal(first_line(file)))
}

pub(crate) fn document_header(
    ui: &mut Ui,
    document: &RuleDocument,
    snapshot: &WorkspaceSnapshot,
    theme: &Theme,
) -> Option<UiEvent> {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 26.0;
        let event = ui.horizontal_wrapped(|ui| {
            section_header(ui, IconKind::Document, &document.title, None, theme);
            let kind = labels::document_kind(document.kind);
            badge(ui, kind, theme.accent, theme);
            let event = scope_badge(ui, &document.scope, snapshot, theme);
            let tokens = format!(tr!(tokens_fmt), count = document.token_count);
            badge(ui, &tokens, theme.neutral, theme);
            source_button(ui, &document.id, theme).or(event)
        });
        let path = meta(&document.relative_path, theme).monospace();
        ui.add(Label::new(path).truncate());
        event.inner
    })
}

pub fn document_page(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    id: &FileId,
    theme: &Theme,
) -> Option<UiEvent> {
    let document = snapshot.document(id)?;
    let event = document_header(ui, document, snapshot, theme);
    let content = snapshot.file(id).map_or("", |file| &file.content);
    if content.trim().is_empty() {
        let (title, hint) = (tr!(preview_empty), &document.relative_path);
        empty_state(ui, IconKind::Document, title, hint, theme);
        return event;
    }
    contents(ui, snapshot, (document, content), theme).or(event)
}

fn contents(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    (document, content): (&RuleDocument, &str),
    theme: &Theme,
) -> Option<UiEvent> {
    let id = &document.id;
    if let Some(registry) = snapshot.budget_for_file(id) {
        return budget_card(ui, registry, snapshot, theme);
    }
    let lookup = Lookup::new(snapshot, document.scope.clone());
    if id.as_str().ends_with(".md") {
        let mut event = None;
        if document.kind == DocumentKind::ProjectEntity {
            let mut projects = snapshot.projects.iter();
            let owner = projects
                .find(|item| item.entity_file.as_ref() == Some(id) || item.scope == document.scope);
            event = owner.and_then(|project| project_card(ui, project, snapshot, theme));
        }
        return markdown_page(ui, &lookup, (id, content), theme).or(event);
    }
    let is_record = [".yaml", ".yml", ".json"]
        .iter()
        .any(|extension| id.as_str().ends_with(extension));
    if !is_record {
        source_card(ui, id, content, theme);
        return None;
    }
    let parsed = remembered(ui, ("record", id.as_str()), content, || {
        Node::parse(content)
    });
    let Some(node) = parsed.as_ref() else {
        return unreadable(ui, snapshot, id, theme);
    };
    let records = &lookup;
    match document.kind {
        DocumentKind::Verification => verification(ui, records, node, theme),
        DocumentKind::RetiredSkills => retired(ui, records, node, theme),
        DocumentKind::Rubric => rubric(ui, records, node, theme),
        DocumentKind::AddOnContract
        | DocumentKind::AddOnInteractions
        | DocumentKind::SkillCoverage => {
            crate::catalog_view::catalog_document(ui, snapshot, document, theme)
                .unwrap_or_else(|| manifest(ui, records, (id, node), theme))
        }
        DocumentKind::WorkflowDoc if is_exclusions(id) => {
            exclusions(ui, snapshot, (document, node), theme)
        }
        _ => manifest(ui, records, (id, node), theme),
    }
}

fn unreadable(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    id: &FileId,
    theme: &Theme,
) -> Option<UiEvent> {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.label(meta(tr_views!(not_readable), theme).color(theme.warn));
        let mut problems = snapshot.diagnostics_for_file(id);
        let problem = problems.find(|item| matches!(item.code, DiagnosticCode::SyntaxError { .. }));
        if let Some(problem) = problem {
            ui.label(meta(labels::diagnostic(problem), theme));
        }
        source_button(ui, id, theme)
    })
}

fn source_card(ui: &mut Ui, id: &FileId, content: &str, theme: &Theme) {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        let kind = highlight_kind_for_path(id.as_str());
        ScrollArea::horizontal()
            .id_salt(id.as_str())
            .show(ui, |ui| {
                ui.add(Label::new(highlighted(content, kind, theme)).extend());
            });
    });
}

fn front_matter(content: &str) -> Option<&str> {
    let rest = content.strip_prefix("---")?;
    let (front, _) = rest.split_once("\n---")?;
    Some(front)
}

pub(crate) fn sections(text: &str) -> Vec<(&str, &str)> {
    let mut starts = vec![(0, "")];
    let mut fence = None;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let bare = line.trim();
        let mark = ["```", "~~~"]
            .into_iter()
            .find(|mark| bare.starts_with(mark));
        match (fence, mark) {
            (None, Some(mark)) => fence = Some(mark),
            (Some(open), Some(mark)) if open == mark => fence = None,
            (None, None) => {
                if let Some(title) = line.strip_prefix("## ") {
                    starts.push((at, title.trim().trim_end_matches('#').trim_end()));
                }
            }
            _ => {}
        }
        at += line.len();
    }
    let ends = starts.iter().skip(1).map(|(at, _)| *at);
    let ends: Vec<_> = ends.chain([text.len()]).collect();
    let parts = starts.into_iter().zip(ends);
    let parts = parts.map(|((start, title), end)| (title, &text[start..end]));
    parts.filter(|(_, text)| !text.trim().is_empty()).collect()
}

fn markdown_page(
    ui: &mut Ui,
    lookup: &Lookup<'_>,
    (id, content): (&FileId, &str),
    theme: &Theme,
) -> Option<UiEvent> {
    let text = body(content);
    let sections = sections(text);
    let front = front_matter(content).and_then(Node::parse);
    let (skills, documents) = mentions(lookup.snapshot, id, text);
    let documents: Vec<_> = documents.into_iter().filter(|other| other != id).collect();
    let related = mention_links(lookup.snapshot, &lookup.index, (skills, documents));
    let titles: Vec<_> = sections.iter().map(|(title, _)| *title).collect();
    let has_outline = titles.iter().filter(|title| !title.is_empty()).count() > 1;
    let mut event = None;
    let mut target = None;
    if front.as_ref().is_some_and(|node| !node.is_empty()) || !related.is_empty() || has_outline {
        card(ui, theme, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 24.0;
            if let Some(front) = &front {
                event = node_rows(ui, lookup, (front, &["title"]), 0, theme);
            }
            event = links(ui, tr_views!(mentioned), related, theme).or(event.take());
            if has_outline {
                target = outline(ui, &titles, theme);
            }
        });
    }
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        for (place, (_, text)) in sections.iter().enumerate() {
            if target == Some(place) {
                ui.scroll_to_cursor(Some(Align::TOP));
            }
            let salt = [id.as_str(), &place.to_string()].join("#");
            lazily(ui, &salt, |ui| {
                ui.push_id(place, |ui| markdown_preview(ui, text, theme));
                None
            });
        }
    });
    event
}

fn outline(ui: &mut Ui, titles: &[&str], theme: &Theme) -> Option<usize> {
    let mut target = None;
    crate::facts::row(ui, tr_views!(outline), theme, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (place, title) in titles.iter().enumerate() {
                let title = title.replace(['`', '*'], "");
                if !title.is_empty() && pill_button(ui, None, &title, false, theme).clicked() {
                    target = Some(place);
                }
            }
        });
    });
    target
}

pub(crate) fn grade_badge(ui: &mut Ui, snapshot: &WorkspaceSnapshot, id: &SkillId, theme: &Theme) {
    if let Some(compiled) = snapshot.compiled_skill(id) {
        let grade = labels::grade(compiled.rating.grade);
        let text = format!(tr_views!(grade_fmt), grade = grade);
        let color = grade_color(compiled.rating.grade, theme);
        badge(ui, &text, color, theme);
    }
}

pub(crate) fn skill_card(
    ui: &mut Ui,
    lookup: &Lookup<'_>,
    (id, is_open): (&SkillId, bool),
    theme: &Theme,
) -> Option<UiEvent> {
    let snapshot = lookup.snapshot;
    let skill = snapshot.skill(id)?;
    let entity = AnyEntityId::from(id.clone());
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 26.0;
        let mut event = None;
        ui.horizontal_wrapped(|ui| {
            let icon = Some(IconKind::Skill);
            if pill_button(ui, icon, &skill.title, is_open, theme).clicked() {
                event = Some(UiEvent::Select(entity.clone()));
            }
            let kind = labels::skill_kind(skill.kind);
            badge(ui, kind, theme.accent, theme);
            grade_badge(ui, snapshot, id, theme);
            let scope = lookup.index.scope(&entity, &skill.span.file);
            event = scope_badge(ui, &scope, snapshot, theme).or(event.take());
            let label = tr_remote!(open_source);
            let icon = Some(IconKind::Code);
            if is_open && pill_button(ui, icon, label, false, theme).clicked() {
                event = Some(UiEvent::Reveal(skill.span.clone()));
            }
        });
        let description = skill.description.as_deref().unwrap_or_default();
        if !description.is_empty() {
            ui.label(RichText::new(description).size(13.0).color(theme.text));
        }
        if skill.trigger != description {
            crate::facts::fact(ui, tr!(field_trigger), &skill.trigger, theme);
        }
        let goal = skill.goal.as_deref().unwrap_or_default();
        crate::facts::fact(ui, tr!(field_goal), goal, theme);
        if let Some(compiled) = snapshot.compiled_skill(id) {
            let budget = &compiled.budget;
            let (trigger, body) = (budget.trigger_tokens, budget.body_tokens);
            token_stack(ui, tr!(total_tokens), trigger, body, None, theme);
        }
        event
    })
}

pub fn skill_page(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    id: &SkillId,
    theme: &Theme,
) -> Option<UiEvent> {
    let skill = snapshot.skill(id)?;
    let entity = AnyEntityId::from(id.clone());
    let probe = crate::view_filter::Index::new(snapshot);
    let lookup = Lookup::new(snapshot, probe.scope(&entity, &skill.span.file));
    let mut event = skill_card(ui, &lookup, (id, true), theme);
    if !skill.routes.is_empty() {
        event = skill_rail(ui, snapshot, id, theme).or(event);
    }
    let file = &skill.span.file;
    let content = match snapshot.file(file) {
        Some(source) if file.as_str().ends_with(".md") => Some(source.content.as_str()),
        _ => skill.body.as_deref(),
    };
    let Some(content) = content.filter(|text| !text.trim().is_empty()) else {
        return event;
    };
    markdown_page(ui, &lookup, (file, content), theme).or(event)
}

pub(crate) fn document_links(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    documents: &[&RuleDocument],
    theme: &Theme,
) -> Option<UiEvent> {
    let items = documents
        .iter()
        .map(|item| Link::document(snapshot, &item.id).tinted(theme.accent));
    let items = items.collect();
    ui.horizontal_wrapped(|ui| chips(ui, items, theme)).inner
}

pub(crate) fn is_global(filter: ViewFilter<'_>) -> bool {
    (filter.keep)(&Scope::Global)
}
