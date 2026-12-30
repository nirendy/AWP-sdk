use super::{read, source_module};
use awp_core::*;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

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
}

#[derive(Deserialize)]
struct Rules {
    #[serde(flatten)]
    header: Header,
    rules: Vec<PolicyRule>,
    #[serde(default)]
    test_cases: Vec<PolicyTestCase>,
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

pub(super) fn import(seed: &mut WorkspaceSnapshot) {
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
        let mut seen = BTreeSet::new();
        if rules
            .rules
            .iter()
            .any(|r| r.id.trim().is_empty() || !seen.insert(&r.id))
        {
            invalid(
                rules_file,
                diagnostics,
                "Missing or duplicate policy rule ID".into(),
            );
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
        let mut test_cases = rules.test_cases;
        if let Some(tests) = tests_file
            && let Some(cases) = parse::<Cases>(tests, diagnostics)
        {
            for case in cases.cases {
                for (rule_id, expected) in case.expect {
                    test_cases.push(PolicyTestCase {
                        name: case.name.clone(),
                        rule_id,
                        expected_outcome: expected.outcome,
                    });
                }
            }
        }
        for case in &test_cases {
            if !seen.contains(&case.rule_id) {
                invalid(
                    tests_file.unwrap_or(rules_file),
                    diagnostics,
                    format!("Unknown rule {} in {}", case.rule_id, case.name),
                );
            }
        }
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
            rules: rules.rules,
            test_cases,
            shared_in_loadouts: Vec::new(),
        });
    }
}
