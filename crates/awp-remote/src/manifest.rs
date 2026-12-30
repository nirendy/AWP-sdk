use crate::validation;
use anyhow::{Context, Result};
use awp_core::{
    DeliveryObservation, HarnessRecord, InstructionSurface, OverlapRuling, PublishMode, RemoteKind,
    SoftwarePatch, SourceId, SourceLayout, SyncedSource, WorkspaceSnapshot,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceManifest {
    #[serde(default)]
    pub output_targets: Vec<awp_core::OutputTarget>,
    #[serde(default)]
    pub surfaces: Vec<InstructionSurface>,
    #[serde(default)]
    pub overlap_rulings: Vec<OverlapRuling>,
    #[serde(default)]
    pub software_patches: Vec<SoftwarePatch>,
    pub version: u32,
    pub name: String,
    pub cache_dir: PathBuf,
    pub sources: Vec<RemoteSourceSpec>,
    #[serde(default)]
    pub harnesses: Vec<HarnessRecord>,
    #[serde(default)]
    pub delivery_observations: Vec<DeliveryObservation>,
    #[serde(default)]
    pub delivery_receipts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum RemoteSourceSpec {
    #[serde(rename = "local")]
    Local {
        id: SourceId,
        label: String,
        path: PathBuf,
        #[serde(default)]
        layout: SourceLayout,
        #[serde(default)]
        read_only: Vec<String>,
    },
    #[serde(rename = "silverbullet")]
    SilverBullet {
        id: SourceId,
        label: String,
        space: String,
        #[serde(default)]
        commit_prefix: String,
        #[serde(default)]
        layout: SourceLayout,
        #[serde(default)]
        read_only: Vec<String>,
        #[serde(default = "structured_globs")]
        globs: Vec<String>,
    },
    #[serde(rename = "git_repo")]
    GitRepo {
        id: SourceId,
        label: String,
        repo_url: String,
        #[serde(default = "main_branch")]
        branch: String,
        #[serde(default)]
        pr_tool: PrTool,
        pr_host: Option<String>,
        #[serde(default = "branch_prefix")]
        branch_prefix: String,
        #[serde(default)]
        layout: SourceLayout,
        #[serde(default)]
        read_only: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrTool {
    #[default]
    #[serde(rename = "forgejo", alias = "Forgejo")]
    Forgejo,
    #[serde(rename = "github", alias = "GitHub", alias = "git_hub")]
    GitHub,
}

fn main_branch() -> String {
    "main".into()
}

fn branch_prefix() -> String {
    "awp/".into()
}

fn structured_globs() -> Vec<String> {
    [
        "**/tenets*.yaml",
        "**/glossary*.yaml",
        "**/tenets/*.yaml",
        "**/glossary/*.yaml",
        "**/guards.yaml",
        "**/software-patches.yaml",
        "**/budgets.yaml",
        "**/rubric.yaml",
        "**/council.yaml",
        "**/profile.yaml",
        "**/workflows.yaml",
        "**/methods.yaml",
        "**/loadout.json",
        "**/loadout.yaml",
        "**/policies/*.yaml",
        "**/policy-rules.yaml",
        "**/.github/projections/*/projection.json",
        "**/.github/projections/*/rules.yaml",
        "**/.github/projections/*/rules.test.yaml",
        "**/marketplace.json",
        "**/workflow.json",
        "**/catalog/catalog.json",
        "**/catalog/advisers.json",
        "**/catalog/policy.json",
        "**/catalog/fleet-hosts.json",
        "**/patches/index.json",
        "**/decisions/**/*.md",
        "**/specs/**/*.md",
        "**/specs/loadouts/**/*.yaml",
        "**/specs/loadouts/**/*.json",
        "**/overview.md",
        "**/entities/projects/*.md",
        "**/workflows/*.md",
        "**/workflows/**/*.md",
        "**/proposed-tenets.yaml",
        "**/base-tenets.yaml",
        "**/verification.yaml",
        "**/retired-skills.yaml",
        "**/patches/**/*.patch",
        "**/patches/**/*.md",
        "**/patches/checks.json",
        "**/runtime-patches/**/*.patch",
        "**/catalog/add-on-contracts/*.json",
        "**/catalog/add-on-interactions.json",
        "**/catalog/skill-coverage.json",
        "**/catalog/registries.json",
        "**/src/workflows/*.ts",
        "**/SKILL.md",
        "**/SOUL.md",
        "**/*.awp",
    ]
    .into_iter()
    .flat_map(|pattern| {
        let yml = pattern
            .strip_suffix(".yaml")
            .map(|base| format!("{base}.yml"));
        std::iter::once(pattern.to_owned()).chain(yml)
    })
    .collect()
}

impl WorkspaceManifest {
    pub fn snapshot(&self, sources: &[SyncedSource]) -> Result<WorkspaceSnapshot> {
        let mut snapshot = awp_workspace::load_configured(
            sources,
            &self.harnesses,
            &self.delivery_observations,
            &self.surfaces,
            &self.overlap_rulings,
            &self.software_patches,
        )?;
        snapshot.output_targets.clone_from(&self.output_targets);
        Ok(snapshot)
    }
}

impl RemoteSourceSpec {
    pub(crate) fn id(&self) -> &SourceId {
        match self {
            Self::Local { id, .. } | Self::SilverBullet { id, .. } | Self::GitRepo { id, .. } => id,
        }
    }

    pub(crate) fn label(&self) -> &str {
        match self {
            Self::Local { label, .. }
            | Self::SilverBullet { label, .. }
            | Self::GitRepo { label, .. } => label,
        }
    }

    pub(crate) fn layout(&self) -> &SourceLayout {
        match self {
            Self::Local { layout, .. }
            | Self::SilverBullet { layout, .. }
            | Self::GitRepo { layout, .. } => layout,
        }
    }

    pub(crate) fn read_only(&self) -> &[String] {
        match self {
            Self::Local { read_only, .. }
            | Self::SilverBullet { read_only, .. }
            | Self::GitRepo { read_only, .. } => read_only,
        }
    }

    pub(crate) fn kind(&self) -> RemoteKind {
        match self {
            Self::Local { .. } => RemoteKind::Local,
            Self::SilverBullet { .. } => RemoteKind::SilverBullet,
            Self::GitRepo { .. } => RemoteKind::GitRepo,
        }
    }

    pub(crate) fn mode(&self) -> PublishMode {
        match self {
            Self::Local { .. } => PublishMode::LocalWrite,
            Self::SilverBullet { .. } => PublishMode::VaultCommit,
            Self::GitRepo { .. } => PublishMode::GitPullRequest,
        }
    }

    pub(crate) fn root(&self, cache: &Path) -> Result<PathBuf> {
        let root = match self {
            Self::Local { path, .. } => return Ok(path.clone()),
            Self::SilverBullet { id, .. } => {
                let dir = cache.join("sources").join(id.as_str());
                crate::disk::directory(cache, &dir)?;
                crate::silverbullet::current(&dir)?
            }
            Self::GitRepo { id, .. } => cache.join("repos").join(id.as_str()),
        };
        crate::disk::directory(cache, &root)?;
        Ok(root)
    }
}

pub fn is_manifest_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml"))
}

fn expand(path: &Path) -> Result<PathBuf> {
    if let Ok(tail) = path.strip_prefix("~") {
        Ok(dirs::home_dir()
            .context("Cannot locate the home directory")?
            .join(tail))
    } else {
        Ok(path.to_owned())
    }
}

pub fn load_manifest(path: &Path) -> Result<WorkspaceManifest> {
    read_manifest(path).map(|(manifest, _)| manifest)
}

pub fn read_manifest(path: &Path) -> Result<(WorkspaceManifest, String)> {
    let path = std::path::absolute(expand(path)?)?;
    let base = path
        .parent()
        .context("Missing manifest directory")?
        .canonicalize()?;
    let text = fs::read_to_string(&path)?;
    let mut manifest: WorkspaceManifest = serde_yaml_ng::from_str(&text)
        .with_context(|| format!("Cannot parse {}", path.display()))?;
    for receipt in &manifest.delivery_receipts {
        let path = crate::disk::target(&base, receipt)?;
        let observation = serde_yaml_ng::from_str(&fs::read_to_string(&path)?)
            .with_context(|| format!("Cannot parse receipt {}", path.display()))?;
        manifest.delivery_observations.push(observation);
    }
    validation::manifest(&manifest)?;
    manifest.cache_dir = base.join(expand(&manifest.cache_dir)?);
    for source in &mut manifest.sources {
        if let RemoteSourceSpec::Local { path, .. } = source {
            *path = base.join(expand(path)?);
        }
    }
    Ok((manifest, text))
}
