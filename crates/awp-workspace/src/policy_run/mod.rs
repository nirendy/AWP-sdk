mod cargo;
mod checks;
mod fixtures;
mod repository;
mod rust;
mod symbols;
mod tables;

use crate::{ingest::is_policy, load::directory};
use anyhow::{Result, ensure};
use awp_core::*;
use checks::{Outcome, Rule, Target};
use repository::Repository;
use std::{
    collections::{BTreeMap, btree_map::Entry},
    path::{Path, PathBuf},
};

pub fn run_policies(snapshot: &WorkspaceSnapshot, root: &Path) -> Result<PolicyRunReport> {
    run_selected_policies(snapshot, root, &[])
}

pub fn run_selected_policies(
    snapshot: &WorkspaceSnapshot,
    root: &Path,
    selected: &[PolicyId],
) -> Result<PolicyRunReport> {
    let root = directory(root)?;
    for id in selected {
        ensure!(snapshot.policy(id).is_some(), "Unknown policy {id}");
    }
    let problems = problems(snapshot, selected);
    ensure!(
        !snapshot.policies.is_empty() || !problems.is_empty(),
        "No policy packs in this workspace"
    );
    let mut report = PolicyRunReport {
        root: root.display().to_string(),
        problems,
        ..PolicyRunReport::default()
    };
    let mut repositories: BTreeMap<PathBuf, Repository> = BTreeMap::new();
    for policy in &snapshot.policies {
        if !selected.is_empty() && !selected.contains(&policy.id) {
            continue;
        }
        match fixtures::run(snapshot, policy) {
            Ok(results) => report.fixtures.extend(results),
            Err(problem) => report.problems.push(problem),
        }
        let place = home(snapshot, policy, &root);
        let heirs = heirs(snapshot, policy, &root);
        if selected.is_empty() && !heirs.is_empty() {
            report.replaced.insert(policy.id.clone(), heirs);
            continue;
        }
        let prefix = place.strip_prefix(&root)?;
        let prefix = crate::load::posix(prefix)?;
        let repository = match repositories.entry(place.clone()) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(open) => open.insert(Repository::open(&place)?),
        };
        for rule in &policy.rules {
            let is_blocking = rule.is_blocking();
            let checked = Rule {
                snapshot,
                policy,
                rule,
            };
            let outcome = if rule.status.approval_group() == ApprovalGroup::Retired {
                Outcome::NotRun("The rule is retired.".into())
            } else {
                checked.check(&Target::Files(repository))
            };
            report.rules.push(PolicyRuleResult {
                policy_id: policy.id.clone(),
                rule_id: rule.id.clone(),
                origin: rule.origin.clone(),
                description: rule.description.clone(),
                enforcement: rule.enforcement,
                blocking: is_blocking,
                result: state(outcome, &checked, &prefix),
            });
        }
    }
    Ok(report)
}

fn state(outcome: Outcome, rule: &Rule<'_>, prefix: &str) -> PolicyRunState {
    match outcome {
        Outcome::NotRun(reason) => PolicyRunState::NotRun { reason },
        Outcome::Broken(message) => PolicyRunState::Violation {
            violations: vec![PolicyViolation {
                message,
                file: Some(rule.policy.rules_file.to_string()),
                line: None,
            }],
        },
        Outcome::Checked {
            inspected,
            findings,
        } if findings.is_empty() => PolicyRunState::Pass { inspected },
        Outcome::Checked { findings, .. } => PolicyRunState::Violation {
            violations: findings
                .into_iter()
                .map(|finding| {
                    let mut violation = finding.violation;
                    if let Some(file) = violation.file.as_mut()
                        && !finding.is_in_pack
                        && !prefix.is_empty()
                    {
                        *file = format!("{prefix}/{file}");
                    }
                    violation
                })
                .collect(),
        },
    }
}

fn home(snapshot: &WorkspaceSnapshot, policy: &PolicyProjection, root: &Path) -> PathBuf {
    let file = snapshot
        .file(&policy.file)
        .map(|file| Path::new(&file.path));
    let mut folders = file.into_iter().flat_map(Path::ancestors);
    folders
        .find(|folder| folder.ends_with(".github/projections"))
        .and_then(|folder| folder.parent()?.parent())
        .filter(|folder| folder.starts_with(root))
        .unwrap_or(root)
        .to_owned()
}

fn heirs(snapshot: &WorkspaceSnapshot, base: &PolicyProjection, root: &Path) -> Vec<PolicyId> {
    let is_heir = |policy: &&PolicyProjection| {
        policy.extends.contains(&base.id)
            && policy.id != base.id
            && home(snapshot, policy, root) == home(snapshot, base, root)
            && (policy.scope == base.scope
                || matches!(policy.scope, Scope::Workspace | Scope::Global))
    };
    let heirs = snapshot.policies.iter().filter(is_heir);
    heirs.map(|policy| policy.id.clone()).collect()
}

fn lineage<'a>(
    snapshot: &'a WorkspaceSnapshot,
    selected: &'a [PolicyId],
) -> Vec<&'a PolicyProjection> {
    let mut found: Vec<&PolicyProjection> = Vec::new();
    let mut pending: Vec<_> = selected.iter().collect();
    while let Some(id) = pending.pop() {
        if let Some(policy) = snapshot.policy(id)
            && !found.iter().any(|known| known.id == policy.id)
        {
            pending.extend(&policy.extends);
            found.push(policy);
        }
    }
    found
}

fn problems(snapshot: &WorkspaceSnapshot, selected: &[PolicyId]) -> Vec<PolicyViolation> {
    let lineage = lineage(snapshot, selected);
    let is_problem = |item: &&Diagnostic| {
        let file = &item.span.file;
        let is_chosen = selected.is_empty()
            || lineage.iter().any(|policy| {
                policy.file == *file
                    || policy.rules_file == *file
                    || policy.tests_file.as_ref() == Some(file)
            });
        is_chosen && is_pack_problem(snapshot, item)
    };
    let found = snapshot.diagnostics.iter().filter(is_problem);
    found
        .map(|item| PolicyViolation {
            message: awp_lang::diagnostic_message(&item.code),
            file: Some(item.span.file.to_string()),
            line: Some(item.span.start_line),
        })
        .collect()
}

pub(crate) fn is_pack_problem(snapshot: &WorkspaceSnapshot, item: &Diagnostic) -> bool {
    let file = &item.span.file;
    let is_tenet = |symbol: &String| {
        let policies = snapshot.policies.iter();
        let mut rules = policies
            .filter(|policy| policy.rules_file == *file)
            .flat_map(|policy| &policy.rules);
        rules.any(|rule| rule.tenets.contains(symbol))
    };
    is_policy(file.as_str())
        && match &item.code {
            DiagnosticCode::SyntaxError { .. } | DiagnosticCode::CycleDetected { .. } => true,
            DiagnosticCode::UnresolvedSymbol { symbol }
            | DiagnosticCode::DuplicateSymbol { symbol } => !is_tenet(symbol),
            _ => false,
        }
}
