use crate::cursor::{Cursor, NavKey, PageOutput, flat};
use crate::icons::IconKind;
use crate::theme::Theme;
use crate::tree_row::{TreeItem, tree_row};
use crate::view_filter::Index;
use crate::widgets::meta;
use crate::{UiEvent, labels, tr_delivery, tr_relations};
use awp_core::{
    AnyEntityId, GlossaryUsage, GlossaryUsages, RelationEdge, RelationIndex, Span,
    WorkspaceSnapshot,
};
use egui::{Label, RichText, Ui};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelationLink {
    pub key: String,
    pub label: String,
    pub note: String,
    pub icon: IconKind,
    pub event: UiEvent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelationLine {
    Title {
        text: &'static str,
        count: usize,
        hint: &'static str,
    },
    Link(RelationLink),
}

pub(crate) type UsageGroup<'a> = (&'static str, &'static str, &'a [GlossaryUsage]);

pub(crate) fn usage_groups(usages: &GlossaryUsages) -> [UsageGroup<'_>; 4] {
    [
        (tr_relations!(explicit_links), "", &usages.explicit_links),
        (
            tr_relations!(preferred_mentions),
            tr_relations!(mentions_hint),
            &usages.preferred_mentions,
        ),
        (tr_relations!(avoided_words), "", &usages.avoided_hits),
        (
            tr_relations!(unclear_matches),
            tr_relations!(unclear_hint),
            &usages.unclear_matches,
        ),
    ]
}

fn place_of(span: &Span) -> String {
    format!(
        tr_delivery!(location_fmt),
        path = span.file,
        line = span.start_line
    )
}

pub(crate) fn usage_link(
    snapshot: &WorkspaceSnapshot,
    index: &Index<'_>,
    (key, usage): (String, &GlossaryUsage),
) -> RelationLink {
    let source = usage.source.as_ref();
    let document = snapshot.document(&usage.span.file);
    let file = document.map_or(usage.span.file.as_str(), |item| &item.title);
    let place = place_of(&usage.span);
    RelationLink {
        key,
        label: source.map_or_else(|| file.to_owned(), |id| index.label(id)),
        note: match usage.text.is_empty() || usage.text.contains('#') {
            true => place,
            false => format!(
                tr_relations!(quoted_fmt),
                text = usage.text.split_whitespace().collect::<Vec<_>>().join(" "),
                place = place
            ),
        },
        icon: source.map_or(IconKind::Document, |id| IconKind::for_symbol(id.kind())),
        event: UiEvent::OpenSource {
            id: source.map_or(String::new(), ToString::to_string),
            span: usage.span.clone(),
        },
    }
}

fn edge_links(
    index: &Index<'_>,
    (title, edges): (&str, &[RelationEdge]),
    other: fn(&RelationEdge) -> &AnyEntityId,
) -> Vec<RelationLine> {
    let known = edges.iter().filter(|edge| {
        let id = other(edge);
        index.symbol(id).is_some()
    });
    let links = known.map(|edge| {
        let id = other(edge);
        let relation = labels::relation_kind(edge.kind);
        RelationLine::Link(RelationLink {
            key: [title, relation, id.as_str()].join("|"),
            label: index.label(id),
            note: relation.to_owned(),
            icon: IconKind::for_symbol(id.kind()),
            event: UiEvent::Select(id.clone()),
        })
    });
    links.collect()
}

pub fn relation_lines(
    snapshot: &WorkspaceSnapshot,
    relations: &RelationIndex,
    id: &AnyEntityId,
    others: &[GlossaryUsage],
) -> Vec<RelationLine> {
    let index = Index::new(snapshot);
    let mut lines = Vec::new();
    let mut add = |text, hint, links: Vec<RelationLine>| {
        lines.push(RelationLine::Title {
            text,
            count: links.len(),
            hint,
        });
        lines.extend(links);
    };
    let hits = |title: &str, usages: &[GlossaryUsage]| -> Vec<_> {
        let numbered = usages.iter().enumerate();
        let links = numbered.map(|(place, usage)| {
            let key = [title, &place.to_string()].join("|");
            RelationLine::Link(usage_link(snapshot, &index, (key, usage)))
        });
        links.collect()
    };
    let term = match id {
        AnyEntityId::Term(term) => relations.glossary_usages(term),
        _ => None,
    };
    if let Some(usages) = term {
        for (title, hint, usages) in usage_groups(usages) {
            add(title, hint, hits(title, usages));
        }
    }
    let title = tr_delivery!(used_by);
    let edges = (title, relations.used_by(id));
    add(title, "", edge_links(&index, edges, |edge| &edge.from));
    let title = tr_relations!(uses);
    let edges = (title, relations.uses(id));
    add(title, "", edge_links(&index, edges, |edge| &edge.to));
    if !others.is_empty() && term.is_none() {
        let title = tr_relations!(other_references);
        add(title, "", hits(title, others));
    }
    lines
}

pub fn relation_list(
    ui: &mut Ui,
    lines: &[RelationLine],
    (keys, is_focused, cursor): (&[NavKey], bool, &mut Cursor),
    theme: &Theme,
) -> Option<UiEvent> {
    let links = || {
        lines.iter().filter_map(|line| match line {
            RelationLine::Link(link) => Some(link),
            RelationLine::Title { .. } => None,
        })
    };
    let stops: Vec<_> = links().map(|link| flat(&link.key)).collect();
    let opened = PageOutput::default().walk(cursor, keys, &stops);
    let mut event = opened.and_then(|key| {
        let mut links = links();
        links
            .find(|link| link.key == key)
            .map(|link| link.event.clone())
    });
    let follow = cursor.take_follow();
    ui.spacing_mut().item_spacing.y = 1.0;
    for line in lines {
        match line {
            RelationLine::Title { text, count, hint } => {
                ui.add_space(8.0);
                let title = [*text, &count.to_string()].join(" · ");
                ui.label(RichText::new(title).size(12.5).strong().color(theme.text));
                if !hint.is_empty() && *count > 0 {
                    ui.add(Label::new(meta(*hint, theme)).wrap());
                }
                if *count == 0 {
                    let text = match *text == tr_relations!(uses) {
                        true => tr_relations!(uses_nothing),
                        false if *text == tr_delivery!(used_by) => tr_delivery!(not_used),
                        false => tr_relations!(no_usages),
                    };
                    ui.label(meta(text, theme));
                }
            }
            RelationLine::Link(link) => {
                let is_here = cursor.is_at(&link.key);
                let shown = relation_row(ui, link, is_here && is_focused, theme);
                if is_here && follow {
                    shown.scroll_to_me(None);
                }
                if shown.clicked() {
                    event = Some(link.event.clone());
                }
            }
        }
    }
    event
}

pub(crate) fn relation_row(
    ui: &mut Ui,
    link: &RelationLink,
    is_focused: bool,
    theme: &Theme,
) -> egui::Response {
    let row = TreeItem {
        icon: link.icon,
        label: &link.label,
        trailing: Some(&link.note),
        depth: 0,
        is_open: None,
        is_active: false,
        is_focused,
        is_strong: false,
    };
    let id = ui.make_persistent_id(("relation", &link.key));
    let response = tree_row(ui, id, row, theme).response;
    response.on_hover_text(&link.note)
}
