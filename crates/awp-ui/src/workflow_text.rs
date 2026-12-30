use crate::facts::Link;
use crate::view_filter::slug;
use awp_core::{AnyEntityId, DocumentKind, FileId, Workflow, WorkflowStep, WorkspaceSnapshot};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Awp,
    Markdown,
    Stages,
    Yaml,
}

pub(crate) fn format_of(workflow: &Workflow) -> Format {
    let path = workflow.span.file.as_str();
    match path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("md") => Format::Markdown,
        Some("ts") => Format::Stages,
        Some("yaml" | "yml") => Format::Yaml,
        _ => Format::Awp,
    }
}

pub(crate) fn section<'a>(
    snapshot: &'a WorkspaceSnapshot,
    workflow: &Workflow,
    step: &WorkflowStep,
) -> &'a str {
    if format_of(workflow) != Format::Markdown {
        return "";
    }
    let content = snapshot
        .file(&step.span.file)
        .map_or("", |file| &file.content);
    let end = workflow
        .steps
        .iter()
        .map(|other| other.span.start_byte)
        .filter(|&start| start > step.span.start_byte)
        .min()
        .unwrap_or(content.len());
    let start = step.span.end_byte.min(end);
    content.get(start..end).unwrap_or_default().trim()
}

pub(crate) fn excerpt(section: &str) -> String {
    let lines = section.lines().map(str::trim);
    let lines = lines.skip_while(|line| line.is_empty());
    let text: Vec<_> = lines
        .take_while(|line| !line.is_empty() && !line.starts_with(['#', '`', '|']))
        .collect();
    unmarked(&text.join(" "))
}

fn unmarked(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, tail)) = rest.split_once("](") {
        let Some(((lead, label), (_, after))) = before.rsplit_once('[').zip(tail.split_once(')'))
        else {
            break;
        };
        plain.extend([lead, label]);
        rest = after;
    }
    plain.push_str(rest);
    plain.replace(['`', '*'], "")
}

fn between<'a>(text: &'a str, open: &str, close: char) -> impl Iterator<Item = &'a str> {
    let parts = text.split(open).skip(1);
    parts.filter_map(move |part| part.split_once(close).map(|(inside, _)| inside))
}

pub(crate) fn mentions(
    snapshot: &WorkspaceSnapshot,
    from: &FileId,
    section: &str,
) -> (Vec<AnyEntityId>, Vec<FileId>) {
    let mut documents = BTreeSet::new();
    for target in between(section, "](", ')') {
        let target = target.split(['#', '?']).next().unwrap_or_default();
        let bare = target.trim_start_matches(['.', '/']);
        if bare.is_empty() || target.contains("://") {
            continue;
        }
        let found = snapshot.documents.iter().filter(|item| {
            let path = item.id.as_str();
            path == bare
                || path
                    .strip_suffix(bare)
                    .is_some_and(|root| root.ends_with('/'))
        });
        let near = |id: &FileId| {
            let pairs = id.as_str().bytes().zip(from.as_str().bytes());
            pairs.take_while(|(a, b)| a == b).count()
        };
        documents.extend(found.max_by_key(|item| near(&item.id)).map(|item| &item.id));
    }
    let words: BTreeSet<_> = section
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::trim)
        .collect();
    let mut skills = BTreeSet::new();
    for skill in &snapshot.skills {
        let folder = skill
            .span
            .file
            .as_str()
            .strip_suffix("/SKILL.md")
            .and_then(|path| path.rsplit('/').next());
        let is_named = [
            Some(skill.symbol.as_str()),
            folder,
            Some(slug(skill.id.as_str())),
        ]
        .into_iter()
        .flatten()
        .any(|name| words.contains(name));
        if is_named || documents.contains(&skill.span.file) {
            skills.insert(AnyEntityId::from(skill.id.clone()));
        }
    }
    let documents = documents.into_iter().filter(|id| {
        let document = snapshot.document(id);
        document.is_some_and(|item| item.kind != DocumentKind::SkillMarkdown)
    });
    (skills.into_iter().collect(), documents.cloned().collect())
}

pub(crate) fn mention_links(
    snapshot: &WorkspaceSnapshot,
    index: &crate::view_filter::Index<'_>,
    (skills, documents): (Vec<AnyEntityId>, Vec<FileId>),
) -> Vec<Link> {
    let skills = skills.iter().map(|id| Link::symbol(index, id));
    let documents = documents.iter().map(|id| Link::document(snapshot, id));
    skills.chain(documents).collect()
}

pub(crate) fn body(markdown: &str) -> &str {
    let Some(rest) = markdown.strip_prefix("---") else {
        return markdown;
    };
    let Some((_, rest)) = rest.split_once("\n---") else {
        return markdown;
    };
    rest.split_once('\n')
        .map_or("", |(_, body)| body)
        .trim_start()
}
