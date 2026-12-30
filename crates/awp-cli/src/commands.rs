use crate::{
    input::{Input, sync_manifest},
    scope::{ScopeFilter, Selection},
};
use anyhow::{Result, bail};
use awp_core::*;
use awp_remote::load_manifest;
use awp_workspace::*;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    path::Path,
};

pub(crate) fn check(
    input: Input,
    scopes: &[ScopeFilter],
    json: bool,
    out: &mut impl Write,
) -> Result<()> {
    let mut snapshot = input.load()?;
    let selection = Selection::union(scopes, &snapshot)?;
    let mut tracked = tracked(&snapshot, selection.as_ref());
    if let Some(selection) = &selection {
        narrow(&mut snapshot, selection);
    }
    let guards: Vec<_> = snapshot
        .guards
        .iter()
        .filter(|guard| {
            selection
                .as_ref()
                .is_none_or(|scope| scope.files.contains(&guard.span.file))
        })
        .collect();
    let omitted_guards: Vec<_> = guards
        .iter()
        .filter(|g| g.status.approval_group() != ApprovalGroup::InForce)
        .collect();
    if !guards.is_empty() {
        tracked.insert("approved_guards", guards.len() - omitted_guards.len());
    }
    let today = today_utc();
    let selected = |id: &AnyEntityId| {
        selection
            .as_ref()
            .is_none_or(|selection| snapshot.symbol(id).is_some_and(|s| selection.holds(s)))
    };
    let mut reminders = collect_review_reminders(&snapshot, &today);
    reminders.retain(|r| selected(&r.id));
    let mut retirements = software_patch_findings(&snapshot, &today, None);
    retirements.retain(|r| selected(&r.id.clone().into()));
    let omissions = omissions(&snapshot, selection.as_ref());
    if json {
        let mut omitted: BTreeMap<&str, Vec<&str>> = omissions
            .map(|s| {
                (
                    s.relative_path.as_str(),
                    s.omitted_not_approved
                        .iter()
                        .map(PrincipleId::as_str)
                        .collect(),
                )
            })
            .collect();
        for guard in omitted_guards {
            omitted
                .entry(guard.span.file.as_str())
                .or_default()
                .push(guard.id.as_str());
        }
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
            &json!({
                "stats": snapshot.stats,
                "counts": tracked,
                "diagnostics": diagnostics,
                "omitted_not_approved": omitted,
                "review_reminders":reminders, "software_patch_findings":retirements,
            }),
        )?;
    } else {
        print_diagnostics(&snapshot, out)?;
        for r in reminders {
            writeln!(out, "Review overdue  {}  {}", r.id, r.review_by)?;
        }
        for r in retirements {
            writeln!(out, "Ready to retire  {}  {:?}", r.id, r.reason)?;
        }
        print_omissions(omissions, out)?;
        for guard in omitted_guards {
            writeln!(
                out,
                "{}  Left out: not approved  {}",
                guard.span.file, guard.id
            )?;
        }
        let stats = snapshot.stats;
        writeln!(
            out,
            "{} files, {} errors, {} warnings",
            stats.file_count, stats.error_count, stats.warning_count
        )?;
        let tracked = tracked.iter().filter(|(_, count)| **count > 0);
        let tracked: Vec<_> = tracked
            .map(|(name, count)| format!("{}: {count}", name.replace('_', " ")))
            .collect();
        if !tracked.is_empty() {
            writeln!(out, "{}", tracked.join(", "))?;
        }
    }
    match snapshot.stats.error_count {
        0 => Ok(()),
        count => bail!("The workspace has errors. Count: {count}"),
    }
}

fn tracked(
    snapshot: &WorkspaceSnapshot,
    selection: Option<&Selection>,
) -> BTreeMap<&'static str, usize> {
    let count = |kind| {
        let symbols = snapshot.symbols.iter().filter(|item| item.kind == kind);
        symbols
            .filter(|item| selection.is_none_or(|selection| selection.holds(item)))
            .count()
    };
    let external = snapshot.overlays.iter().filter(|item| {
        selection.is_none_or(|selection| {
            selection.files.contains(&item.span.file) || selection.skills.contains(&item.target)
        })
    });
    [
        ("visions", count(SymbolKind::Vision)),
        ("decisions", count(SymbolKind::Decision)),
        ("external_skills", external.count()),
    ]
    .into()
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
    let manifest = load_manifest(manifest)?;
    let snapshot = manifest.snapshot(&sync_manifest(&manifest)?)?;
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

fn omissions<'a>(
    snapshot: &'a WorkspaceSnapshot,
    selection: Option<&'a Selection>,
) -> impl Iterator<Item = &'a CompiledSkill> {
    snapshot.compiled_skills.iter().filter(move |skill| {
        !skill.omitted_not_approved.is_empty()
            && selection.is_none_or(|scope| scope.skills.contains(&skill.skill_id))
            && is_compiled(snapshot, skill)
    })
}

fn print_omissions<'a>(
    skills: impl Iterator<Item = &'a CompiledSkill>,
    out: &mut impl Write,
) -> Result<()> {
    for skill in skills {
        for id in &skill.omitted_not_approved {
            writeln!(out, "{}  Left out: not approved  {id}", skill.relative_path)?;
        }
    }
    Ok(())
}

pub(crate) fn compile(
    input: Input,
    dir: Option<&Path>,
    target: Option<&str>,
    check: bool,
    out: &mut impl Write,
) -> Result<()> {
    let (snapshot, manifest) = input.load_with_manifest()?;
    if snapshot.stats.error_count > 0 {
        print_diagnostics(&snapshot, out)?;
    }
    let resolved;
    let dir = if let Some(dir) = dir {
        dir
    } else {
        resolved = awp_remote::resolve_compile_target(&snapshot, manifest.as_ref(), target)?;
        &resolved
    };
    if check {
        return drift(&snapshot, dir, out);
    }
    let report = compile_to_dir(&snapshot, dir)?;
    print_omissions(omissions(&snapshot, None), &mut std::io::stderr().lock())?;
    for path in report.written {
        writeln!(out, "{}", path.display())?;
    }
    Ok(())
}

fn drift(snapshot: &WorkspaceSnapshot, dir: &Path, out: &mut impl Write) -> Result<()> {
    let report = check_drift(snapshot, dir)?;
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

pub(crate) fn graph(input: Input, scopes: &[ScopeFilter], out: &mut impl Write) -> Result<()> {
    let snapshot = input.load()?;
    let mut graph = awp_lang::compile_graph_json(&snapshot);
    if let Some(selection) = Selection::union(scopes, &snapshot)? {
        let symbols = snapshot.symbols.iter().filter(|item| selection.holds(item));
        let mut kept: BTreeSet<_> = symbols.map(|item| item.id.to_string()).collect();
        let touches = |edge: &Value| {
            ["from", "to"].map(|end| edge[end].as_str().unwrap_or_default().to_owned())
        };
        let own = kept.clone();
        if let Some(edges) = graph["edges"].as_array_mut() {
            edges.retain(|edge| touches(edge).iter().any(|id| own.contains(id)));
            kept.extend(edges.iter().flat_map(touches));
        }
        if let Some(nodes) = graph["nodes"].as_array_mut() {
            nodes.retain(|node| node["id"].as_str().is_some_and(|id| kept.contains(id)));
        }
    }
    print_json(out, &graph)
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
    for patch in &report.ready_to_retire {
        writeln!(out, "Ready to retire  {patch}")?;
    }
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
    scopes: &[ScopeFilter],
    json: bool,
    out: &mut impl Write,
) -> Result<()> {
    let snapshot = input.load()?;
    let mut report = awp_workspace::measure(&snapshot);
    if let Some(selection) = Selection::union(scopes, &snapshot)? {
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
        let scope = if profile.add_ons.is_empty() {
            ""
        } else {
            " (loadout skills only)"
        };
        writeln!(out, "{}  always-on {budget}{scope}", profile.profile_id)?;
        if !profile.add_ons.is_empty() {
            writeln!(out, "  Direct add-ons: {}", profile.add_ons.join(", "))?;
        }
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
    let declared = info.span.as_ref().map_or("-".to_owned(), at);
    writeln!(out, "{declared} declaration {}", info.id)?;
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

pub(crate) fn single<'a>(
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

pub(crate) fn print_json(out: &mut impl Write, value: &Value) -> Result<()> {
    serde_json::to_writer_pretty(&mut *out, value)?;
    writeln!(out)?;
    Ok(())
}
