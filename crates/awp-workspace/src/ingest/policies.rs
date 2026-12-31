use super::{read, source_module};
use awp_core::*;
use serde::Deserialize;
use serde_yaml_ng::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

pub(crate) const INVALID_RULE_ID: &str = "Missing or duplicate policy rule ID";

pub(crate) fn is_policy(path: &str) -> bool {
    let mut parts = path.rsplit('/');
    let Some(name) = parts.next() else {
        return false;
    };
    let parent = parts.next();
    matches!(name, "policy-rules.yaml" | "policy-rules.yml")
        || (parent == Some("policies") && (name.ends_with(".yaml") || name.ends_with(".yml")))
        || (matches!(name, "projection.json" | "rules.yaml" | "rules.test.yaml")
            && parts.next() == Some("projections")
            && parts.next() == Some(".github"))
}

#[derive(Default, Deserialize)]
struct Header {
    id: Option<String>,
    title: Option<String>,
    native_checker: Option<String>,
    scope: Option<Scope>,
    #[serde(default)]
    extends: Value,
    #[serde(default)]
    exclude_rules: Vec<String>,
    #[serde(default)]
    override_rules: Vec<PolicyRuleOverride>,
}

#[derive(Deserialize)]
struct Rules {
    #[serde(flatten)]
    header: Header,
    rules: Option<Vec<Value>>,
    #[serde(default)]
    test_cases: Vec<PolicyTestCase>,
    #[serde(default)]
    tables: Value,
}

#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    expect: BTreeMap<String, Expectation>,
}

#[derive(Deserialize)]
struct Expectation {
    outcome: PolicyOutcome,
}

fn parse<T: serde::de::DeserializeOwned>(
    file: &SourceFile,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<T> {
    let root = if file.id.as_str().ends_with(".json") {
        read::json(file, diagnostics)?
    } else {
        read::yaml(file, diagnostics)?
    };
    serde_yaml_ng::from_value(root)
        .map_err(|error| invalid(file, diagnostics, error.to_string()))
        .ok()
}

fn invalid(file: &SourceFile, diagnostics: &mut Vec<Diagnostic>, detail: String) {
    diagnostics.push(read::warning(
        file,
        0..0,
        DiagnosticCode::SyntaxError { detail },
    ));
}

fn read_rule(
    file: &SourceFile,
    mut raw: Value,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<PolicyRule, serde_yaml_ng::Error> {
    let written = raw.as_mapping_mut().and_then(|raw| raw.remove("check"));
    let table = raw.get("only").and_then(crate_table);
    let mut rule: PolicyRule = serde_yaml_ng::from_value(raw)?;
    rule.origin = None;
    rule.table_owner = None;
    rule.overrides.clear();
    rule.resolved_tenets.clear();
    rule.check = match written {
        Some(check) => serde_yaml_ng::from_value(check)
            .map_err(|error| {
                let detail = format!("Invalid check in {}. {error}", rule.id);
                let range = find(file, &rule.id);
                let code = DiagnosticCode::SyntaxError { detail };
                diagnostics.push(read::warning(file, range, code));
            })
            .ok(),
        None => table,
    };
    Ok(rule)
}

fn crate_table(only: &Value) -> Option<PolicyCheck> {
    let [allow] = read::items(only, "allow") else {
        return None;
    };
    let from = only.get("scope")?.get("from")?;
    let to = allow.get("to")?;
    let is_plain = |value: &Value, count| value.as_mapping().is_some_and(|map| map.len() == count);
    let [column] = &read::strings(to, "columns")[..] else {
        return None;
    };
    let is_crate_table = read::text(from, &["kind"]) == Some("crate")
        && read::text(to, &["missing"]) == Some("violation")
        && is_plain(from, 1)
        && is_plain(allow, 1)
        && is_plain(to, 3);
    is_crate_table.then_some(PolicyCheck::CrateDependencies {
        table: read::text(to, &["table"])?.into(),
        column: column.clone(),
        complete_table: false,
        workspace_dependencies: false,
        workspace_lints: false,
    })
}

fn find(file: &SourceFile, text: &str) -> Range<usize> {
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_');
    let content = &file.content;
    let mut places = content.match_indices(text).map(|(start, _)| start);
    let place = places.find(|&start| {
        !content[..start].ends_with(is_part) && !content[start + text.len()..].starts_with(is_part)
    });
    place.map_or(0..0, |start| start..start + text.len())
}

fn place<'a>(files: [&'a SourceFile; 2], text: &str) -> (&'a SourceFile, Range<usize>) {
    let found = files.map(|file| (file, find(file, text)));
    let [first, second] = found;
    if first.1.is_empty() && !second.1.is_empty() {
        second
    } else {
        first
    }
}

#[derive(Default)]
struct Pending {
    bases: BTreeMap<usize, Vec<String>>,
    tables: BTreeMap<usize, Vec<String>>,
}

fn unused_table<'a>(
    policy: &'a PolicyProjection,
    tables: &'a [String],
) -> Option<(&'a str, &'a PolicyRule)> {
    let is_own = |rule: &PolicyRule| {
        let owner = rule.table_owner.as_ref().or(rule.origin.as_ref());
        owner.is_none_or(|owner| owner == &policy.id)
    };
    tables.iter().find_map(|table| {
        let uses = |rule: &&PolicyRule| rule.table() == Some(table);
        let mut rules = policy.rules.iter().filter(uses);
        let first = rules.clone().next()?;
        (!rules.any(is_own)).then_some((table.as_str(), first))
    })
}

fn compose(seed: &mut WorkspaceSnapshot, pending: Pending) {
    let files: BTreeMap<_, _> = seed.files.iter().map(|file| (&file.id, file)).collect();
    let mut resolved = Vec::new();
    for (index, names) in pending.bases {
        let policy = &seed.policies[index];
        let module = read::module_of(policy.id.as_str());
        let sources = [files[&policy.file], files[&policy.rules_file]];
        for name in names {
            let (source, range) = place(sources, &name);
            match resolve_policy(&seed.policies, &module, &name) {
                Ok(id) => {
                    seed.references.push(SymbolReference {
                        symbol_id: id.clone().into(),
                        span: crate::position::span(source, range),
                    });
                    resolved.push((index, id));
                }
                Err(code) => seed.diagnostics.push(read::warning(source, range, code)),
            }
        }
    }
    for (index, id) in resolved {
        super::shelf::extend(&mut seed.policies[index].extends, [id]);
    }
    for issue in compose_policies(&mut seed.policies) {
        let policy = seed.policy(&issue.policy_id).unwrap();
        let sources = [files[&policy.file], files[&policy.rules_file]];
        let (source, range) = place(sources, &issue.subject);
        let warning = read::warning(source, range, issue.code);
        seed.diagnostics.push(warning);
    }
    for (index, policy) in seed.policies.iter().enumerate() {
        let tables = pending.tables.get(&index).map_or(&[][..], Vec::as_slice);
        if let Some((table, rule)) = unused_table(policy, tables) {
            let source = files[&policy.rules_file];
            let detail = format!(
                "Table {table} does not change the inherited rule {}. Set table: {table} in override_rules.",
                rule.id
            );
            let code = DiagnosticCode::SyntaxError { detail };
            let warning = read::warning(source, find(source, table), code);
            seed.diagnostics.push(warning);
        }
        let source = files[policy.tests_file.as_ref().unwrap_or(&policy.rules_file)];
        for case in &policy.test_cases {
            if !policy.rules.iter().any(|rule| rule.id == case.rule_id) {
                let detail = format!("Unknown rule {} in {}", case.rule_id, case.name);
                invalid(source, &mut seed.diagnostics, detail);
            }
        }
    }
}

pub(super) fn import(seed: &mut WorkspaceSnapshot) {
    let mut pending = Pending::default();
    let files: BTreeMap<_, _> = seed
        .files
        .iter()
        .filter(|f| is_policy(f.id.as_str()))
        .map(|f| (f.id.as_str(), f))
        .collect();
    for (&path, &file) in &files {
        let name = read::file_name(&file.id);
        let projection = name == "projection.json";
        if !projection
            && !matches!(name, "policy-rules.yaml" | "policy-rules.yml")
            && read::folder_name(&file.id) != "policies"
        {
            continue;
        }
        let dir = &path[..path.len() - name.len()];
        let diagnostics = &mut seed.diagnostics;
        let (header, rules_file, tests_file) = if projection {
            let Some(header) = parse::<Header>(file, diagnostics) else {
                continue;
            };
            let Some(&rules) = files.get(format!("{dir}rules.yaml").as_str()) else {
                invalid(file, diagnostics, "Missing projection rules.yaml".into());
                continue;
            };
            (
                header,
                rules,
                files.get(format!("{dir}rules.test.yaml").as_str()).copied(),
            )
        } else {
            (Header::default(), file, None)
        };
        let Some(rules) = parse::<Rules>(rules_file, diagnostics) else {
            continue;
        };
        let mut extends = read::string_list(&header.extends);
        extends.extend(read::string_list(&rules.header.extends));
        let Some(raw) = rules.rules.or((!extends.is_empty()).then(Vec::new)) else {
            invalid(rules_file, diagnostics, "Missing policy rules".into());
            continue;
        };
        let own = raw
            .into_iter()
            .map(|raw| read_rule(rules_file, raw, diagnostics))
            .collect::<Result<Vec<_>, _>>();
        let own = match own {
            Ok(own) => own,
            Err(error) => {
                invalid(rules_file, diagnostics, error.to_string());
                continue;
            }
        };
        let mut seen = BTreeSet::new();
        if own
            .iter()
            .any(|r| r.id.trim().is_empty() || !seen.insert(&r.id))
        {
            invalid(rules_file, diagnostics, INVALID_RULE_ID.into());
            continue;
        }
        let fallback = if projection {
            read::folder_name(&file.id)
        } else {
            name.split('.').next().unwrap_or(name)
        };
        let symbol = header
            .id
            .or(rules.header.id)
            .unwrap_or_else(|| fallback.to_owned());
        let module = read::module(&file.scope)
            .unwrap_or_else(|| source_module(&seed.remote_sources, &file.id));
        let Ok(id) = PolicyId::from_symbol(&module, &symbol) else {
            invalid(file, diagnostics, format!("Invalid policy ID {symbol}"));
            continue;
        };
        let tables = rules.tables.as_mapping().into_iter().flatten();
        let tables = tables.filter_map(|(name, _)| name.as_str().map(str::to_owned));
        pending.tables.insert(seed.policies.len(), tables.collect());
        let mut test_cases = rules.test_cases;
        for case in &mut test_cases {
            case.case = None;
        }
        if let Some(tests) = tests_file
            && let Some(cases) = parse::<Cases>(tests, diagnostics)
        {
            for (index, case) in cases.cases.into_iter().enumerate() {
                for (rule_id, expected) in case.expect {
                    test_cases.push(PolicyTestCase {
                        name: case.name.clone(),
                        rule_id,
                        expected_outcome: expected.outcome,
                        case: Some(index),
                    });
                }
            }
        }
        if !extends.is_empty() {
            pending.bases.insert(seed.policies.len(), extends);
        }
        let mut exclude_rules = header.exclude_rules;
        exclude_rules.extend(rules.header.exclude_rules);
        let mut override_rules = header.override_rules;
        override_rules.extend(rules.header.override_rules);
        seed.policies.push(PolicyProjection {
            id,
            title: header.title.or(rules.header.title).unwrap_or(symbol),
            scope: header
                .scope
                .or(rules.header.scope)
                .unwrap_or_else(|| file.scope.clone()),
            file: file.id.clone(),
            rules_file: rules_file.id.clone(),
            tests_file: tests_file.map(|f| f.id.clone()),
            native_checker: header
                .native_checker
                .or(rules.header.native_checker)
                .unwrap_or_else(|| {
                    if projection {
                        "projections".into()
                    } else {
                        "custom".into()
                    }
                }),
            rules: own,
            test_cases,
            shared_in_loadouts: Vec::new(),
            extends: Vec::new(),
            exclude_rules,
            override_rules,
            inherited: Vec::new(),
        });
    }
    compose(seed, pending);
}
