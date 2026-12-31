mod add_ons;
mod budgets;
mod catalog;
mod decisions;
mod document;
mod loadouts;
mod markdown_skill;
mod patches;
mod policies;
mod read;
mod seats;
mod shelf;
mod workflows;
mod yaml_workflows;

use crate::{
    layout::{PROFILE, SEAT_WORKFLOWS},
    load::{is_compiled, is_imported},
    safe_path::SKILL,
};
use awp_core::*;
use catalog::Catalog;
use loadouts::Composer;
pub(crate) use markdown_skill::Markdown;
pub(crate) use policies::{INVALID_RULE_ID, is_policy};
pub(crate) use read::{confidence, yaml};
use seats::Folder;
use shelf::Shelf;
use std::{collections::BTreeMap, mem::take};

pub(crate) fn holds_records(source: &SourceFile) -> bool {
    let name = read::file_name(&source.id);
    is_imported(&source.id)
        && !is_policy(source.id.as_str())
        && !crate::layout::is_loadout_manifest(source.id.as_str())
        && !name.ends_with(".json")
        && !(matches!(source.scope, Scope::Adviser(_)) && [PROFILE, SEAT_WORKFLOWS].contains(&name))
}

pub(crate) fn import(seed: &mut WorkspaceSnapshot, citations: &crate::vault::Citations) {
    policies::import(seed);
    let files: BTreeMap<_, _> = seed.files.iter().map(|file| (&file.id, file)).collect();
    let mut scopes: BTreeMap<&Scope, Vec<&SourceFile>> = BTreeMap::new();
    for file in files.values() {
        scopes.entry(&file.scope).or_default().push(file);
    }
    let mut diagnostics = Vec::new();

    seed.documents.retain(|item| files.contains_key(&item.id));
    seed.documents.sort_by(|a, b| a.id.cmp(&b.id));
    yaml_workflows::exclude(&mut seed.documents, &files, &seed.remote_sources);
    let mut skills: BTreeMap<&Scope, Vec<SkillId>> = BTreeMap::new();
    for document in &mut seed.documents {
        let source = files[&document.id];
        document::describe(document, source, &mut diagnostics);
        if document.kind == DocumentKind::SkillMarkdown
            && let Some(skill) = markdown_skill::read(source, &mut diagnostics)
        {
            let shared = skills.entry(&source.scope).or_default();
            if !shared.contains(&skill.id) {
                shared.push(skill.id.clone());
            }
            seed.skills.push(skill);
        }
    }
    let kinds: BTreeMap<_, _> = seed
        .documents
        .iter()
        .map(|document| (document.id.clone(), document.kind))
        .collect();

    decisions::import(
        &seed.documents,
        &files,
        citations,
        &mut seed.decisions,
        &mut seed.references,
        &mut diagnostics,
    );
    let manifests = files
        .iter()
        .filter(|(id, _)| kinds.get(**id) == Some(&DocumentKind::CatalogManifest))
        .map(|(_, file)| *file);
    let module = |file: &SourceFile| source_module(&seed.remote_sources, &file.id);
    let catalog = Catalog::read(manifests, module, &mut diagnostics);
    let mut manifests = BTreeMap::new();
    for loadout in &mut seed.loadouts {
        let scope = Scope::Loadout(loadout.id.clone());
        loadout.skills = skills.remove(&scope).unwrap_or_default();
        loadout.nested_loadouts.clear();
        loadout.add_ons.clear();
        loadout.policies.clear();
        loadout.use_principles.clear();
        loadout.use_bundles.clear();
        loadout.exclude.clear();
        loadout.inherited.clear();
        loadout.extends = None;
        let files = scopes.get(&scope).map_or(&[][..], Vec::as_slice);
        let manifest = loadouts::manifest(files);
        if let Some(first) = manifest.or(files.first().copied()) {
            loadout.span = crate::position::span(first, 0..0);
        }
        if let Some(manifest) = manifest {
            manifests.insert(loadout.id.clone(), manifest);
        }
    }
    let composed = Composer {
        catalog: &catalog,
        policies: &seed.policies,
        manifests: &manifests,
        skills: &seed.skills,
    }
    .compose(&mut seed.loadouts);
    seed.references.extend(composed.references);
    diagnostics.extend(composed.diagnostics);
    seed.catalog_add_ons = catalog.assets(&seed.loadouts, &mut diagnostics);
    seed.overlays
        .extend(seed.catalog_add_ons.iter().filter_map(|asset| {
            add_ons::overlay(asset, module(files[&asset.span.file]), &seed.skills)
        }));
    for doc in &seed.documents {
        let source = files[&doc.id];
        match doc.kind {
            DocumentKind::PatchSeries => {
                seed.patch_series
                    .extend(patches::series(source, &files, &seed.catalog_add_ons))
            }
            DocumentKind::PatchDiff if matches!(source.scope, Scope::Global) => {
                patches::runtime(&mut seed.patch_series, &doc.id)
            }
            DocumentKind::WorkflowDoc | DocumentKind::WorkflowGraphSource => {
                let flow = workflows::workflows(doc, source, module(source), seed, citations);
                seed.workflows.extend(flow);
            }
            DocumentKind::Budget => seed.budgets.push(budgets::registry(source)),
            DocumentKind::AddOnContract
            | DocumentKind::AddOnInteractions
            | DocumentKind::SkillCoverage => {
                let Some(root) = read::json(source, &mut diagnostics) else {
                    continue;
                };
                match doc.kind {
                    DocumentKind::AddOnContract => seed
                        .add_on_contracts
                        .extend(patches::contracts(source, &root)),
                    DocumentKind::AddOnInteractions => seed
                        .add_on_interactions
                        .extend(patches::interactions(source, &root)),
                    _ => match serde_yaml_ng::from_value::<SkillCoverageRecord>(root) {
                        Ok(coverage) => seed.skill_coverage.push(SkillCoverageRecord {
                            file: Some(doc.id.clone()),
                            ..coverage
                        }),
                        Err(error) => diagnostics.push(read::warning(
                            source,
                            0..0,
                            DiagnosticCode::SyntaxError {
                                detail: error.to_string(),
                            },
                        )),
                    },
                }
            }
            _ => {}
        }
    }
    let mut shelf = Shelf::new(&seed.loadouts);

    for project in &mut seed.projects {
        let files = scopes.remove(&project.scope).unwrap_or_default();
        seats::project(project, &Folder::new(files, &kinds), &mut shelf);
    }
    let mut advisers: Vec<_> = scopes
        .into_iter()
        .filter_map(|(scope, files)| {
            let Scope::Adviser(id) = scope else {
                return None;
            };
            let skills = skills.remove(scope).unwrap_or_default();
            seats::adviser(id, &Folder::new(files, &kinds), skills, &mut diagnostics)
        })
        .collect();

    catalog.seat(&mut advisers, &mut shelf);
    advisers.sort_by(|a, b| a.id.cmp(&b.id));
    seed.advisers = advisers;
    seed.projects.sort_by(|a, b| a.id.cmp(&b.id));
    seed.profiles.extend(catalog.profiles(&mut shelf));
    seed.references.extend(shelf.references);
    seed.diagnostics.extend(shelf.diagnostics);
    seed.references
        .extend(decisions::upstream_references(seed, &mut diagnostics));
    seed.diagnostics.extend(diagnostics);
}

pub(crate) fn source_module(sources: &[RemoteSourceStatus], file: &FileId) -> ModuleId {
    let owner = sources
        .iter()
        .find(|source| {
            let rest = file.as_str().strip_prefix(source.id.as_str());
            rest.is_some_and(|rest| rest.starts_with('/'))
        })
        .or(sources.first());
    ModuleId::new(owner.map_or("catalog", |source| source.id.as_str()))
}

pub(crate) fn settle(snapshot: &mut WorkspaceSnapshot) {
    for asset in &mut snapshot.catalog_add_ons {
        let source = &asset.span.file;
        let module = source_module(&snapshot.remote_sources, source);
        let holds =
            |loadout: &&Loadout| loadout.module == module && loadout.add_ons.contains(&asset.id);
        let loadouts = snapshot.loadouts.iter().filter(holds);
        asset.loadouts = loadouts.map(|loadout| loadout.id.clone()).collect();
    }
    for policy in &mut snapshot.policies {
        policy.shared_in_loadouts = snapshot
            .loadouts
            .iter()
            .filter(|l| l.policies.contains(&policy.id))
            .map(|l| l.id.clone())
            .collect();
    }
    let scopes: BTreeMap<AnyEntityId, &Scope> = snapshot
        .projects
        .iter()
        .map(|project| (project.id.clone().into(), &project.scope))
        .chain(
            snapshot
                .advisers
                .iter()
                .map(|adviser| (adviser.id.clone().into(), &adviser.scope)),
        )
        .collect();
    for symbol in &mut snapshot.symbols {
        if let Some(&scope) = scopes.get(&symbol.id) {
            symbol.scope = scope.clone();
        } else if let AnyEntityId::Loadout(id) = &symbol.id
            && let Some(span) = &symbol.span
            && is_imported(&span.file)
        {
            symbol.scope = Scope::Loadout(id.clone());
        }
    }
    let mut outputs: BTreeMap<String, usize> = BTreeMap::new();
    for skill in &snapshot.compiled_skills {
        *outputs.entry(skill.relative_path.clone()).or_default() +=
            usize::from(is_compiled(snapshot, skill));
    }
    let mut kept: Vec<Diagnostic> = Vec::new();
    for mut diagnostic in take(&mut snapshot.diagnostics) {
        let imported = is_imported(&diagnostic.span.file);
        let is_kept = match &diagnostic.code {
            DiagnosticCode::DuplicateSymbol { symbol } if symbol.ends_with(SKILL) => {
                !imported && outputs.get(symbol).is_none_or(|&count| count > 1)
            }
            DiagnosticCode::UngroundedPrinciple { .. } if imported => {
                diagnostic.severity = DiagnosticSeverity::Warning;
                true
            }
            _ => true,
        };
        let is_repeated = imported
            && kept
                .iter()
                .rev()
                .take_while(|known| known.span == diagnostic.span)
                .any(|known| *known == diagnostic);
        if is_kept && !is_repeated {
            kept.push(diagnostic);
        }
    }
    let count = |severity| kept.iter().filter(|item| item.severity == severity).count();
    snapshot.stats.error_count = count(DiagnosticSeverity::Error);
    snapshot.stats.warning_count = count(DiagnosticSeverity::Warning);
    snapshot.diagnostics = kept;
}
