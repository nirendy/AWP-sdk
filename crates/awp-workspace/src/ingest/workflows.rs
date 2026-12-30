use super::{markdown_skill::Markdown, read};
use crate::position::span;
use awp_core::*;

pub(super) fn workflows(
    doc: &RuleDocument,
    source: &SourceFile,
    owner: ModuleId,
    snapshot: &WorkspaceSnapshot,
    citations: &crate::vault::Citations,
) -> Vec<Workflow> {
    if source.id.as_str().ends_with(".yaml") || source.id.as_str().ends_with(".yml") {
        return super::yaml_workflows::parse(doc, source, owner, snapshot, citations);
    }
    graph(doc, source, owner, snapshot).into_iter().collect()
}

fn graph(
    doc: &RuleDocument,
    source: &SourceFile,
    owner: ModuleId,
    snapshot: &WorkspaceSnapshot,
) -> Option<Workflow> {
    let name = read::file_name(&source.id);
    let symbol = name.rsplit_once('.')?.0;
    let folder = doc
        .relative_path
        .rsplit_once('/')
        .map_or("", |(parent, _)| parent);
    let module = ModuleId::try_from(format!("{owner}.{}", kebab_slug(folder))).ok()?;
    let mut flow = Workflow {
        group: None,
        kind: None,
        backing_doc: None,
        id: WorkflowId::from_symbol(&module, symbol).ok()?,
        symbol: symbol.into(),
        module,
        title: doc.title.clone(),
        goal: None,
        steps: vec![],
        principles: vec![],
        premises: vec![],
        span: span(source, 0..source.content.len()),
        triggers: vec![],
        loadout: None,
        edges: vec![],
    };
    match doc.kind {
        DocumentKind::WorkflowDoc if name.ends_with(".md") => markdown(source, &mut flow),
        DocumentKind::WorkflowGraphSource => {
            let tokens = tokenize(&source.content);
            let nodes = array(&tokens, "nodes")?;
            let header = &tokens[..tokens
                .iter()
                .position(|t| t.raw == "nodes" || t.literal() == Some("nodes"))?];
            let header = &header[header
                .iter()
                .rposition(|t| t.raw == "{")
                .map_or(0, |i| i + 1)..];
            if let Some(name) = text(header, "name") {
                flow.title = name.into();
            }
            flow.loadout =
                text(header, "loadoutId").and_then(|id| LoadoutId::from_symbol(&owner, id).ok());
            flow.triggers = array(header, "triggers")
                .unwrap_or_default()
                .iter()
                .filter_map(|t| t.literal().map(Into::into))
                .collect();
            let edges = array(&tokens, "edges")?;
            for raw in entries(nodes) {
                let Some(node) = node_object(raw, &tokens) else {
                    continue;
                };
                let Some(title) = text(node, "name").or_else(|| text(node, "title")) else {
                    continue;
                };
                let id = text(node, "id")
                    .or_else(|| text(node, "directory")?.rsplit('/').next())
                    .unwrap_or(title);
                let loadout =
                    text(node, "loadoutId").and_then(|id| LoadoutId::from_symbol(&owner, id).ok());
                let skill_ref = text(node, "skillId");
                let skill = skill_ref.and_then(|id| {
                    let slug = id.strip_prefix("skill:").unwrap_or(id);
                    let mut matches = snapshot.skills.iter().filter(|s| {
                        let bound = loadout.as_ref().is_none_or(|id| {
                            snapshot
                                .loadouts
                                .iter()
                                .any(|l| &l.id == id && l.skills.contains(&s.id))
                        });
                        bound
                            && read::source_of(&s.module) == owner.as_str()
                            && (s.symbol == slug
                                || read::folder_name(&s.span.file) == slug
                                || s.id.as_str() == id)
                    });
                    let first = matches.next()?;
                    matches.next().is_none().then(|| first.id.clone())
                });
                let entry = field(node, "entry").is_some_and(|field| field[0].raw == "true");
                let triggers: Vec<_> = array(node, "triggers")
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|t| t.literal().map(str::to_owned))
                    .collect();
                if entry {
                    flow.triggers.extend(triggers.iter().cloned());
                }
                flow.steps.push(WorkflowStep {
                    note: None,
                    tenets: vec![],
                    order: flow.steps.len() + 1,
                    symbol: id.into(),
                    title: title.into(),
                    overlay: if skill.is_none() {
                        skill_ref.and_then(|id| external(snapshot, &owner, id))
                    } else {
                        None
                    },
                    skill,
                    skill_ref: skill_ref.map(Into::into),
                    loadout,
                    entry,
                    triggers,
                    manual_gate: false,
                    next: vec![],
                    span: span(source, node.first()?.start..node.last()?.end()),
                });
            }
            flow.edges = entries(edges).filter_map(edge).collect();
        }
        _ => return None,
    }
    if flow.steps.is_empty() {
        return None;
    }
    for edge in &flow.edges {
        if !matches!(edge.kind.as_str(), "loop-back" | "retry")
            && let Some(step) = flow.steps.iter_mut().find(|s| s.symbol == edge.from)
        {
            step.next.push(edge.to.clone());
        }
    }
    Some(flow)
}

fn external(snapshot: &WorkspaceSnapshot, owner: &ModuleId, id: &str) -> Option<OverlayId> {
    let slug = id.strip_prefix("skill:").unwrap_or(id);
    let candidates = snapshot
        .overlays
        .iter()
        .filter(|overlay| {
            let target = overlay.target.as_str();
            overlay.symbol == slug
                || target == id
                || target.rsplit(':').next() == Some(slug)
                || snapshot.catalog_add_ons.iter().any(|asset| {
                    asset.kind == AddOnKind::Skill
                        && asset.span == overlay.span
                        && (asset.id == id || asset.install_name == slug || asset.name == slug)
                })
        })
        .collect();
    let matches = read::narrow(candidates, |overlay| &overlay.module == owner);
    let [overlay] = matches.as_slice() else {
        return None;
    };
    Some(overlay.id.clone())
}

fn markdown(source: &SourceFile, flow: &mut Workflow) {
    let body = Markdown::split(&source.content).body;
    let mut offset = source.content.trim_end().len() - body.len();
    let mut fence = None;
    for raw in body.split_inclusive('\n') {
        let start = offset;
        offset += raw.len();
        let line = raw.trim_end();
        let marker = ["```", "~~~"]
            .into_iter()
            .find(|m| line.trim_start().starts_with(m));
        if let Some(marker) = marker {
            if fence.is_none() {
                fence = Some(marker);
            } else if fence == Some(marker) {
                fence = None;
            }
            continue;
        }
        let Some(title) = line
            .strip_prefix("## ")
            .map(str::trim)
            .filter(|s| !s.is_empty() && fence.is_none())
        else {
            continue;
        };
        let order = flow.steps.len() + 1;
        let symbol = format!("{order}-{}", kebab_slug(title));
        if let Some(prev) = flow.steps.last() {
            flow.edges.push(WorkflowEdge {
                from: prev.symbol.clone(),
                to: symbol.clone(),
                kind: "next".into(),
                label: None,
            });
        }
        flow.steps.push(WorkflowStep {
            note: None,
            tenets: vec![],
            order,
            symbol,
            title: title.into(),
            entry: order == 1,
            loadout: None,
            triggers: vec![],
            skill: None,
            overlay: None,
            skill_ref: None,
            manual_gate: false,
            next: vec![],
            span: span(source, start..start + line.len()),
        });
    }
}

#[derive(Clone, Copy)]
struct Token<'a> {
    raw: &'a str,
    start: usize,
}
impl<'a> Token<'a> {
    fn end(self) -> usize {
        self.start + self.raw.len()
    }
    fn literal(self) -> Option<&'a str> {
        let quote = self.raw.chars().next()?;
        if !matches!(quote, '"' | '\'' | '`') {
            return None;
        }
        self.raw.strip_prefix(quote)?.strip_suffix(quote)
    }
}

fn tokenize(source: &str) -> Vec<Token<'_>> {
    let mut result = Vec::new();
    let mut chars = source.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if c.is_whitespace() {
            continue;
        }
        if c == '/' && chars.next_if(|(_, c)| *c == '/').is_some() {
            chars.by_ref().find(|(_, c)| *c == '\n');
            continue;
        }
        if c == '/' && chars.next_if(|(_, c)| *c == '*').is_some() {
            while let Some((_, c)) = chars.next() {
                if c == '*' && chars.next_if(|(_, c)| *c == '/').is_some() {
                    break;
                }
            }
            continue;
        }
        if matches!(c, '"' | '\'' | '`') {
            while let Some((_, letter)) = chars.next() {
                if letter == c {
                    break;
                }
                if letter == '\\' {
                    chars.next();
                }
            }
        } else if c.is_alphanumeric() || c == '_' {
            while chars
                .next_if(|(_, c)| c.is_alphanumeric() || *c == '_')
                .is_some()
            {}
        }
        let end = chars.peek().map_or(source.len(), |(i, _)| *i);
        result.push(Token {
            raw: &source[start..end],
            start,
        });
    }
    result
}

type Tokens<'a> = &'a [Token<'a>];

fn field<'a>(tokens: Tokens<'a>, name: &str) -> Option<Tokens<'a>> {
    let index = tokens
        .windows(3)
        .position(|w| w[0].literal().unwrap_or(w[0].raw) == name && w[1].raw == ":")?;
    Some(&tokens[index + 2..])
}

fn text<'a>(tokens: Tokens<'a>, name: &str) -> Option<&'a str> {
    field(tokens, name)?.first()?.literal()
}

fn delimited<'a>(tokens: Tokens<'a>, open: &str, close: &str) -> Option<Tokens<'a>> {
    if tokens.first()?.raw != open {
        return None;
    }
    let mut depth = 0;
    for (i, t) in tokens.iter().enumerate() {
        if t.raw == open {
            depth += 1;
        }
        if t.raw == close {
            depth -= 1;
            if depth == 0 {
                return Some(&tokens[1..i]);
            }
        }
    }
    None
}

fn array<'a>(tokens: Tokens<'a>, key: &str) -> Option<Tokens<'a>> {
    let rest = field(tokens, key)?;
    let start = usize::from(rest.first()?.raw == "(");
    delimited(&rest[start..], "[", "]")
}

fn entries(tokens: Tokens<'_>) -> impl Iterator<Item = Tokens<'_>> {
    let mut depth = 0;
    tokens
        .split(move |t| {
            match t.raw {
                "[" | "{" | "(" => depth += 1,
                "]" | "}" | ")" => depth -= 1,
                _ => {}
            }
            depth == 0 && t.raw == ","
        })
        .filter(|entry| !entry.is_empty())
}

fn node_object<'a>(raw: Tokens<'a>, all: Tokens<'a>) -> Option<Tokens<'a>> {
    let object = if let [name] = raw {
        let start = all
            .windows(2)
            .position(|w| w[0].raw == "const" && w[1].raw == name.raw)?;
        let declaration = &all[start + 2..];
        let equal = declaration.iter().take(4).position(|t| t.raw == "=")?;
        &declaration[equal + 1..]
    } else {
        raw
    };
    let start = object.iter().position(|t| t.raw == "{")?;
    delimited(&object[start..], "{", "}")
}

fn edge(raw: Tokens<'_>) -> Option<WorkflowEdge> {
    let (from, to, kind, label) = if raw.first()?.raw == "edge" {
        let args = delimited(&raw[1..], "(", ")")?;
        let mut args = entries(args).map(|part| part.first()?.literal());
        (
            args.next()??,
            args.next()??,
            args.next().flatten(),
            args.next().flatten(),
        )
    } else {
        (
            text(raw, "from")?,
            text(raw, "to")?,
            text(raw, "kind"),
            text(raw, "label"),
        )
    };
    Some(WorkflowEdge {
        from: from.into(),
        to: to.into(),
        kind: kind.unwrap_or("next").into(),
        label: label.map(Into::into),
    })
}
