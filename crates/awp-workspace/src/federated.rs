use crate::{
    layout::{Owner, PROFILE, Place, Places},
    load::{WorkspaceInputs, build, directory, posix, utf8, visited},
};
use anyhow::{Context, Result, anyhow, bail};
use awp_core::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
};

pub fn load_federated(sources: &[SyncedSource]) -> Result<WorkspaceSnapshot> {
    load_federated_with_delivery(sources, &[], &[])
}

pub fn load_federated_with_delivery(
    sources: &[SyncedSource],
    harnesses: &[HarnessRecord],
    observations: &[DeliveryObservation],
) -> Result<WorkspaceSnapshot> {
    load_configured(sources, harnesses, observations, &[], &[], &[])
}

pub fn load_configured(
    sources: &[SyncedSource],
    harnesses: &[HarnessRecord],
    observations: &[DeliveryObservation],
    surfaces: &[InstructionSurface],
    rulings: &[OverlapRuling],
    patches: &[SoftwarePatch],
) -> Result<WorkspaceSnapshot> {
    let mut inputs = WorkspaceInputs {
        surfaces: surfaces.to_vec(),
        overlap_rulings: rulings.to_vec(),
        software_patches: patches.to_vec(),
        harnesses: inherited_harnesses(harnesses)?,
        delivery_observations: observations.to_vec(),
        ..Default::default()
    };
    read_sources(sources, &mut inputs, &mut |_, _, _| {})?;
    Ok(build(inputs))
}

pub fn inherited_harnesses(harnesses: &[HarnessRecord]) -> Result<Vec<HarnessRecord>> {
    resolve_harnesses(harnesses).map_err(|code| {
        let detail = awp_lang::diagnostic_message(&code);
        anyhow!("Cannot resolve the base harness. {detail}")
    })
}

#[derive(Debug, Clone)]
pub struct SkippedPath {
    pub source: SourceId,
    pub path: PathBuf,
    pub reason: SkipReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    IgnoredDirectory,
    LinkOrSpecialFile,
    OutsideLayout,
    InvalidUtf8,
    MissingAdviserProfile,
    InvalidOwner,
}

pub fn inspect_sources(
    sources: &[SyncedSource],
    harnesses: &[HarnessRecord],
    surfaces: &[InstructionSurface],
) -> Result<Vec<SkippedPath>> {
    let mut inputs = WorkspaceInputs {
        harnesses: inherited_harnesses(harnesses)?,
        surfaces: surfaces.to_vec(),
        ..Default::default()
    };
    let mut skipped = Vec::new();
    read_sources(sources, &mut inputs, &mut |source, path, reason| {
        skipped.push(SkippedPath {
            source: source.clone(),
            path: path.into(),
            reason,
        })
    })?;
    Ok(skipped)
}

fn read_sources(
    sources: &[SyncedSource],
    inputs: &mut WorkspaceInputs,
    skip: &mut impl FnMut(&SourceId, &str, SkipReason),
) -> Result<()> {
    let mut seen = BTreeSet::new();
    for source in sources {
        if !seen.insert(&source.id) {
            bail!("Two sources use the ID {}", source.id);
        }
        inputs.remote_sources.push(source.status.clone());
        if awaits_first_sync(source) {
            continue;
        }
        let root = directory(&source.root)?;
        if source.kind == RemoteKind::Local && inputs.root_path.is_none() {
            inputs.root_path = Some(utf8(&root)?.to_owned());
        }
        let prefix = if sources.len() > 1 || source.kind != RemoteKind::Local {
            format!("{}/", source.id)
        } else {
            String::new()
        };
        Intake {
            source,
            prefix,
            places: Places::new(&source.layout)?,
            owners: Owners::new(&source.id),
        }
        .read(root, inputs, |path, reason| skip(&source.id, path, reason))?;
    }
    Ok(())
}

fn awaits_first_sync(source: &SyncedSource) -> bool {
    source.kind != RemoteKind::Local
        && source.status.state != SyncState::Connected
        && !source.root.exists()
}

struct Intake<'a> {
    source: &'a SyncedSource,
    prefix: String,
    places: Places,
    owners: Owners,
}

impl Intake<'_> {
    fn read(
        mut self,
        root: PathBuf,
        inputs: &mut WorkspaceInputs,
        mut skip: impl FnMut(&str, SkipReason),
    ) -> Result<()> {
        let mut files = Vec::new();
        let mut entries = walkdir::WalkDir::new(&root).sort_by_file_name().into_iter();
        while let Some(entry) = entries.next() {
            let entry = entry?;
            let relative = posix(entry.path().strip_prefix(&root)?)?;
            if !visited(&entry) {
                entries.skip_current_dir();
                skip(&relative, SkipReason::IgnoredDirectory);
            } else if entry.file_type().is_dir() {
                self.folder(&relative, inputs)?;
            } else if entry.file_type().is_file() {
                files.push((relative, entry.into_path()));
            } else {
                skip(&relative, SkipReason::LinkOrSpecialFile);
            }
        }
        let seats: BTreeSet<_> = files
            .iter()
            .filter_map(|(relative, _)| match self.places.file(relative)?.owner {
                Owner::Adviser(slug) if relative.ends_with(&format!("/{slug}/{PROFILE}")) => {
                    Some(slug.to_owned())
                }
                _ => None,
            })
            .collect();
        for (relative, path) in &files {
            let instruction = || {
                let id = format!("{}{relative}", self.prefix);
                let declared = inputs
                    .harnesses
                    .iter()
                    .any(|h| h.instruction_files.iter().flatten().any(|file| *file == id))
                    || inputs.surfaces.iter().any(|s| {
                        s.file.as_ref().is_some_and(|f| f.as_str() == id)
                            || s.source_path.as_deref() == Some(&id)
                    });
                (declared && !relative.ends_with(".awp")).then_some(Place {
                    owner: Owner::Workspace,
                    document: Some(DocumentKind::StandingRule),
                })
            };
            let Some(Place { owner, document }) = self.places.file(relative).or_else(instruction)
            else {
                skip(relative, SkipReason::OutsideLayout);
                continue;
            };
            if matches!(owner, Owner::Adviser(slug) if !seats.contains(slug)) {
                skip(relative, SkipReason::MissingAdviserProfile);
                continue;
            }
            let id = self.file_id(relative)?;
            let path = utf8(path)?;
            let bytes = fs::read(path).with_context(|| format!("Cannot read {path}"))?;
            let Ok(content) = String::from_utf8(bytes) else {
                skip(relative, SkipReason::InvalidUtf8);
                inputs.diagnostics.push(Diagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: DiagnosticCode::SyntaxError {
                        detail: format!("Skipped {id}: invalid UTF-8"),
                    },
                    span: start(id),
                    quick_fix: None,
                });
                continue;
            };
            if let Owner::Project(slug) = owner
                && document == Some(DocumentKind::ProjectEntity)
            {
                self.owners.match_entity(slug);
                self.register(owner, relative, inputs)?;
            }
            let Some(scope) = self.owners.scope(owner) else {
                skip(relative, SkipReason::InvalidOwner);
                continue;
            };
            if let Some(kind) = document {
                inputs.documents.push(RuleDocument {
                    id: id.clone(),
                    title: String::new(),
                    scope: scope.clone(),
                    kind,
                    relative_path: relative.clone(),
                    token_count: 0,
                });
            }
            inputs.files.push(SourceFile {
                id,
                path: path.to_owned(),
                content,
                version: 1,
                scope,
                origin: self.origin(relative),
            });
        }
        Ok(())
    }

    fn folder(&mut self, relative: &str, inputs: &mut WorkspaceInputs) -> Result<()> {
        let Some(owner) = self.places.folder(relative) else {
            return Ok(());
        };
        self.register(owner, relative, inputs)
    }

    fn register(
        &mut self,
        owner: Owner<'_>,
        relative: &str,
        inputs: &mut WorkspaceInputs,
    ) -> Result<()> {
        let span = start(self.file_id(relative)?);
        match (owner, self.owners.scope(owner)) {
            (Owner::Project(slug), Some(Scope::Project(id)))
                if !inputs.projects.iter().any(|p| p.id == id) =>
            {
                inputs.projects.push(Project {
                    depends_on: Vec::new(),
                    related_to: Vec::new(),
                    description: Default::default(),
                    category: Default::default(),
                    status: Default::default(),
                    repositories: Default::default(),
                    bound_add_ons: Default::default(),
                    entity_file: Default::default(),
                    overview_file: Default::default(),
                    adapter: Default::default(),
                    has_decisions: Default::default(),
                    has_specs: Default::default(),
                    scope: Scope::Project(id.clone()),
                    id,
                    slug: slug.to_owned(),
                    name: slug.to_owned(),
                    dispatcher: None,
                    bound_profiles: Vec::new(),
                    bound_loadouts: Vec::new(),
                    workflow_files: Vec::new(),
                    has_tenets: false,
                    has_glossary: false,
                    has_guards: false,
                    has_budgets: false,
                    span,
                })
            }
            (Owner::Loadout(slug), Some(Scope::Loadout(id))) => inputs.loadouts.push(Loadout {
                extends: None,
                exclude: Vec::new(),
                inherited: Vec::new(),
                policies: Vec::new(),
                id,
                symbol: slug.to_owned(),
                module: self.owners.module.clone(),
                use_principles: Vec::new(),
                use_bundles: Vec::new(),
                skills: Vec::new(),
                nested_loadouts: Vec::new(),
                add_ons: Vec::new(),
                span,
            }),
            _ => {}
        }
        Ok(())
    }

    fn file_id(&self, relative: &str) -> Result<FileId> {
        Ok(FileId::try_from(format!("{}{relative}", self.prefix))?)
    }

    fn origin(&self, relative: &str) -> SourceOrigin {
        if let Some(origin) = self.source.file_origins.get(relative) {
            return origin.clone();
        }
        let source_id = self.source.id.clone();
        match self.source.kind {
            RemoteKind::Local if self.source.file_origins.is_empty() => SourceOrigin::Local,
            RemoteKind::Local => SourceOrigin::LocalManaged {
                source_id,
                relative_path: relative.to_owned(),
                read_only: true,
            },
            RemoteKind::SilverBullet => SourceOrigin::SilverBullet {
                source_id,
                space: self.source.label.clone(),
                remote_path: relative.to_owned(),
                revision: None,
                read_only: true,
            },
            RemoteKind::GitRepo => SourceOrigin::GitRemote {
                source_id,
                repo_url: String::new(),
                relative_path: relative.to_owned(),
                branch: String::new(),
                read_only: true,
            },
        }
    }
}

struct Owners {
    module: ModuleId,
    projects: BTreeMap<String, ProjectId>,
    advisers: BTreeMap<String, AdviserId>,
    loadouts: BTreeMap<String, LoadoutId>,
}

impl Owners {
    fn new(source: &SourceId) -> Self {
        Self {
            module: ModuleId::new(source.as_str()),
            projects: BTreeMap::new(),
            advisers: BTreeMap::new(),
            loadouts: BTreeMap::new(),
        }
    }

    fn match_entity(&mut self, slug: &str) {
        if self.projects.contains_key(slug) {
            return;
        }
        let key = kebab_slug(slug);
        let mut matches = self
            .projects
            .iter()
            .filter(|(name, _)| kebab_slug(name) == key);
        if let Some((_, id)) = matches.next()
            && matches.next().is_none()
        {
            self.projects.insert(slug.to_owned(), id.clone());
        }
    }

    fn scope(&mut self, owner: Owner<'_>) -> Option<Scope> {
        let module = &self.module;
        match owner {
            Owner::Workspace => Some(Scope::Workspace),
            Owner::Global => Some(Scope::Global),
            Owner::Project(slug) => claim(&mut self.projects, slug, |name| {
                ProjectId::from_symbol(module, name)
            })
            .map(Scope::Project),
            Owner::Adviser(slug) => claim(&mut self.advisers, slug, |name| {
                AdviserId::from_symbol(module, name)
            })
            .map(Scope::Adviser),
            Owner::Loadout(slug) => claim(&mut self.loadouts, slug, |name| {
                LoadoutId::from_symbol(module, name)
            })
            .map(Scope::Loadout),
        }
    }
}

fn claim<T: Clone + PartialEq>(
    ids: &mut BTreeMap<String, T>,
    slug: &str,
    make: impl Fn(&str) -> Result<T, InvalidId>,
) -> Option<T> {
    if let Some(id) = ids.get(slug) {
        return Some(id.clone());
    }
    let id = std::iter::once(slug.to_owned())
        .chain((2..).map(|serial| format!("{slug}-{serial}")))
        .map_while(|name| make(&name).ok())
        .find(|id| !ids.values().any(|taken| taken == id))?;
    ids.insert(slug.to_owned(), id.clone());
    Some(id)
}

fn start(file: FileId) -> Span {
    Span {
        file,
        start_byte: 0,
        end_byte: 0,
        start_line: 1,
        start_col: 1,
        end_line: 1,
        end_col: 1,
    }
}
