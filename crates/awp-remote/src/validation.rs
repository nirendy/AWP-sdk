use crate::{RemoteSourceSpec, WorkspaceManifest};
use anyhow::{Context, Result, ensure};
use awp_core::SourceLayout;
use globset::{Glob, GlobSet, GlobSetBuilder};
use std::{
    collections::BTreeSet,
    path::{Component, Path},
};

pub(crate) fn patterns(globs: impl IntoIterator<Item = impl AsRef<str>>) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for glob in globs {
        let glob = glob.as_ref();
        ensure!(
            !glob.is_empty()
                && !glob.starts_with(['-', '/'])
                && !glob.contains("..")
                && !glob.contains(char::is_control),
            "Unsafe glob {glob:?}"
        );
        builder.add(Glob::new(glob)?);
    }
    Ok(builder.build()?)
}

fn argument(value: &str) -> Result<()> {
    ensure!(
        !value.trim().is_empty()
            && !value.starts_with('-')
            && !value.contains(char::is_control)
            && !value.contains([';', '|', '&', '$', '\u{60}', '<', '>', '\\']),
        "Unsafe argument {value:?}"
    );
    Ok(())
}

fn location(path: &Path) -> Result<()> {
    argument(path.to_str().context("Expected a UTF-8 path")?)?;
    ensure!(
        !path.components().any(|part| part == Component::ParentDir),
        "Path traversal in {}",
        path.display()
    );
    Ok(())
}

pub(crate) fn relative(path: &str) -> Result<()> {
    argument(path)?;
    ensure!(
        !path.contains(':')
            && path.split('/').all(|part| {
                !part.trim().is_empty()
                    && !part.starts_with('-')
                    && !matches!(part, "." | "..")
                    && !part.eq_ignore_ascii_case(".git")
            }),
        "Unsafe relative path {path:?}"
    );
    Ok(())
}

pub(crate) fn branch_name(value: &str) -> Result<()> {
    ensure!(
        !value.starts_with('-')
            && !value.ends_with('.')
            && !value.contains("..")
            && value
                .split('/')
                .all(|part| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock"))
            && value
                .chars()
                .all(|c| c.is_alphanumeric() || "-_/.".contains(c)),
        "Unsafe Git branch {value:?}"
    );
    Ok(())
}

fn safe_host(host: &str) -> bool {
    !host.is_empty()
        && !host.starts_with('-')
        && !host.contains("..")
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-_:".contains(c))
}

pub(crate) fn repository(url: &str) -> Result<()> {
    argument(url)?;
    if let Some(path) = url
        .strip_prefix("file://")
        .or_else(|| url.starts_with('/').then_some(url))
    {
        ensure!(
            Path::new(path).is_absolute(),
            "Expected an absolute repository path"
        );
        return location(Path::new(path));
    }
    let remote = if let Some((scheme, rest)) = url.split_once("://") {
        ensure!(
            matches!(scheme, "https" | "http" | "ssh"),
            "Unsupported Git URL scheme"
        );
        rest.split_once('/')
    } else {
        url.split_once(':').filter(|(host, _)| host.contains('@'))
    };
    let (authority, path) = remote.context("Invalid Git URL")?;
    let host = match authority.split_once('@') {
        Some((user, host)) => {
            ensure!(safe_host(user) && !user.contains(':'), "Unsafe Git user");
            host
        }
        None => authority,
    };
    ensure!(
        safe_host(host)
            && !path.contains("..")
            && path
                .chars()
                .all(|c| c.is_alphanumeric() || "/-._~+".contains(c)),
        "Unsafe Git URL"
    );
    relative(path)
}

pub(crate) fn dirs(layout: &SourceLayout) -> impl Iterator<Item = &String> {
    layout
        .global_tenets_dirs
        .iter()
        .chain(&layout.global_workflows_dirs)
        .chain(&layout.standing_dirs)
        .chain(&layout.projects_dir)
        .chain(&layout.project_entities_dir)
        .chain(&layout.workflows_graph_dirs)
        .chain(&layout.advisers_dir)
        .chain(&layout.marketplace_root)
        .chain(&layout.workflow_names_dir)
        .chain(&layout.awp_roots)
}

pub(crate) fn manifest(manifest: &WorkspaceManifest) -> Result<()> {
    ensure!(
        manifest.version == 1,
        "Unsupported manifest version {}",
        manifest.version
    );
    location(&manifest.cache_dir)?;
    let mut outputs = BTreeSet::new();
    ensure!(
        manifest.output_targets.iter().filter(|t| t.default).count() <= 1,
        "Multiple default output targets"
    );
    for target in &manifest.output_targets {
        argument(&target.id)?;
        ensure!(
            outputs.insert(&target.id),
            "Duplicate output target {}",
            target.id
        );
        ensure!(
            !target.format.trim().is_empty() && !target.label.trim().is_empty(),
            "Missing format or label for {}",
            target.id
        );
        relative(target.path.to_str().context("Invalid output path")?)?;
        if let Some(id) = &target.source {
            ensure!(
                manifest
                    .sources
                    .iter()
                    .any(|s| s.id() == id && s.kind() == awp_core::RemoteKind::Local),
                "Unknown or non-local output source {id}"
            );
        }
    }
    let mut surfaces = BTreeSet::new();
    for surface in &manifest.surfaces {
        argument(&surface.id)?;
        ensure!(
            surfaces.insert(&surface.id),
            "Duplicate surface ID {}",
            surface.id
        );
        ensure!(
            !surface.owner.trim().is_empty(),
            "Missing owner for {}",
            surface.id
        );
        if let Some(file) = &surface.file {
            relative(file.as_str())?;
        }
    }
    let mut patches = BTreeSet::new();
    for patch in &manifest.software_patches {
        ensure!(
            patches.insert(&patch.id),
            "Duplicate software patch ID {}",
            patch.id
        );
        ensure!(
            patch.span.is_none(),
            "Manifest patches cannot supply source spans"
        );
        ensure!(
            patch
                .review_by
                .as_deref()
                .is_none_or(awp_core::valid_review_date),
            "Invalid review_by for {}",
            patch.id
        );
        ensure!(
            patch.confidence.is_none_or(awp_core::valid_confidence),
            "Invalid confidence for {}. Expected 0 to 100",
            patch.id
        );
    }
    let mut harnesses = BTreeSet::new();
    for harness in &manifest.harnesses {
        argument(&harness.id)?;
        ensure!(
            harnesses.insert(&harness.id),
            "Duplicate harness ID {}",
            harness.id
        );
        for file in harness.instruction_files.iter().flatten() {
            relative(file)?;
        }
    }
    awp_workspace::inherited_harnesses(&manifest.harnesses)?;
    for observation in &manifest.delivery_observations {
        if let Some(id) = &observation.harness {
            ensure!(harnesses.contains(id), "Unknown harness {id}");
        }
        for (id, item) in &observation.items {
            ensure!(
                !item.missing || item.installed_rev.is_none(),
                "Conflicting installation evidence for {id}"
            );
            for revision in [&item.source_rev, &item.installed_rev]
                .into_iter()
                .flatten()
            {
                ensure!(!revision.trim().is_empty(), "Empty revision for {id}");
            }
        }
    }
    let mut seen = BTreeSet::new();
    for source in &manifest.sources {
        ensure!(
            seen.insert(source.id()),
            "Duplicate source ID {}",
            source.id()
        );
        patterns(source.read_only())?;
        let layout = source.layout();
        for dir in dirs(layout)
            .filter(|dir| *dir != ".")
            .chain(&layout.rubric_paths)
        {
            relative(dir)?;
        }
        match source {
            RemoteSourceSpec::Local { path, .. } => location(path)?,
            RemoteSourceSpec::SilverBullet {
                space,
                commit_prefix,
                globs,
                ..
            } => {
                argument(space)?;
                patterns(globs)?;
                if !commit_prefix.is_empty() {
                    relative(commit_prefix.strip_suffix('/').unwrap_or(commit_prefix))?;
                }
                ensure!(
                    dirs(layout).next().is_some(),
                    "SilverBullet requires an explicit root directory"
                );
            }
            RemoteSourceSpec::GitRepo {
                repo_url,
                branch,
                branch_prefix,
                pr_host,
                ..
            } => {
                repository(repo_url)?;
                branch_name(branch)?;
                branch_name(&format!("{branch_prefix}change"))?;
                if let Some(host) = pr_host {
                    ensure!(safe_host(host), "Unsafe PR host");
                }
            }
        }
    }
    Ok(())
}
