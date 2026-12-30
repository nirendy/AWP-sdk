use crate::safe_path::{SKILL, SafeRelPath};
use anyhow::Result;
use awp_core::{DocumentKind, SourceLayout};

pub(crate) const PROFILE: &str = "profile.yaml";
pub(crate) const SEAT_WORKFLOWS: &str = "workflows.yaml";
pub(crate) const PROJECT_MANIFEST: &str = "marketplace.json";
pub(crate) const PROJECT_WORKFLOW: &str = "workflow.json";
pub(crate) const CATALOG_ADVISERS: &str = "advisers.json";
pub(crate) const CATALOG_POLICY: &str = "policy.json";
pub(crate) const CATALOG_HOSTS: &str = "fleet-hosts.json";
pub(crate) fn is_loadout_manifest(path: &str) -> bool {
    matches!(
        path.rsplit('/').next(),
        Some("loadout.json" | "loadout.yaml" | "loadout.yml")
    )
}
pub(crate) const CATALOG_INDEX: &str = "catalog.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Owner<'a> {
    Workspace,
    Global,
    Project(&'a str),
    Adviser(&'a str),
    Loadout(&'a str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place<'a> {
    pub owner: Owner<'a>,
    pub document: Option<DocumentKind>,
}

pub(crate) struct Places {
    awp: Vec<String>,
    rubrics: Vec<String>,
    tenets: Vec<String>,
    workflows: Vec<String>,
    standing: Vec<String>,
    workflow_names: Option<String>,
    projects: Option<String>,
    entities: Option<String>,
    graphs: Vec<String>,
    advisers: Option<String>,
    catalog: Option<String>,
    loadouts: Option<String>,
}

impl Places {
    pub fn new(layout: &SourceLayout) -> Result<Self> {
        let all = |paths: &[String]| -> Result<Vec<String>> {
            paths.iter().map(|path| normalize(path)).collect()
        };
        let one = |path: &Option<String>| path.as_deref().map(normalize).transpose();
        let catalog = one(&layout.marketplace_root)?.map(|root| join(&root, "catalog"));
        Ok(Self {
            awp: all(&layout.awp_roots)?,
            rubrics: all(&layout.rubric_paths)?,
            tenets: all(&layout.global_tenets_dirs)?,
            workflows: all(&layout.global_workflows_dirs)?,
            standing: all(&layout.standing_dirs)?,
            workflow_names: one(&layout.workflow_names_dir)?,
            projects: one(&layout.projects_dir)?,
            entities: one(&layout.project_entities_dir)?,
            graphs: all(&layout.workflows_graph_dirs)?,
            advisers: one(&layout.advisers_dir)?,
            loadouts: catalog.as_deref().map(|root| join(root, "loadouts")),
            catalog,
        })
    }
    pub fn folder<'a>(&self, path: &'a str) -> Option<Owner<'a>> {
        let child = |folder: &Option<String>| {
            inside(folder.as_deref()?, path)
                .filter(|slug| !slug.contains('/') && !slug.starts_with('.'))
        };
        child(&self.projects)
            .map(Owner::Project)
            .or_else(|| child(&self.loadouts).map(Owner::Loadout))
    }

    pub fn file<'a>(&self, path: &'a str) -> Option<Place<'a>> {
        if path.ends_with(".awp") {
            return self
                .awp
                .iter()
                .any(|root| inside(root, path).is_some())
                .then_some(Place {
                    owner: Owner::Workspace,
                    document: None,
                });
        }
        if crate::vault::is_patch_file(path.as_ref()) || crate::ingest::is_policy(path) {
            let owner =
                owned(&self.projects, path).map_or(Owner::Global, |(slug, _)| Owner::Project(slug));
            return Some(Place {
                owner,
                document: None,
            });
        }
        self.rubric(path)
            .or_else(|| self.project(path))
            .or_else(|| self.adviser(path))
            .or_else(|| self.loadout(path))
            .or_else(|| self.global(path))
    }

    fn rubric<'a>(&self, path: &str) -> Option<Place<'a>> {
        self.rubrics
            .iter()
            .any(|rubric| rubric == path || direct(rubric, path, is_yaml))
            .then_some(Place {
                owner: Owner::Global,
                document: Some(DocumentKind::Rubric),
            })
    }

    fn project<'a>(&self, path: &'a str) -> Option<Place<'a>> {
        if let Some(dir) = &self.entities
            && let Some(slug) = inside(dir, path).and_then(|name| name.strip_suffix(".md"))
            && !slug.starts_with('.')
            && !slug.contains('/')
        {
            return Some(Place {
                owner: Owner::Project(slug),
                document: Some(DocumentKind::ProjectEntity),
            });
        }
        let (slug, rest) = owned(&self.projects, path)?;
        let name = rest.rsplit('/').next()?;
        let loadout = rest.starts_with("specs/loadouts/");
        let document = match rest {
            "budgets.yaml" | "budgets.yml" => Some(DocumentKind::Budget),
            PROJECT_MANIFEST | PROJECT_WORKFLOW => None,
            "overview.md" => Some(DocumentKind::Overview),
            "verification.yaml" | "verification.yml" => Some(DocumentKind::Verification),
            "retired-skills.yaml" | "retired-skills.yml" => Some(DocumentKind::RetiredSkills),
            "workflow-tree.yaml" | "workflow-tree.yml" => Some(DocumentKind::WorkflowDoc),
            _ if rest.starts_with("workflows/") && rest.contains("/fixtures/") => return None,
            _ if rest.starts_with("workflows/") && name == "README.md" => {
                Some(DocumentKind::Overview)
            }
            _ if rest.starts_with("workflows/") && (is_markdown(rest) || is_yaml(rest)) => {
                Some(DocumentKind::WorkflowDoc)
            }
            _ if rest.starts_with("decisions/") && is_markdown(rest) => Some(match name {
                "index.md" => DocumentKind::Overview,
                _ if name.ends_with(".spec.md") => DocumentKind::DecisionSpec,
                _ => DocumentKind::Decision,
            }),
            _ if rest.starts_with("specs/") && is_markdown(rest) => Some(DocumentKind::ProjectSpec),
            _ if loadout && yaml_stem(name) == Some("budgets") => Some(DocumentKind::Budget),
            _ if loadout && is_own_record(name) => None,
            _ if loadout && name.ends_with(".json") => Some(DocumentKind::ProjectSpec),
            _ if is_own_record(rest)
                || direct("tenets", rest, is_yaml)
                || direct("glossary", rest, is_yaml) =>
            {
                None
            }
            _ => return None,
        };
        Some(Place {
            owner: Owner::Project(slug),
            document,
        })
    }

    fn adviser<'a>(&self, path: &'a str) -> Option<Place<'a>> {
        let (slug, rest) = owned(&self.advisers, path)?;
        let document = match rest {
            "SOUL.md" => Some(DocumentKind::Soul),
            PROFILE | SEAT_WORKFLOWS => None,
            _ if is_own_record(rest) => None,
            _ if rest.starts_with("skills/") && is_skill(rest) => Some(DocumentKind::SkillMarkdown),
            _ => return None,
        };
        Some(Place {
            owner: Owner::Adviser(slug),
            document,
        })
    }

    fn loadout<'a>(&self, path: &'a str) -> Option<Place<'a>> {
        let (slug, rest) = owned(&self.loadouts, path)?;
        let document = match rest {
            _ if is_loadout_manifest(rest) && !rest.trim_start_matches(".awp/").contains('/') => {
                None
            }
            "patches/index.json" => Some(DocumentKind::PatchSeries),
            "patches/checks.json" => Some(DocumentKind::Verification),
            _ if rest.starts_with("patches/") && rest.ends_with(".patch") => {
                Some(DocumentKind::PatchDiff)
            }
            _ if rest.starts_with("patches/") && rest.ends_with("/README.md") => {
                Some(DocumentKind::PatchReadme)
            }
            _ if is_skill(rest) => Some(DocumentKind::SkillMarkdown),
            _ => return None,
        };
        Some(Place {
            owner: Owner::Loadout(slug),
            document,
        })
    }

    fn global<'a>(&self, path: &str) -> Option<Place<'a>> {
        let any = |folders: &[String], accepts: fn(&str) -> bool| {
            folders.iter().any(|folder| direct(folder, path, accepts))
        };
        let catalog = self.catalog.as_deref().and_then(|dir| inside(dir, path));
        let document = if any(&self.graphs, |name| {
            name.ends_with(".ts") && name != "stage.ts"
        }) {
            Some(DocumentKind::WorkflowGraphSource)
        } else if any(&self.tenets, |name| yaml_stem(name) == Some("budgets")) {
            Some(DocumentKind::Budget)
        } else if any(&self.tenets, is_yaml) {
            None
        } else if any(&self.workflows, is_markdown) || any(self.workflow_names.as_slice(), is_yaml)
        {
            Some(DocumentKind::WorkflowDoc)
        } else if any(&self.standing, is_markdown) {
            Some(DocumentKind::StandingRule)
        } else {
            let name = catalog?;
            Some(match name {
                "add-on-interactions.json" => DocumentKind::AddOnInteractions,
                "skill-coverage.json" => DocumentKind::SkillCoverage,
                "registries.json" => DocumentKind::CatalogManifest,
                _ if direct("add-on-contracts", name, |s| s.ends_with(".json")) => {
                    DocumentKind::AddOnContract
                }
                _ if name.starts_with("runtime-patches/") && name.ends_with(".patch") => {
                    DocumentKind::PatchDiff
                }
                _ if is_catalog_manifest(name) => DocumentKind::CatalogManifest,
                _ => return None,
            })
        };
        Some(Place {
            owner: Owner::Global,
            document,
        })
    }
}

fn normalize(path: &str) -> Result<String> {
    let parts: Vec<_> = path
        .split('/')
        .filter(|part| !matches!(*part, "" | "."))
        .collect();
    let path = parts.join("/");
    if !path.is_empty() {
        SafeRelPath::parse(&path)?;
    }
    Ok(path)
}

fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

fn inside<'a>(folder: &str, path: &'a str) -> Option<&'a str> {
    if folder.is_empty() {
        Some(path)
    } else {
        path.strip_prefix(folder)?.strip_prefix('/')
    }
}

fn owned<'a>(folder: &Option<String>, path: &'a str) -> Option<(&'a str, &'a str)> {
    inside(folder.as_deref()?, path)?
        .split_once('/')
        .filter(|(slug, _)| !slug.starts_with('.'))
}

fn direct(folder: &str, path: &str, accepts: fn(&str) -> bool) -> bool {
    inside(folder, path).is_some_and(|name| !name.contains('/') && accepts(name))
}

fn yaml_stem(name: &str) -> Option<&str> {
    name.strip_suffix(".yaml").or(name.strip_suffix(".yml"))
}

fn is_yaml(name: &str) -> bool {
    yaml_stem(name).is_some()
}

fn is_markdown(name: &str) -> bool {
    name.ends_with(".md")
}

fn is_skill(path: &str) -> bool {
    path.rsplit('/').next() == Some(SKILL)
}

fn is_own_record(path: &str) -> bool {
    matches!(
        yaml_stem(path),
        Some("tenets" | "base-tenets" | "proposed-tenets" | "glossary" | "guards")
    )
}

fn is_catalog_manifest(name: &str) -> bool {
    [
        CATALOG_ADVISERS,
        CATALOG_POLICY,
        CATALOG_HOSTS,
        CATALOG_INDEX,
    ]
    .contains(&name)
}
