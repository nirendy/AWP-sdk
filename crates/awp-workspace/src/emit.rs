use crate::{
    confined::{Slot, ensure_writable, inspect, write_atomic},
    load::{digest, is_compiled, posix, read_companion},
    safe_path::{GRAPH, MANIFEST, SKILL, SafeRelPath},
};
use anyhow::{Context, Result, bail};
use awp_core::{Attachment, WorkspaceSnapshot};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

type Artifacts = BTreeMap<SafeRelPath, Vec<u8>>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompileReport {
    pub written: Vec<PathBuf>,
    pub graph: PathBuf,
    pub manifest: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriftReport {
    pub entries: Vec<DriftEntry>,
}

impl DriftReport {
    pub fn is_clean(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriftEntry {
    pub relative_path: String,
    pub state: DriftState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriftState {
    Missing,
    Changed,
    Orphaned,
}

pub fn compile_to_dir(snapshot: &WorkspaceSnapshot, out: &Path) -> Result<CompileReport> {
    let out = std::path::absolute(out)?;
    let artifacts = artifacts(snapshot)?;
    let manifest = SafeRelPath::parse(MANIFEST)?;
    for relative in artifacts.keys().chain([&manifest]) {
        ensure_writable(&out, relative)?;
    }
    let mut generated: BTreeSet<_> = artifacts.keys().cloned().collect();
    generated.extend(left_behind(&artifacts, &out)?);
    let names: Vec<_> = generated.iter().map(SafeRelPath::as_str).collect();
    let listing = format!("{}\n", serde_json::to_string_pretty(&names)?);
    write_atomic(&out, &manifest, listing.as_bytes())?;
    let mut written = Vec::new();
    for (relative, content) in &artifacts {
        write_atomic(&out, relative, content)?;
        written.push(relative.under(&out));
    }
    Ok(CompileReport {
        written,
        graph: out.join(GRAPH),
        manifest: manifest.under(&out),
    })
}

pub fn check_drift(snapshot: &WorkspaceSnapshot, out: &Path) -> Result<DriftReport> {
    let expected = artifacts(snapshot)?;
    let mut states = BTreeMap::new();
    for (relative, content) in &expected {
        let path = relative.under(out);
        let state = match inspect(out, relative)? {
            Slot::Vacant => DriftState::Missing,
            Slot::Blocked(_) => DriftState::Changed,
            Slot::File(_) => {
                let actual =
                    fs::read(&path).with_context(|| format!("Cannot read {}", path.display()))?;
                if &actual == content {
                    continue;
                }
                DriftState::Changed
            }
        };
        states.insert(relative.as_str().to_owned(), state);
    }
    if previously_generated(out)?.is_none() {
        states.insert(MANIFEST.to_owned(), DriftState::Missing);
    }
    for relative in left_behind(&expected, out)? {
        states.insert(relative.as_str().to_owned(), DriftState::Orphaned);
    }
    if out.exists() {
        for entry in WalkDir::new(out).sort_by_file_name() {
            let entry = entry?;
            if entry.file_type().is_dir() || entry.file_name() != SKILL {
                continue;
            }
            let relative = posix(entry.path().strip_prefix(out)?)?;
            if !expected.keys().any(|known| known.as_str() == relative) {
                states.insert(relative, DriftState::Orphaned);
            }
        }
    }
    Ok(DriftReport {
        entries: states
            .into_iter()
            .map(|(relative_path, state)| DriftEntry {
                relative_path,
                state,
            })
            .collect(),
    })
}

fn left_behind(expected: &Artifacts, out: &Path) -> Result<Vec<SafeRelPath>> {
    let mut left = Vec::new();
    for relative in previously_generated(out)?.unwrap_or_default() {
        if !expected.contains_key(&relative) && matches!(inspect(out, &relative)?, Slot::File(_)) {
            left.push(relative);
        }
    }
    Ok(left)
}

fn previously_generated(out: &Path) -> Result<Option<Vec<SafeRelPath>>> {
    let manifest = SafeRelPath::parse(MANIFEST)?;
    let path = manifest.under(out);
    match inspect(out, &manifest)? {
        Slot::Vacant => Ok(None),
        Slot::Blocked(path) => bail!("{} is not a regular file", path.display()),
        Slot::File(_) => {
            let names: Vec<String> = serde_json::from_slice(&fs::read(&path)?)
                .with_context(|| format!("Delete the damaged list {}", path.display()))?;
            names
                .iter()
                .map(|name| SafeRelPath::parse(name))
                .collect::<Result<_>>()
                .with_context(|| format!("Delete the damaged list {}", path.display()))
                .map(Some)
        }
    }
}

fn artifacts(snapshot: &WorkspaceSnapshot) -> Result<Artifacts> {
    let errors = snapshot.stats.error_count;
    if errors > 0 {
        bail!("Fix the workspace errors before you compile. Errors found: {errors}");
    }
    let mut artifacts = Artifacts::new();
    for skill in snapshot
        .compiled_skills
        .iter()
        .filter(|skill| is_compiled(snapshot, skill))
    {
        let markdown = SafeRelPath::parse(&skill.relative_path)?;
        for attachment in &skill.attachments {
            let companion = SafeRelPath::companion(&attachment.path)?;
            let content = verified_companion(snapshot, attachment, &companion)?;
            add(&mut artifacts, markdown.beside(&companion), content)?;
        }
        add(
            &mut artifacts,
            markdown,
            skill.markdown.clone().into_bytes(),
        )?;
    }
    let graph = serde_json::to_string_pretty(&awp_lang::compile_graph_json(snapshot))?;
    let graph = format!("{graph}\n").into_bytes();
    add(&mut artifacts, SafeRelPath::parse(GRAPH)?, graph)?;
    for relative in artifacts.keys() {
        if let Some(file) = relative
            .folders()
            .find(|folder| artifacts.contains_key(folder))
        {
            bail!(
                "{} needs a folder at {}, which is also a compiled file",
                relative.as_str(),
                file.as_str()
            );
        }
    }
    Ok(artifacts)
}

fn add(artifacts: &mut Artifacts, relative: SafeRelPath, content: Vec<u8>) -> Result<()> {
    if artifacts
        .get(&relative)
        .is_some_and(|existing| *existing != content)
    {
        bail!("Two different files compile to {}", relative.as_str());
    }
    artifacts.insert(relative, content);
    Ok(())
}

fn verified_companion(
    snapshot: &WorkspaceSnapshot,
    attachment: &Attachment,
    path: &SafeRelPath,
) -> Result<Vec<u8>> {
    let owner = &attachment.span.file;
    let source = snapshot
        .file(owner)
        .with_context(|| format!("{owner} is not in this workspace"))?;
    let content = read_companion(snapshot.root_path.as_deref(), source, path)
        .with_context(|| format!("Cannot read {} for {owner}", attachment.path))?;
    if attachment.sha256.as_deref() != Some(digest(&content).as_str()) {
        bail!(
            "{} changed after {owner} was checked. Reload the workspace before you compile.",
            attachment.path
        );
    }
    Ok(content)
}

pub fn output_paths(snapshot: &WorkspaceSnapshot) -> Result<Vec<PathBuf>> {
    Ok(artifacts(snapshot)?
        .keys()
        .map(|path| PathBuf::from(path.as_str()))
        .chain([PathBuf::from(MANIFEST)])
        .collect())
}
