use super::{
    read,
    shelf::{Shelf, members},
};
use crate::{
    layout::{PROFILE, PROJECT_MANIFEST, PROJECT_WORKFLOW, SEAT_WORKFLOWS},
    position::span,
};
use awp_core::*;
use serde_yaml_ng::Value;
use std::collections::BTreeMap;

pub(super) struct Folder<'a> {
    files: Vec<&'a SourceFile>,
    kinds: &'a BTreeMap<FileId, DocumentKind>,
}

impl<'a> Folder<'a> {
    pub fn new(files: Vec<&'a SourceFile>, kinds: &'a BTreeMap<FileId, DocumentKind>) -> Self {
        Self { files, kinds }
    }

    fn named(&self, name: &str) -> Option<&'a SourceFile> {
        self.files
            .iter()
            .copied()
            .find(|file| read::file_name(&file.id) == name)
    }

    fn documents(&self, kind: DocumentKind) -> impl Iterator<Item = &'a SourceFile> {
        self.files
            .iter()
            .copied()
            .filter(move |file| self.kinds.get(&file.id) == Some(&kind))
    }

    fn has_records(&self, name: &str) -> bool {
        self.files.iter().any(|file| {
            !self.kinds.contains_key(&file.id)
                && match read::file_name(&file.id).split('.').next() {
                    Some(stem @ ("tenets" | "glossary" | "guards")) => stem == name,
                    _ => read::folder_name(&file.id) == name,
                }
        })
    }
}

fn anchor(source: &SourceFile, texts: &[&str]) -> Span {
    let range = texts
        .iter()
        .find_map(|text| read::quoted(&source.content, 0, text));
    span(source, range.unwrap_or_default())
}

pub(super) fn project(project: &mut Project, folder: &Folder<'_>, shelf: &mut Shelf<'_>) {
    let manifest = folder.named(PROJECT_MANIFEST);
    let adapter = folder.named(PROJECT_WORKFLOW);
    let bindings = manifest
        .and_then(|source| read::json(source, &mut shelf.diagnostics))
        .unwrap_or(Value::Null);
    let workflow = adapter
        .and_then(|source| read::json(source, &mut shelf.diagnostics))
        .unwrap_or(Value::Null);
    project.name = bindings
        .get("project")
        .and_then(|about| read::text(about, &["name"]))
        .unwrap_or(&project.slug)
        .to_owned();
    project.dispatcher = workflow
        .get("projectAdapter")
        .and_then(|adapter| adapter.get("interface"))
        .and_then(|interface| read::text(interface, &["dispatcher"]))
        .map(str::to_owned);
    project.bound_profiles = read::strings(&bindings, "profiles");
    let module = read::module_of(project.id.as_str());
    project.bound_loadouts = manifest
        .map(|source| shelf.bind(source, &module, 0, &members(&bindings)))
        .unwrap_or_default();
    project.workflow_files = folder
        .documents(DocumentKind::WorkflowDoc)
        .map(|file| file.id.clone())
        .collect();
    project.has_tenets = folder.has_records("tenets");
    project.has_glossary = folder.has_records("glossary");
    project.has_guards = folder.has_records("guards");
    project.has_budgets = folder.documents(DocumentKind::Budget).next().is_some();
    if let Some(source) = manifest.or(adapter).or(folder.files.first().copied()) {
        project.span = anchor(source, &[&project.name, &project.slug]);
    }
}

pub(super) fn adviser(
    id: &AdviserId,
    folder: &Folder<'_>,
    skills: Vec<SkillId>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Adviser> {
    let source = folder.named(PROFILE)?;
    let profile = read::yaml(source, diagnostics).unwrap_or(Value::Null);
    let workflows = folder
        .named(SEAT_WORKFLOWS)
        .and_then(|source| read::yaml(source, diagnostics))
        .unwrap_or(Value::Null);
    let text = |keys: &[&str]| read::text(&profile, keys).unwrap_or_default().to_owned();
    let slug = read::text(&profile, &["slug"]).unwrap_or(read::folder_name(&source.id));
    let adapters = profile
        .get("adapters")
        .and_then(Value::as_mapping)
        .into_iter()
        .flatten()
        .filter(|(_, adapter)| adapter.get("desired").and_then(Value::as_bool) != Some(false))
        .filter_map(|(name, _)| Some(name.as_str()?.to_owned()))
        .collect();
    let declared = source
        .content
        .find(slug)
        .map_or(0..0, |start| start..start + slug.len());
    Some(Adviser {
        id: id.clone(),
        slug: slug.to_owned(),
        name: read::text(&profile, &["name", "title"])
            .unwrap_or(slug)
            .to_owned(),
        description: text(&["description"]),
        remit: text(&["remit"]),
        scope: Scope::Adviser(id.clone()),
        soul_file: folder
            .documents(DocumentKind::Soul)
            .next()
            .map(|file| file.id.clone()),
        loadouts: Vec::new(),
        skills,
        workflows: read::string_list(workflows.get("workflows").unwrap_or(&workflows)),
        watches: read::strings(&profile, "watches"),
        adapters,
        span: span(source, declared),
    })
}
