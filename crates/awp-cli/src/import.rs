use crate::input::Input;
use anyhow::{Context, Result, bail, ensure};
use awp_core::{DiffLineKind, FileId, OverlayMode, SourceId, WorkspaceSnapshot, kebab_slug};
use awp_remote::{
    ExternalSkillRequest, WorkspaceManifest, diff_lines, is_manifest_path, load_manifest,
    publish_changes, stage_external_skill,
};
use awp_workspace::{apply_in_memory_edit, save_files};
use clap::{Args, ValueEnum};
use std::{collections::BTreeMap, io::Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Mode {
    AsIs,
    Patched,
    TenetOverlay,
}

#[derive(Args)]
pub(crate) struct Import {
    #[arg(long, help = "Name of the skill")]
    name: String,
    #[arg(long, help = "Slug of the skill (default: made from the name)")]
    id: Option<String>,
    #[arg(long, value_name = "URL", help = "Git repository (HTTPS or SSH)")]
    url: String,
    #[arg(long, help = "Commit, tag or branch")]
    pin: String,
    #[arg(
        long,
        value_name = "FOLDER",
        help = "Folder of the skill in the repository"
    )]
    path: String,
    #[arg(long, help = "What the skill does")]
    description: String,
    #[arg(long, help = "Why you want the skill")]
    reason: String,
    #[arg(long, help = "Loadout folder in the catalog")]
    loadout: Option<String>,
    #[arg(
        long,
        value_name = "HARNESS",
        help = "Harness that can use the skill. Repeat for more."
    )]
    compat: Vec<String>,
    #[arg(
        long,
        value_enum,
        default_value = "as-is",
        help = "How to use the skill"
    )]
    mode: Mode,
    #[arg(long, help = "Write the changes, or publish them for a manifest")]
    apply: bool,
    #[arg(long, help = "Commit message. A manifest needs one with --apply.")]
    message: Option<String>,
}

impl Import {
    fn request(&self) -> ExternalSkillRequest {
        ExternalSkillRequest {
            id: self.id.clone().unwrap_or_else(|| kebab_slug(&self.name)),
            name: self.name.clone(),
            description: self.description.clone(),
            reason: self.reason.clone(),
            repo_url: self.url.clone(),
            revision: self.pin.clone(),
            path: self.path.clone(),
            compatibility: self.compat.clone(),
            target_loadout: self.loadout.clone(),
            mode: match self.mode {
                Mode::AsIs => OverlayMode::AsIs,
                Mode::Patched => OverlayMode::Patched,
                Mode::TenetOverlay => OverlayMode::TenetOverlay,
            },
        }
    }
}

pub(crate) fn import_external(input: Input, options: &Import, out: &mut impl Write) -> Result<()> {
    let is_manifest = is_manifest_path(&input.root) && !input.root.is_dir();
    let manifest = is_manifest
        .then(|| load_manifest(&input.root))
        .transpose()?;
    let message = options.message.as_deref().unwrap_or_default().trim();
    ensure!(
        manifest.is_none() || !options.apply || !message.is_empty(),
        "Add --message to publish the import"
    );
    let snapshot = input.load()?;
    let edits = stage_external_skill(&snapshot, &options.request())?;
    let mut edited = snapshot.clone();
    let mut files = Vec::new();
    for (file, content) in edits {
        let before = snapshot.file(&file).map_or("", |item| &item.content);
        print_diff(&file, before, &content, out)?;
        edited = apply_in_memory_edit(&edited, &file, content);
        files.push(file);
    }
    ensure!(
        edited.stats.error_count <= snapshot.stats.error_count,
        "The import adds errors. No file changed."
    );
    if !options.apply {
        writeln!(out, "Preview only. Add --apply to write the changes.")?;
        return Ok(());
    }
    match manifest {
        Some(manifest) => publish(&manifest, &edited, &files, message, out),
        None => {
            save_files(&edited, &files)?;
            writeln!(out, "Files changed: {}", files.len())?;
            Ok(())
        }
    }
}

fn publish(
    manifest: &WorkspaceManifest,
    edited: &WorkspaceSnapshot,
    files: &[FileId],
    message: &str,
    out: &mut impl Write,
) -> Result<()> {
    let mut sources: BTreeMap<&SourceId, Vec<FileId>> = BTreeMap::new();
    for id in files {
        let file = edited.file(id).context("The import lost a file")?;
        let Some(source) = file.origin.source_id() else {
            bail!("{id} has no source in the manifest");
        };
        sources.entry(source).or_default().push(id.clone());
    }
    for (source, files) in sources {
        let result = publish_changes(manifest, edited, source, &files, message)?;
        let place = [&result.pr_url, &result.commit, &result.branch];
        let place = place.into_iter().flatten().next();
        writeln!(
            out,
            "Published {} files to {source} {}",
            files.len(),
            place.map_or("", String::as_str)
        )?;
    }
    Ok(())
}

fn print_diff(file: &FileId, before: &str, after: &str, out: &mut impl Write) -> Result<()> {
    let (lines, added, removed) = diff_lines(before, after);
    writeln!(out, "{file} +{added} -{removed}")?;
    for line in lines {
        let mark = match line.kind {
            DiffLineKind::Context => continue,
            DiffLineKind::Added => '+',
            DiffLineKind::Removed => '-',
        };
        writeln!(out, "{mark} {}", line.text.trim_end())?;
    }
    Ok(())
}
