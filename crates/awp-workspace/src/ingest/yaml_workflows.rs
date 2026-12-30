use super::{
    read::{file_name, items, strings, text},
    source_module,
};
use crate::{position::span, vault::Citations};
use awp_core::*;
use serde_yaml_ng::Value;
use std::collections::{BTreeMap, BTreeSet};

const EXCLUSIONS: &str = "not-workflows.yaml";

pub(super) fn exclude(
    docs: &mut [RuleDocument],
    files: &BTreeMap<&FileId, &SourceFile>,
    sources: &[RemoteSourceStatus],
) {
    let mut places: BTreeMap<&str, Vec<&FileId>> = BTreeMap::new();
    for doc in docs.iter() {
        places.entry(&doc.relative_path).or_default().push(&doc.id);
    }
    let excluded: BTreeSet<FileId> = docs
        .iter()
        .filter(|doc| {
            doc.kind == DocumentKind::WorkflowDoc
                && files[&doc.id].scope == Scope::Global
                && file_name(&doc.id) == EXCLUSIONS
        })
        .filter_map(|doc| {
            let paths: Vec<String> = serde_yaml_ng::from_str(&files[&doc.id].content).ok()?;
            Some((source_module(sources, &doc.id), paths))
        })
        .flat_map(|(owner, paths)| paths.into_iter().map(move |path| (owner.clone(), path)))
        .filter_map(|(owner, path)| {
            let found = places.get(path.as_str())?;
            let mut own = found.iter();
            let own = own.find(|id| source_module(sources, id) == owner);
            own.or(match &found[..] {
                [only] => Some(only),
                _ => None,
            })
            .map(|id| (*id).clone())
        })
        .collect();
    for doc in docs {
        if doc.kind == DocumentKind::WorkflowDoc
            && file_name(&doc.id) != EXCLUSIONS
            && excluded.contains(&doc.id)
        {
            doc.kind = if file_name(&doc.id) == "README.md" {
                DocumentKind::Overview
            } else {
                DocumentKind::ProjectSpec
            };
        }
    }
}

pub(super) fn parse(
    doc: &RuleDocument,
    source: &SourceFile,
    owner: ModuleId,
    snapshot: &WorkspaceSnapshot,
    citations: &Citations,
) -> Vec<Workflow> {
    let name = file_name(&doc.id);
    if name == EXCLUSIONS {
        return vec![];
    }
    let Ok(root) = serde_yaml_ng::from_str::<Value>(&source.content) else {
        return vec![];
    };
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let catalog = root.get("workflows").is_some();
    let entries = if catalog {
        items(&root, "workflows")
    } else if root["steps"].is_sequence() || root["tracks"].is_mapping() {
        std::slice::from_ref(&root)
    } else {
        return vec![];
    };
    let slug = if catalog {
        let path = doc.relative_path.rsplit_once('.');
        let path = path.map_or(doc.relative_path.as_str(), |(path, _)| path);
        let parts = path.split('/').map(kebab_slug);
        let parts: Vec<_> = parts.filter(|part| !part.is_empty()).collect();
        parts.join(".")
    } else {
        kebab_slug(&doc.relative_path)
    };
    let Some(module) = unclaimed(&format!("{owner}.{slug}"), &doc.id, snapshot) else {
        return vec![];
    };
    entries
        .iter()
        .filter_map(|entry| {
            let symbol = text(entry, &["id"]).or_else(|| {
                if catalog {
                    text(entry, &["name"])
                } else {
                    Some(stem)
                }
            })?;
            let mut triggers = strings(entry, "triggers");
            triggers.extend(strings(entry, "when"));
            triggers.extend(strings(entry, "owner"));
            let mut flow = Workflow {
                id: WorkflowId::from_symbol(&module, symbol).ok()?,
                module: module.clone(),
                symbol: symbol.into(),
                title: text(entry, &["name", "title"])
                    .unwrap_or(if catalog { symbol } else { &doc.title })
                    .into(),
                group: text(entry, &["group"])
                    .or_else(|| text(&root, &["group"]))
                    .map(Into::into),
                kind: text(entry, &["kind"]).map(Into::into),
                goal: text(entry, &["when", "goal"]).map(Into::into),
                backing_doc: text(entry, &["page"])
                    .and_then(|page| backing(snapshot, &owner, page)),
                steps: vec![],
                premises: vec![],
                principles: vec![],
                edges: vec![],
                triggers,
                loadout: None,
                span: span(source, 0..source.content.len()),
            };
            let mut tree = Tree {
                flow: &mut flow,
                root: &root,
                citations,
                links: vec![],
            };
            tree.tenets(entry);
            if let Some(tracks) = entry["tracks"].as_mapping() {
                let root = text(entry, &["root"]).or_else(|| tracks.keys().next()?.as_str());
                for (key, track) in tracks {
                    if let Some(key) = key.as_str() {
                        tree.node(track, Some(key), None, root == Some(key));
                    }
                }
                tree.links(entry, root.unwrap_or_default());
            } else {
                tree.children(entry, None);
            }
            tree.finish();
            Some(flow)
        })
        .collect()
}

fn unclaimed(name: &str, file: &FileId, snapshot: &WorkspaceSnapshot) -> Option<ModuleId> {
    let taken: BTreeSet<_> = snapshot
        .workflows
        .iter()
        .filter(|flow| flow.span.file != *file)
        .map(|flow| flow.module.as_str())
        .collect();
    let name = std::iter::once(name.to_owned())
        .chain((2..).map(|serial| format!("{name}-{serial}")))
        .find(|name| !taken.contains(name.as_str()))?;
    ModuleId::try_from(name).ok()
}

fn backing(snapshot: &WorkspaceSnapshot, owner: &ModuleId, page: &str) -> Option<FileId> {
    let path = page.trim_start_matches("./");
    let suffix = format!("/{path}");
    let (own, other): (Vec<_>, Vec<_>) = snapshot
        .documents
        .iter()
        .filter(|d| d.relative_path == path || d.relative_path.ends_with(&suffix))
        .partition(|d| source_module(&snapshot.remote_sources, &d.id) == *owner);
    let own = own.into_iter().min_by_key(|d| d.relative_path != path);
    let found = own.or(match other[..] {
        [only] => Some(only),
        _ => None,
    });
    found.map(|d| d.id.clone())
}

struct Tree<'a> {
    flow: &'a mut Workflow,
    root: &'a Value,
    citations: &'a Citations,
    links: Vec<WorkflowEdge>,
}

impl Tree<'_> {
    fn tenets(&mut self, node: &Value) -> Vec<AnyEntityId> {
        let mut ids = vec![];
        for key in strings(node, "tenets") {
            let Some(id) = self
                .citations
                .workflow_tenet(&self.flow.span.file, self.root, &key)
            else {
                continue;
            };
            match &id {
                AnyEntityId::Premise(p) if !self.flow.premises.contains(p) => {
                    self.flow.premises.push(p.clone())
                }
                AnyEntityId::Principle(p) if !self.flow.principles.contains(p) => {
                    self.flow.principles.push(p.clone())
                }
                _ => {}
            }
            ids.push(id);
        }
        ids
    }

    fn node(
        &mut self,
        node: &Value,
        key: Option<&str>,
        previous: Option<String>,
        entry: bool,
    ) -> Option<String> {
        let title = text(node, &["name", "title", "step", "phase", "label", "id"])
            .or(node.as_str())
            .or(key)?;
        let order = self.flow.steps.len() + 1;
        let symbol = key
            .or_else(|| text(node, &["id"]))
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{order}-{}", kebab_slug(title)));
        let mut triggers = strings(node, "owner");
        triggers.extend(strings(node, "only_if"));
        triggers.extend(strings(node, "triggers"));
        let tenets = self.tenets(node);
        self.flow.steps.push(WorkflowStep {
            symbol: symbol.clone(),
            order,
            title: title.into(),
            entry,
            triggers,
            tenets,
            manual_gate: node["you"].as_bool() == Some(true),
            note: text(node, &["from", "note"]).map(Into::into),
            loadout: None,
            skill: None,
            skill_ref: None,
            overlay: None,
            next: vec![],
            span: self.flow.span.clone(),
        });
        if let Some(from) = previous {
            self.links.push(WorkflowEdge {
                from,
                to: symbol.clone(),
                kind: "next".into(),
                label: None,
            });
        }
        self.links(node, &symbol);
        self.children(node, Some(symbol))
    }

    fn children(&mut self, node: &Value, mut last: Option<String>) -> Option<String> {
        let choose = self.flow.kind.as_deref() == Some("choose");
        for field in ["phases", "steps"] {
            let children = &node[field];
            let sequence = items(node, field).iter().map(|n| (None, n));
            let mapping = children
                .as_mapping()
                .into_iter()
                .flatten()
                .map(|(k, v)| (k.as_str(), v));
            for (key, child) in sequence.chain(mapping) {
                let previous = if choose { None } else { last.clone() };
                if let Some(end) = self.node(child, key, previous, last.is_none() || choose) {
                    last = Some(end);
                }
            }
        }
        last
    }

    fn links(&mut self, node: &Value, default: &str) {
        if let Some(links) = node["links"].as_mapping() {
            for (source, targets) in links {
                let Some(from) = source.as_str() else {
                    continue;
                };
                for to in super::read::string_list(targets) {
                    self.links.push(WorkflowEdge {
                        from: from.into(),
                        to,
                        kind: "branch".into(),
                        label: None,
                    });
                }
            }
        }
        for link in items(node, "links") {
            let Some(to) = link
                .as_str()
                .or_else(|| text(link, &["to", "target", "track"]))
            else {
                continue;
            };
            self.links.push(WorkflowEdge {
                from: text(link, &["from", "source"]).unwrap_or(default).into(),
                to: to.into(),
                kind: "branch".into(),
                label: text(link, &["label", "when", "only_if"]).map(Into::into),
            });
        }
    }

    fn finish(self) {
        let indices: BTreeMap<_, _> = self
            .flow
            .steps
            .iter()
            .enumerate()
            .map(|(i, s)| (s.symbol.clone(), i))
            .collect();
        for edge in self.links {
            if let Some(&from) = indices.get(&edge.from)
                && indices.contains_key(&edge.to)
            {
                self.flow.steps[from].next.push(edge.to.clone());
                self.flow.edges.push(edge);
            }
        }
    }
}
