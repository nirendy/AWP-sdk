use super::read;
use crate::position::span;
use awp_core::*;
use serde_yaml_ng::Value;
use std::ops::Range;

pub(super) struct Markdown<'a> {
    pub front: Option<Range<usize>>,
    pub body: &'a str,
}

impl<'a> Markdown<'a> {
    pub fn split(content: &'a str) -> Self {
        let whole = Self {
            front: None,
            body: content.trim(),
        };
        let mut lines = content.split_inclusive('\n');
        let is_fence = |line: &str| line.trim_end() == "---";
        let Some(open) = lines
            .next()
            .filter(|line| is_fence(line.trim_start_matches('\u{feff}')))
        else {
            return whole;
        };
        let start = open.len();
        let mut end = start;
        for line in lines {
            if is_fence(line) {
                return Self {
                    front: Some(start..end),
                    body: content[end + line.len()..].trim(),
                };
            }
            end += line.len();
        }
        whole
    }

    pub fn heading(&self) -> Option<&'a str> {
        self.body
            .lines()
            .find_map(|line| line.strip_prefix("# "))
            .map(str::trim)
            .filter(|title| !title.is_empty())
    }
}

pub(super) fn module(scope: &Scope) -> Option<ModuleId> {
    let (id, group) = match scope {
        Scope::Adviser(id) => (id.as_str(), "advisers"),
        Scope::Loadout(id) => (id.as_str(), "loadouts"),
        _ => return None,
    };
    let (_, slug) = id.rsplit_once(':')?;
    ModuleId::try_from(format!("{}.{group}.{slug}", read::module_of(id))).ok()
}

pub(super) fn read(source: &SourceFile, diagnostics: &mut Vec<Diagnostic>) -> Option<Skill> {
    let module = module(&source.scope)?;
    let markdown = Markdown::split(&source.content);
    let range = markdown.front.clone().unwrap_or_default();
    let front = read::yaml_slice(source, range.clone(), diagnostics);
    let is_readable = front.is_some();
    let front = front.unwrap_or(Value::Null);
    let folder = read::folder_name(&source.id);
    let (id, symbol) = read::text(&front, &["name"])
        .into_iter()
        .chain([folder, "skill"])
        .find_map(|name| Some((SkillId::from_symbol(&module, name).ok()?, name)))?;
    let description = read::text(&front, &["description"]);
    if description.is_none() && is_readable {
        diagnostics.push(read::warning(
            source,
            range,
            DiagnosticCode::SyntaxError {
                detail: format!("{symbol:?} needs a description."),
            },
        ));
    }
    Some(Skill {
        id,
        symbol: symbol.to_owned(),
        module,
        kind: SkillKind::Reference,
        title: markdown.heading().unwrap_or(symbol).to_owned(),
        trigger: read::text(&front, &["trigger"])
            .or(description)
            .unwrap_or_default()
            .to_owned(),
        description: description.map(str::to_owned),
        goal: None,
        use_principles: Vec::new(),
        use_bundles: Vec::new(),
        drop_principles: Vec::new(),
        outcomes: Vec::new(),
        phases: Vec::new(),
        routes: Vec::new(),
        escalations: Vec::new(),
        attachments: Vec::new(),
        notes: Vec::new(),
        body: (!markdown.body.is_empty()).then(|| markdown.body.to_owned()),
        span: span(source, 0..source.content.len()),
    })
}
