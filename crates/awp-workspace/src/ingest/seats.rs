use super::{
    markdown_skill::Markdown,
    read,
    shelf::{Shelf, members, members_of},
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
            .find(|file| !self.kinds.contains_key(&file.id) && read::file_name(&file.id) == name)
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
                    Some("base-tenets" | "proposed-tenets") => name == "tenets",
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
    let entity = folder.documents(DocumentKind::ProjectEntity).next();
    project.entity_file = entity.map(|f| f.id.clone());
    let front = entity
        .and_then(|file| {
            read::yaml_slice(
                file,
                Markdown::split(&file.content).front?,
                &mut shelf.diagnostics,
            )
        })
        .unwrap_or_default();
    let field = |key: &str| read::text(&front, &[key]).map(str::to_owned);
    project.description = field("description").unwrap_or_default();
    project.category = field("project_category");
    project.status = field("status");
    let overview = folder
        .documents(DocumentKind::Overview)
        .find(|f| read::file_name(&f.id) == "overview.md");
    project.overview_file = overview.map(|f| f.id.clone());
    let extra = overview
        .and_then(|file| {
            read::yaml_slice(
                file,
                Markdown::split(&file.content).front?,
                &mut shelf.diagnostics,
            )
        })
        .unwrap_or_default();
    let links = |key| {
        let mut values = read::strings(&front, key);
        for value in read::strings(&extra, key) {
            if !values.contains(&value) {
                values.push(value);
            }
        }
        values
    };
    project.depends_on = links("depends_on");
    project.related_to = links("related_to");
    project.repositories = links("repositories");
    project.has_decisions = folder.documents(DocumentKind::Decision).next().is_some();
    project.has_specs = folder
        .documents(DocumentKind::ProjectSpec)
        .chain(folder.documents(DocumentKind::DecisionSpec))
        .next()
        .is_some();
    project.bound_add_ons = members_of(&bindings, "addOn")
        .into_iter()
        .map(Into::into)
        .collect();
    project.name = read::text(&front, &["title"])
        .or_else(|| read::text(&extra, &["title"]))
        .or_else(|| {
            bindings
                .get("project")
                .and_then(|about| read::text(about, &["name"]))
        })
        .unwrap_or(&project.slug)
        .to_owned();
    project.adapter =
        adapter.and_then(|source| Some(summary(source, workflow.get("projectAdapter")?)));
    project.dispatcher = project
        .adapter
        .as_ref()
        .and_then(|adapter| adapter.dispatcher.clone());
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
    if let Some(source) = entity
        .or(overview)
        .or(manifest)
        .or(adapter)
        .or(folder.files.first().copied())
    {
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
    let bot = profile
        .get("adapters")
        .and_then(Value::as_mapping)
        .into_iter()
        .flatten()
        .filter(|(_, adapter)| adapter.get("desired").and_then(Value::as_bool) != Some(false))
        .map(|(_, adapter)| adapter)
        .find(|value| read::text(value, &["agent_name", "agent_folder"]).is_some());
    let runtime_name = bot.and_then(|value| read::text(value, &["agent_name"]));
    let name = read::text(&profile, &["name", "title"]).unwrap_or(slug);
    if let Some(other) = runtime_name.filter(|other| *other != name) {
        let detail = format!(
            "Adviser {slug} is named {name:?} in the profile and {other:?} in the bot adapter."
        );
        diagnostics.push(read::warning(
            source,
            declared.clone(),
            DiagnosticCode::SyntaxError { detail },
        ));
    }
    Some(Adviser {
        presence: read::text(&profile, &["presence"]).map(Into::into),
        council_seat: profile.get("council_seat").and_then(Value::as_bool),
        runtime_name: runtime_name.map(Into::into),
        bot_id: bot
            .and_then(|value| read::text(value, &["agent_folder"]))
            .map(Into::into),
        marketplace_only: false,
        id: id.clone(),
        slug: slug.to_owned(),
        name: name.into(),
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

fn summary(source: &SourceFile, adapter: &Value) -> ProjectAdapterSummary {
    let interface = adapter.get("interface").unwrap_or(adapter);
    let dispatcher = read::text(interface, &["dispatcher"]).map(|path| {
        if let Some(tail) = path.strip_prefix(".awp/")
            && let Some((root, _)) = source.id.as_str().rsplit_once('/')
        {
            format!("{root}/{tail}")
        } else {
            path.to_owned()
        }
    });
    let markers = match interface.get("markers") {
        Some(Value::Mapping(items)) => items
            .values()
            .filter_map(|v| v.as_str().map(Into::into))
            .collect(),
        _ => read::strings(interface, "markers"),
    };
    let modules = read::items(adapter, "modules")
        .iter()
        .map(|item| {
            let text = |key: &str| read::text(item, &[key]).unwrap_or_default().to_owned();
            AdapterModuleSummary {
                id: text("id"),
                kind: text("kind"),
                label: text("label"),
                enabled: item.get("enabled").and_then(Value::as_bool).unwrap_or(true),
                resource_count: read::items(item, "resources").len(),
            }
        })
        .collect();
    ProjectAdapterSummary {
        entrypoint: read::text(interface, &["entrypoint"]).map(Into::into),
        dispatcher,
        markers,
        modules,
    }
}
