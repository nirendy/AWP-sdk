use crate::{commands::print_json, input::Input};
use anyhow::{Context, Result, anyhow, bail};
use awp_core::*;
use awp_workspace::run_selected_policies;
use serde_json::json;
use std::{io::Write, path::Path};

pub(crate) fn list(input: Input, json: bool, out: &mut impl Write) -> Result<()> {
    let snapshot = input.load()?;
    if json {
        return print_json(out, &json!(snapshot.policies));
    }
    for p in &snapshot.policies {
        writeln!(
            out,
            "{}  {}  {}  {} expected outcomes (not executed here)",
            p.id,
            p.title,
            p.native_checker,
            p.test_cases.len()
        )?;
        for base in &p.extends {
            writeln!(out, "  Extends  {base}")?;
        }
        for loadout in &p.shared_in_loadouts {
            writeln!(out, "  {loadout}")?;
        }
        for rule in &p.rules {
            writeln!(
                out,
                "  {}  {:?}  {:?}  {}",
                rule.id, rule.enforcement, rule.status, rule.description
            )?;
            if let Some(origin) = &rule.origin {
                writeln!(out, "    From  {origin}")?;
            }
            for change in &rule.overrides {
                writeln!(out, "    Changed by  {}", change.by)?;
            }
        }
        let excluded = p.excluded_rules();
        let inherited = p.inherited.iter();
        for item in inherited.filter(|known| excluded.contains(known.item.as_str())) {
            writeln!(out, "  Excluded  {}  {}", item.item, item.from)?;
        }
    }
    Ok(())
}

pub(crate) fn run(
    input: Input,
    repository: Option<&Path>,
    names: &[String],
    json: bool,
    out: &mut impl Write,
) -> Result<()> {
    let root = input.root.clone();
    let repository = repository
        .or(root.is_dir().then_some(root.as_path()))
        .context("Give --repo with a manifest")?;
    let snapshot = input.load()?;
    let selected = names
        .iter()
        .map(|name| {
            resolve_policy(&snapshot.policies, &ModuleId::new("catalog"), name)
                .map_err(|code| anyhow!(awp_lang::diagnostic_message(&code)))
        })
        .collect::<Result<Vec<_>>>()?;
    let report = run_selected_policies(&snapshot, repository, &selected)?;
    if json {
        print_json(out, &json!(report))?;
    } else {
        print(&report, out)?;
    }
    match report.failures() {
        0 => Ok(()),
        1 => bail!("1 policy failure"),
        count => bail!("{count} policy failures"),
    }
}

fn print(report: &PolicyRunReport, out: &mut impl Write) -> Result<()> {
    writeln!(out, "Repository  {}", report.root)?;
    for problem in &report.problems {
        writeln!(out, "FAIL  {}", evidence(problem))?;
    }
    for (base, heirs) in &report.replaced {
        let heirs: Vec<_> = heirs.iter().map(PolicyId::as_str).collect();
        writeln!(out, "Replaced  {base} by {}", heirs.join(", "))?;
    }
    writeln!(out, "Rules ({})", report.rules.len())?;
    for item in &report.rules {
        let label = match &item.result {
            PolicyRunState::Violation { .. } if !item.blocking => "WARN",
            result => label(result),
        };
        writeln!(out, "{label:7}  {}/{}", item.policy_id, item.rule_id)?;
        if let Some(origin) = &item.origin {
            writeln!(out, "         From  {origin}")?;
        }
        detail(&item.result, out)?;
    }
    writeln!(out, "Fixtures ({})", report.fixtures.len())?;
    for item in &report.fixtures {
        let label = match &item.result {
            PolicyRunState::NotRun { .. } => "NOT RUN",
            _ if item.verified => "PASS",
            _ => "FAIL",
        };
        let name = &item.name;
        writeln!(
            out,
            "{label:7}  {}/{}  {name}",
            item.policy_id, item.rule_id
        )?;
        if label == "FAIL" {
            let line = item.line.map_or(String::new(), |line| format!(":{line}"));
            let expected = item.expected;
            writeln!(out, "         {}{line}  Expected {expected:?}", item.file)?;
        }
        if !item.verified {
            detail(&item.result, out)?;
        }
    }
    let [failures, not_run] = [report.failures(), report.not_run()];
    writeln!(out, "Failures: {failures}   Not run: {not_run}")?;
    Ok(())
}

fn label(result: &PolicyRunState) -> &'static str {
    match result {
        PolicyRunState::Pass { .. } => "PASS",
        PolicyRunState::Violation { .. } => "FAIL",
        PolicyRunState::NotRun { .. } => "NOT RUN",
    }
}

fn detail(result: &PolicyRunState, out: &mut impl Write) -> Result<()> {
    match result {
        PolicyRunState::Pass { inspected } => writeln!(out, "         Checked {inspected}")?,
        PolicyRunState::NotRun { reason } => writeln!(out, "         {reason}")?,
        PolicyRunState::Violation { violations } => {
            for violation in violations {
                writeln!(out, "         {}", evidence(violation))?;
            }
        }
    }
    Ok(())
}

fn evidence(violation: &PolicyViolation) -> String {
    let message = &violation.message;
    match (&violation.file, violation.line) {
        (Some(file), Some(line)) => format!("{file}:{line}  {message}"),
        (Some(file), None) => format!("{file}  {message}"),
        _ => message.clone(),
    }
}
