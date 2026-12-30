use crate::{
    input::{Input, sync_manifest},
    scope::{ScopeFilter, Selection},
};
use anyhow::{Result, bail};
use awp_core::*;
use awp_remote::load_manifest;
use awp_workspace::*;
use serde_json::json;
use std::{io::Write, path::Path};

pub(crate) fn check(
    input: Input,
    scope: &ScopeFilter,
    json: bool,
    out: &mut impl Write,
) -> Result<()> {
    let mut snapshot = input.load()?;
    if let Some(selection) = scope.select(&snapshot)? {
        narrow(&mut snapshot, &selection);
    }
    if json {
        let diagnostics: Vec<_> = snapshot
            .diagnostics
            .iter()
            .map(|item| {
                json!({
                    "severity": item.severity,
                    "message": awp_lang::diagnostic_message(&item.code),
                    "code": item.code,
                    "span": item.span,
                    "quick_fix": item.quick_fix,
                })
            })
            .collect();
        print_json(
            out,
            &json!({"stats": snapshot.stats, "diagnostics": diagnostics}),
        )?;
    } else {
        print_diagnostics(&snapshot, out)?;
        let stats = snapshot.stats;
        writeln!(
            out,
            "{} files, {} errors, {} warnings",
            stats.file_count, stats.error_count, stats.warning_count
        )?;
    }
    match snapshot.stats.error_count {
        0 => Ok(()),
        count => bail!("The workspace has errors. Count: {count}"),
    }
}

fn narrow(snapshot: &mut WorkspaceSnapshot, selection: &Selection) {
    snapshot
        .diagnostics
        .retain(|item| selection.files.contains(&item.span.file));
    let count = |severity| {
        let diagnostics = snapshot.diagnostics.iter();
        diagnostics.filter(|item| item.severity == severity).count()
    };
    let mut stats = WorkspaceStats {
        file_count: selection.files.len(),
        error_count: count(DiagnosticSeverity::Error),
        warning_count: count(DiagnosticSeverity::Warning),
        ..WorkspaceStats::default()
    };
    for skill in &snapshot.compiled_skills {
        if skill.loadout_id.is_none() && selection.skills.contains(&skill.skill_id) {
            stats.total_trigger_tokens += skill.budget.trigger_tokens;
            stats.total_body_tokens += skill.budget.body_tokens;
        }
    }
    snapshot.stats = stats;
}

pub(crate) fn sync(manifest: &Path, json: bool, out: &mut impl Write) -> Result<()> {
    let snapshot = load_federated(&sync_manifest(&load_manifest(manifest)?)?)?;
    let shared = |scope: &Scope| *scope == Scope::Global;
    let symbols = snapshot
        .symbols
        .iter()
        .filter(|item| item.kind != SymbolKind::Module && shared(&item.scope));
    let documents = snapshot.documents.iter().filter(|item| shared(&item.scope));
    let counts = [
        ("global_items", symbols.count() + documents.count()),
        ("projects", snapshot.projects.len()),
        ("advisers", snapshot.advisers.len()),
        ("loadouts", snapshot.loadouts.len()),
        ("skills", snapshot.skills.len()),
        ("documents", snapshot.documents.len()),
        ("diagnostics", snapshot.diagnostics.len()),
    ];
    if json {
        let counts: serde_json::Map<_, _> = counts
            .iter()
            .map(|(name, count)| ((*name).to_owned(), json!(count)))
            .collect();
        print_json(
            out,
            &json!({"sources": snapshot.remote_sources, "counts": counts}),
        )?;
    } else {
        for source in &snapshot.remote_sources {
            let (state, detail) = match &source.state {
                SyncState::Idle => ("idle", ""),
                SyncState::Syncing => ("syncing", ""),
                SyncState::Connected => ("connected", ""),
                SyncState::Offline { detail } => ("offline", detail.as_str()),
            };
            let revision = source.revision.as_deref().unwrap_or("-");
            writeln!(
                out,
                "{state:<9}  {}  revision {revision}  {} files",
                source.id, source.file_count
            )?;
            if !detail.is_empty() {
                writeln!(out, "  {detail}")?;
            }
        }
        for (name, count) in counts {
            writeln!(out, "{}: {count}", name.replace('_', " "))?;
        }
    }
    let offline: Vec<_> = snapshot
        .remote_sources
        .iter()
        .filter(|source| matches!(source.state, SyncState::Offline { .. }))
        .map(|source| source.id.as_str())
        .collect();
    if !offline.is_empty() {
        bail!("Offline sources: {}", offline.join(", "));
    }
    Ok(())
}

pub(crate) fn compile(input: Input, dir: &Path, out: &mut impl Write) -> Result<()> {
    let snapshot = compilable(input, out)?;
    for path in compile_to_dir(&snapshot, dir)?.written {
        writeln!(out, "{}", path.display())?;
    }
    Ok(())
}

pub(crate) fn drift(input: Input, dir: &Path, out: &mut impl Write) -> Result<()> {
    let report = check_drift(&compilable(input, out)?, dir)?;
    for entry in &report.entries {
        let state = match entry.state {
            DriftState::Missing => "missing",
            DriftState::Changed => "changed",
            DriftState::Orphaned => "orphaned",
        };
        writeln!(out, "{state} {}", entry.relative_path)?;
    }
    if !report.is_clean() {
        bail!("{} differs from the source", dir.display());
    }
    writeln!(out, "{} matches the source", dir.display())?;
    Ok(())
}

pub(crate) fn graph(input: Input, out: &mut impl Write) -> Result<()> {
    let snapshot = input.load()?;
    print_json(out, &awp_lang::compile_graph_json(&snapshot))
}

pub(crate) fn what_if(input: Input, query: &str, json: bool, out: &mut impl Write) -> Result<()> {
    let snapshot = input.load()?;
    let info = single(&snapshot, query, Some(SymbolKind::Premise))?;
    let AnyEntityId::Premise(id) = &info.id else {
        bail!("{query} is a {}. Expected a premise.", info.kind);
    };
    let report = awp_lang::what_if_false(&snapshot, id);
    if json {
        return print_json(out, &json!(report));
    }
    writeln!(out, "If {id} is false")?;
    for (severity, title, count) in [
        (ImpactSeverity::Falls, "Falls", report.falls_count),
        (ImpactSeverity::Weakened, "Weakened", report.weakened_count),
    ] {
        writeln!(out, "\n{title} ({count})")?;
        for item in report.items.iter().filter(|item| item.severity == severity) {
            let path: Vec<_> = item.path.iter().map(AnyEntityId::as_str).collect();
            writeln!(out, "  {}  via {}", item.id, path.join(" -> "))?;
        }
    }
    Ok(())
}

pub(crate) fn measure(
    input: Input,
    scope: &ScopeFilter,
    json: bool,
    out: &mut impl Write,
) -> Result<()> {
    let snapshot = input.load()?;
    let mut report = awp_workspace::measure(&snapshot);
    if let Some(selection) = scope.select(&snapshot)? {
        report
            .skills
            .retain(|item| selection.skills.contains(&item.skill_id));
        report
            .profiles
            .retain(|item| selection.profiles.contains(&item.profile_id));
    }
    if json {
        return print_json(out, &json!(report));
    }
    writeln!(out, "grade  trigger  body  total  skill")?;
    for skill in &report.skills {
        let TokenBudget {
            trigger_tokens,
            body_tokens,
            total_tokens,
        } = skill.budget;
        writeln!(
            out,
            "{:<5?}  {trigger_tokens:>7}  {body_tokens:>4}  {total_tokens:>5}  {}",
            skill.grade, skill.skill_id
        )?;
    }
    for profile in &report.profiles {
        let used = profile.always_on_tokens;
        let budget = match profile.limit_tokens {
            Some(limit) if used > limit => format!("{used}/{limit} over budget"),
            Some(limit) => format!("{used}/{limit} within budget"),
            None => format!("{used} no budget"),
        };
        writeln!(out, "{}  always-on {budget}", profile.profile_id)?;
    }
    Ok(())
}

pub(crate) fn refs(input: Input, query: &str, json: bool, out: &mut impl Write) -> Result<()> {
    let snapshot = input.load()?;
    let info = single(&snapshot, query, None)?;
    let references = find_references(&snapshot, &info.id, false);
    if json {
        return print_json(
            out,
            &json!({"symbol": info, "declaration": info.span, "references": references}),
        );
    }
    writeln!(out, "{} declaration {}", at(&info.span), info.id)?;
    for span in &references {
        writeln!(out, "{} reference", at(span))?;
    }
    Ok(())
}

pub(crate) fn rename(
    input: Input,
    query: &str,
    name: &str,
    apply: bool,
    out: &mut impl Write,
) -> Result<()> {
    let snapshot = input.load()?;
    let info = single(&snapshot, query, None)?;
    let edits = plan_rename(&snapshot, &info.id, name)?;
    for edit in &edits {
        writeln!(
            out,
            "{} {} -> {}",
            at(&edit.span),
            info.symbol,
            edit.new_text
        )?;
    }
    if !apply {
        writeln!(out, "Preview only. Add --apply to write the changes.")?;
        return Ok(());
    }
    let renamed = apply_edits(&snapshot, &edits)?;
    if renamed.stats.error_count > snapshot.stats.error_count {
        bail!("The rename adds errors. No file changed.");
    }
    let mut files: Vec<_> = edits.into_iter().map(|edit| edit.file).collect();
    files.sort();
    files.dedup();
    save_files(&renamed, &files)?;
    writeln!(out, "Files changed: {}", files.len())?;
    Ok(())
}

fn compilable(input: Input, out: &mut impl Write) -> Result<WorkspaceSnapshot> {
    let snapshot = input.load()?;
    if snapshot.stats.error_count > 0 {
        print_diagnostics(&snapshot, out)?;
    }
    Ok(snapshot)
}

fn single<'a>(
    snapshot: &'a WorkspaceSnapshot,
    query: &str,
    kind: Option<SymbolKind>,
) -> Result<&'a SymbolInfo> {
    let found = resolve_symbol(snapshot, query);
    let preferred: Vec<_> = found
        .iter()
        .copied()
        .filter(|info| kind.is_none_or(|kind| info.kind == kind))
        .collect();
    let candidates = if preferred.is_empty() {
        found
    } else {
        preferred
    };
    match candidates[..] {
        [] => bail!("No declaration for {query}"),
        [info] => Ok(info),
        _ => {
            let ids: Vec<_> = candidates.iter().map(|info| info.id.as_str()).collect();
            bail!("{query} is ambiguous. Use one of: {}", ids.join(", "))
        }
    }
}

fn print_diagnostics(snapshot: &WorkspaceSnapshot, out: &mut impl Write) -> Result<()> {
    for item in &snapshot.diagnostics {
        let severity = match item.severity {
            DiagnosticSeverity::Error => "error",
            DiagnosticSeverity::Warning => "warning",
            DiagnosticSeverity::Info => "info",
        };
        let message = awp_lang::diagnostic_message(&item.code);
        writeln!(out, "{} {severity}: {message}", at(&item.span))?;
    }
    Ok(())
}

fn at(span: &Span) -> String {
    format!("{}:{}:{}", span.file, span.start_line, span.start_col)
}

fn print_json(out: &mut impl Write, value: &serde_json::Value) -> Result<()> {
    serde_json::to_writer_pretty(&mut *out, value)?;
    writeln!(out)?;
    Ok(())
}
