use super::{
    cargo::Packages,
    repository::{Globs, Lines, Repository, line_of, violation},
    rust::style_problems,
    symbols::Symbols,
    tables::{self, Table},
};
use awp_core::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Finding {
    pub violation: PolicyViolation,
    pub edge: Option<(String, String)>,
    pub is_in_pack: bool,
}

impl From<PolicyViolation> for Finding {
    fn from(violation: PolicyViolation) -> Self {
        Self {
            violation,
            edge: None,
            is_in_pack: false,
        }
    }
}

pub(super) enum Outcome {
    NotRun(String),
    Broken(String),
    Checked {
        inspected: usize,
        findings: Vec<Finding>,
    },
}

pub(super) struct Link {
    pub from: String,
    pub to: String,
    pub edge: Option<(String, String)>,
    pub file: Option<String>,
    pub line: Option<usize>,
}

pub(super) enum Target<'a> {
    Files(&'a Repository),
    Links(&'a [Link]),
}

pub(super) struct Rule<'a> {
    pub snapshot: &'a WorkspaceSnapshot,
    pub policy: &'a PolicyProjection,
    pub rule: &'a PolicyRule,
}

impl Rule<'_> {
    pub fn missing_check(&self) -> Option<String> {
        let checker = &self.policy.native_checker;
        let is_missing = self.rule.check.is_none();
        is_missing.then(|| format!("No built-in check. Native checker: {checker}."))
    }

    pub fn check(&self, target: &Target<'_>) -> Outcome {
        self.run(target).unwrap_or_else(Outcome::Broken)
    }

    fn run(&self, target: &Target<'_>) -> Result<Outcome, String> {
        let Some(check) = &self.rule.check else {
            return Ok(Outcome::NotRun(self.missing_check().unwrap_or_default()));
        };
        let scope = Globs::new(&self.rule.scope_paths)?;
        let repository = match (check, target) {
            (PolicyCheck::CrateDependencies { table, column, .. }, Target::Links(links)) => {
                let table = tables::find(self.snapshot, self.policy, self.rule, table, column)?;
                return Ok(checked(links.len(), forbidden(links, &table)));
            }
            (_, Target::Links(_)) => {
                let reason = "This check needs files, not an extraction.";
                return Ok(Outcome::NotRun(reason.into()));
            }
            (_, Target::Files(repository)) => repository,
        };
        match check {
            PolicyCheck::AllowedFiles { required, allowed } => {
                allowed_files(repository, &scope, required, allowed)
            }
            PolicyCheck::CrateDependencies { .. } => self.crates(repository, &scope, check),
            PolicyCheck::GlossaryTerms { bindings } => {
                Ok(self.glossary(repository, &scope, bindings))
            }
            PolicyCheck::RustSourceStyle { forbid } => rust_style(repository, &scope, forbid),
        }
    }

    fn crates(
        &self,
        repository: &Repository,
        scope: &Globs,
        check: &PolicyCheck,
    ) -> Result<Outcome, String> {
        let PolicyCheck::CrateDependencies {
            table,
            column,
            complete_table,
            workspace_dependencies,
            workspace_lints,
        } = check
        else {
            return Err("Not a crate check".into());
        };
        let table = tables::find(self.snapshot, self.policy, self.rule, table, column)?;
        let Some(packages) = Packages::read(repository) else {
            return Ok(Outcome::NotRun(
                "No Cargo.toml in the repository root.".into(),
            ));
        };
        let mut findings: Vec<Finding> = packages.problems.into_iter().map(Into::into).collect();
        let names: BTreeSet<_> = packages.members.iter().map(|item| &item.name).collect();
        if *complete_table {
            for (key, row) in table.rows.iter().filter(|(key, _)| !names.contains(key)) {
                let message = format!("The table lists {key}, which is not a workspace crate");
                findings.push(Finding {
                    is_in_pack: true,
                    ..violation(message, table.file.as_str(), row.line).into()
                });
            }
        }
        let members = packages.members.iter();
        let members: Vec<_> = members.filter(|item| scope.covers(&item.file)).collect();
        let mut links = Vec::new();
        for package in &members {
            let mut report = |message: String, line| {
                findings.push(violation(message, &package.file, line).into());
            };
            if *complete_table && !table.rows.contains_key(&package.name) {
                report(format!("{} has no row in the table", package.name), None);
            }
            if *workspace_lints && !package.has_shared_lints {
                report(
                    format!("{} does not use the workspace lints", package.name),
                    None,
                );
            }
            for dependency in &package.dependencies {
                if *workspace_dependencies && !dependency.is_inherited {
                    let message = format!("Declare {} in the workspace", dependency.package);
                    report(message, dependency.line);
                }
            }
            let used = package.dependencies.iter().filter(|item| item.is_member);
            links.extend(used.map(|dependency| Link {
                from: package.name.clone(),
                to: dependency.package.clone(),
                edge: Some((package.name.clone(), dependency.package.clone())),
                file: Some(package.file.clone()),
                line: dependency.line,
            }));
        }
        findings.extend(forbidden(&links, &table));
        if members.is_empty() && findings.is_empty() {
            return Ok(Outcome::NotRun("No crate is in scope.".into()));
        }
        Ok(checked(members.len(), findings))
    }

    fn glossary(
        &self,
        repository: &Repository,
        scope: &Globs,
        bindings: &BTreeMap<String, Vec<String>>,
    ) -> Outcome {
        let symbols: Vec<_> = bindings.values().flatten().collect();
        if symbols.is_empty() {
            return Outcome::NotRun("No term has a code symbol.".into());
        }
        let files: Vec<_> = rust_files(repository, scope).collect();
        if files.is_empty() {
            return Outcome::NotRun("No Rust file is in scope.".into());
        }
        let mut findings = Vec::new();
        let owner = self.rule.origin.as_ref().unwrap_or(&self.policy.id);
        let owner = self.snapshot.policy(owner).unwrap_or(self.policy);
        let pack = self.snapshot.file(&owner.rules_file);
        let mut report = |message: String, text: &str| {
            let line = pack.and_then(|pack| line_of(&pack.content, text));
            findings.push(Finding {
                is_in_pack: true,
                ..violation(message, owner.rules_file.as_str(), line).into()
            });
        };
        for name in bindings.keys() {
            let mut terms = self.snapshot.terms.iter();
            let is_defined = terms.any(|term| {
                (term.symbol == *name || term.id.as_str() == name)
                    && !term.definition.trim().is_empty()
            });
            if !is_defined {
                report(format!("The glossary does not define {name}"), name);
            }
        }
        let known = Symbols::read(repository, scope, &files);
        for symbol in &symbols {
            if let Some(problem) = known.problem(symbol) {
                report(problem, symbol);
            }
        }
        findings.extend(known.problems.into_iter().map(Finding::from));
        checked(symbols.len(), findings)
    }
}

fn checked(inspected: usize, findings: Vec<Finding>) -> Outcome {
    Outcome::Checked {
        inspected,
        findings,
    }
}

fn forbidden(links: &[Link], table: &Table) -> Vec<Finding> {
    let mut findings = Vec::new();
    for link in links {
        let allowed = table.rows.get(&link.from);
        if allowed.is_some_and(|row| row.values.contains(&link.to)) {
            continue;
        }
        let message = match allowed {
            Some(_) => format!("{} must not depend on {}", link.from, link.to),
            None => format!("{} has no row, but it depends on {}", link.from, link.to),
        };
        findings.push(Finding {
            violation: PolicyViolation {
                message,
                file: link.file.clone(),
                line: link.line,
            },
            edge: link.edge.clone(),
            is_in_pack: false,
        });
    }
    findings
}

fn allowed_files(
    repository: &Repository,
    scope: &Globs,
    required: &[String],
    allowed: &[String],
) -> Result<Outcome, String> {
    if required.is_empty() && allowed.is_empty() {
        return Err("Give the check a required or an allowed pattern".into());
    }
    let [required, allowed] = [Globs::new(required)?, Globs::new(allowed)?];
    let paths: Vec<_> = repository
        .paths()
        .filter(|path| scope.covers(path))
        .collect();
    let stored: Vec<_> = paths
        .iter()
        .copied()
        .filter(|path| !repository.is_link(path))
        .collect();
    let mut findings: Vec<Finding> = required
        .unmatched(&stored)
        .map(|pattern| {
            Finding::from(PolicyViolation {
                message: format!("No file matches {pattern}"),
                file: None,
                line: None,
            })
        })
        .collect();
    if !allowed.is_empty() {
        let extra = paths
            .iter()
            .filter(|path| !allowed.matches(path) && !required.matches(path));
        findings.extend(extra.map(|path| {
            let message = "No allowed pattern matches this file";
            Finding::from(violation(message, path, None))
        }));
    }
    if paths.is_empty() && findings.is_empty() {
        return Ok(Outcome::NotRun("No file is in scope.".into()));
    }
    Ok(checked(paths.len(), findings))
}

fn rust_files<'a>(repository: &'a Repository, scope: &'a Globs) -> impl Iterator<Item = &'a str> {
    repository
        .paths()
        .filter(|path| path.ends_with(".rs") && scope.covers(path))
}

fn rust_style(
    repository: &Repository,
    scope: &Globs,
    forbid: &[RustStyleRule],
) -> Result<Outcome, String> {
    if forbid.is_empty() {
        return Err("Name at least one style to forbid".into());
    }
    let mut findings = Vec::new();
    let mut inspected = 0;
    for path in rust_files(repository, scope) {
        inspected += 1;
        match repository.text(path) {
            Ok(text) => {
                let lines = Lines::new(&text);
                for (rule, start) in style_problems(&text, forbid) {
                    let message = match rule {
                        RustStyleRule::Comments => "Remove the comment",
                        RustStyleRule::LintOverrides => "Remove the lint override",
                    };
                    let line = Some(lines.at(start));
                    findings.push(violation(message, path, line).into());
                }
            }
            Err(problem) => findings.push(problem.into()),
        }
    }
    if inspected == 0 {
        return Ok(Outcome::NotRun("No Rust file is in scope.".into()));
    }
    Ok(checked(inspected, findings))
}
