use super::{Document, GUARD_KEY, Index, Visited, record};
use awp_core::*;
use record::Record;
use serde_yaml_ng::Value;
use std::collections::BTreeMap;

pub(super) const PARENTS: &[&str] = &["derives_from", "from"];

pub(super) struct Cited {
    pub id: AnyEntityId,
    file: FileId,
    key: String,
    parents: Vec<String>,
}

#[derive(Default)]
struct Scope {
    imports: BTreeMap<String, FileId>,
    reexports: Vec<FileId>,
    tenets: Vec<Cited>,
}

pub(crate) struct Citations {
    scopes: Index<Scope>,
    modules: BTreeMap<String, FileId>,
}

pub(super) fn slug(citation: &str) -> &str {
    citation.rsplit([':', '#']).next().unwrap_or_default()
}

pub(super) fn is_withdrawn(status: &str) -> bool {
    matches!(
        status,
        "deprecated" | "dismissed" | "rejected" | "retired" | "superseded"
    )
}

pub(super) fn tenet_id(module: &ModuleId, record: &Record<'_>) -> Option<AnyEntityId> {
    let role = record
        .text(&["role", "kind"])
        .or_else(|| Some(record.key.split_once(':')?.0.to_owned()))?;
    let withdrawn = record
        .text(&["status"])
        .is_some_and(|status| status != "deprecated" && is_withdrawn(&status));
    let symbol = slug(record.key);
    match role.as_str() {
        "premise" => PremiseId::from_symbol(module, symbol).ok().map(Into::into),
        "vision" if !withdrawn => VisionId::from_symbol(module, symbol).ok().map(Into::into),
        "principle" if !withdrawn => PrincipleId::from_symbol(module, symbol)
            .ok()
            .map(Into::into),
        _ => None,
    }
}

impl Citations {
    pub(super) fn new(documents: &[Document<'_>]) -> Self {
        let mut scopes: Index<Scope> = BTreeMap::new();
        let mut modules = BTreeMap::new();
        for document in documents {
            let file = &document.source.id;
            let scope = scopes.entry(file.clone()).or_default();
            if let Some(Value::Mapping(imports)) = document.root.get("imports") {
                scope.imports = imports
                    .iter()
                    .filter_map(|(alias, path)| {
                        Some((alias.as_str()?.to_owned(), relative(file, path.as_str()?)?))
                    })
                    .collect();
            }
            scope.reexports = document
                .root
                .get("reexports")
                .map(record::strings)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|alias| scope.imports.get(alias).cloned())
                .collect();
            scope.tenets = document
                .records("tenets", GUARD_KEY)
                .iter()
                .filter_map(|record| {
                    Some(Cited {
                        id: tenet_id(&document.module, record)?,
                        file: file.clone(),
                        key: record.key.to_owned(),
                        parents: record.list(PARENTS).into_iter().map(Into::into).collect(),
                    })
                })
                .collect();
            if !scope.tenets.is_empty() || !scope.reexports.is_empty() {
                modules.insert(document.module.to_string(), file.clone());
            }
        }
        let siblings: Vec<_> = scopes
            .keys()
            .filter_map(|file| Some((file.clone(), sibling_tenets(file)?)))
            .filter(|(_, sibling)| scopes.contains_key(sibling))
            .collect();
        for (file, sibling) in siblings {
            let inherited = scopes[&sibling].imports.clone();
            if let Some(scope) = scopes.get_mut(&file) {
                for (alias, target) in inherited {
                    scope.imports.entry(alias).or_insert(target);
                }
                scope.reexports.push(sibling);
            }
        }
        Self { scopes, modules }
    }

    pub(super) fn resolve(&self, file: &FileId, citation: &str) -> Option<&Cited> {
        let (aliases, key) = citation.rsplit_once('#').unwrap_or(("", citation));
        let mut file = file;
        for alias in aliases.split('#').filter(|alias| !alias.is_empty()) {
            file = self
                .scopes
                .get(file)
                .and_then(|scope| scope.imports.get(alias))
                .filter(|target| self.scopes.contains_key(target))
                .or_else(|| self.modules.get(alias))?;
        }
        self.find(file, key, &mut Visited::new())
    }

    pub(crate) fn decision_tenet(&self, file: &FileId, citation: &str) -> Option<AnyEntityId> {
        let (root, tail) = file.as_str().rsplit_once("/decisions/")?;
        let loadout = tail
            .strip_prefix("loadouts/")
            .and_then(|s| s.split_once('/'))
            .map(|(name, _)| format!("{root}/specs/loadouts/{name}"));
        loadout
            .as_deref()
            .and_then(|dir| self.in_directory(dir, citation))
            .or_else(|| self.in_directory(root, citation))
            .or_else(|| self.resolve(file, citation))
            .map(|c| c.id.clone())
    }

    pub(crate) fn workflow_tenet(
        &self,
        file: &FileId,
        root: &Value,
        citation: &str,
    ) -> Option<AnyEntityId> {
        if let Some((alias, key)) = citation.split_once('#')
            && let Some(path) = root
                .get("imports")
                .and_then(|v| v.get(alias))
                .and_then(Value::as_str)
        {
            return self
                .resolve(&relative(file, path)?, key)
                .map(|c| c.id.clone());
        }
        if let Some(cited) = self.resolve(file, citation) {
            return Some(cited.id.clone());
        }
        let mut dir = file.as_str();
        while let Some((parent, _)) = dir.rsplit_once('/') {
            if let Some(cited) = self.in_directory(parent, citation) {
                return Some(cited.id.clone());
            }
            dir = parent;
        }
        let mut matches = self
            .scopes
            .values()
            .flat_map(|scope| &scope.tenets)
            .filter(|t| t.key == citation || slug(&t.key) == citation);
        let first = matches.next()?;
        matches.next().is_none().then(|| first.id.clone())
    }

    fn in_directory(&self, root: &str, citation: &str) -> Option<&Cited> {
        let named = ["tenets", "base-tenets", "proposed-tenets"]
            .into_iter()
            .flat_map(|stem| {
                ["yaml", "yml"].map(move |ext| FileId::new(format!("{root}/{stem}.{ext}")))
            });
        let prefix = format!("{root}/tenets/");
        let mut parts = self
            .scopes
            .range(FileId::new(&prefix)..)
            .map(|(id, _)| id)
            .take_while(|id| id.as_str().starts_with(&prefix))
            .filter(|id| {
                let name = &id.as_str()[prefix.len()..];
                !name.contains('/') && (name.ends_with(".yaml") || name.ends_with(".yml"))
            });
        named
            .filter(|id| self.scopes.contains_key(id))
            .find_map(|id| self.resolve(&id, citation))
            .or_else(|| parts.find_map(|id| self.resolve(id, citation)))
    }

    pub fn premises(&self, file: &FileId, key: &str) -> Vec<PremiseId> {
        let mut premises = Vec::new();
        self.collect(file, key, &mut Visited::new(), &mut premises);
        premises
    }

    fn find(&self, file: &FileId, key: &str, visited: &mut Visited) -> Option<&Cited> {
        if !visited.insert((file.clone(), key.to_owned())) {
            return None;
        }
        let scope = self.scopes.get(file)?;
        scope
            .tenets
            .iter()
            .find(|tenet| {
                tenet.key == key
                    || slug(&tenet.key) == key
                    || key.split_once(':').is_some_and(|(kind, name)| {
                        kind == tenet.id.kind().as_str() && name == slug(&tenet.key)
                    })
            })
            .or_else(|| {
                scope
                    .reexports
                    .iter()
                    .find_map(|target| self.find(target, key, visited))
            })
    }

    fn collect(
        &self,
        file: &FileId,
        citation: &str,
        visited: &mut Visited,
        premises: &mut Vec<PremiseId>,
    ) {
        let Some(tenet) = self.resolve(file, citation) else {
            return;
        };
        if !visited.insert((tenet.file.clone(), tenet.key.clone())) {
            return;
        }
        if let AnyEntityId::Premise(id) = &tenet.id {
            premises.push(id.clone());
        }
        for parent in &tenet.parents {
            self.collect(&tenet.file, parent, visited, premises);
        }
    }
}

fn sibling_tenets(file: &FileId) -> Option<FileId> {
    let (directory, name) = file.as_str().rsplit_once('/')?;
    let (stem, extension) = name.rsplit_once('.')?;
    if !matches!(
        stem,
        "guards" | "software-patches" | "proposed-tenets" | "base-tenets"
    ) {
        return None;
    }
    Some(FileId::new(format!("{directory}/tenets.{extension}")))
}

fn relative(file: &FileId, target: &str) -> Option<FileId> {
    let mut parts: Vec<&str> = file.as_str().split('/').collect();
    parts.pop();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    FileId::try_from(parts.join("/")).ok()
}
