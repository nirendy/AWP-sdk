use super::{
    checks::{Finding, Link, Outcome, Rule, Target},
    repository::{Repository, line_at, line_of, violation},
    state,
};
use awp_core::*;
use serde::Deserialize;
use serde_yaml_ng::Value;
use std::collections::BTreeMap;

#[derive(Default, Deserialize)]
struct Fixtures {
    #[serde(default)]
    cases: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    #[serde(rename = "name")]
    _name: String,
    files: Option<BTreeMap<String, String>>,
    extraction: Option<Value>,
    expect: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expected {
    outcome: PolicyOutcome,
    violations: Option<Vec<ExpectedViolation>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedViolation {
    from: Option<String>,
    to: Option<String>,
    file: Option<String>,
    line: Option<usize>,
    message: Option<String>,
}

#[derive(Deserialize)]
struct Extraction {
    entities: Vec<Entity>,
    #[serde(default)]
    relationships: Vec<Relationship>,
}

#[derive(Deserialize)]
struct Entity {
    id: String,
    kind: String,
    #[serde(default)]
    data: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
struct Relationship {
    from: String,
    to: String,
}

enum Given {
    Files(Repository),
    Links(Vec<Link>),
}

impl Case {
    fn given(&self) -> Result<Given, String> {
        match (&self.files, &self.extraction) {
            (Some(files), None) => Ok(Given::Files(Repository::written(files.clone()))),
            (None, Some(extraction)) => serde_yaml_ng::from_value(extraction.clone())
                .map_err(|error| error.to_string())
                .and_then(links)
                .map(Given::Links),
            _ => Err("The case needs either files or an extraction.".into()),
        }
    }
}

fn links(extraction: Extraction) -> Result<Vec<Link>, String> {
    let entity = |id: &str| {
        let found = extraction.entities.iter().find(|entity| entity.id == id);
        let found = found.ok_or_else(|| format!("No entity {id:?} in the extraction."))?;
        let name = found.data.get("name").and_then(Value::as_str);
        let name = name.ok_or_else(|| format!("Entity {id:?} has no data.name."))?;
        Ok::<_, String>((found, name.to_owned()))
    };
    let mut links = Vec::new();
    for relationship in &extraction.relationships {
        let (source, from) = entity(&relationship.from)?;
        let (_, to) = entity(&relationship.to)?;
        if source.kind == "crate" {
            links.push(Link {
                from,
                to,
                edge: Some((relationship.from.clone(), relationship.to.clone())),
                file: None,
                line: None,
            });
        }
    }
    Ok(links)
}

impl ExpectedViolation {
    fn describes(&self, finding: &Finding) -> bool {
        fn agrees<T: PartialEq>(expected: &Option<T>, found: Option<&T>) -> bool {
            expected.is_none() || expected.as_ref() == found
        }
        let violation = &finding.violation;
        let edge = finding.edge.as_ref();
        agrees(&self.from, edge.map(|(from, _)| from))
            && agrees(&self.to, edge.map(|(_, to)| to))
            && agrees(&self.file, violation.file.as_ref())
            && agrees(&self.line, violation.line.as_ref())
            && agrees(&self.message, Some(&violation.message))
    }
}

fn describes_all(expected: &[ExpectedViolation], findings: &[Finding]) -> bool {
    let mut left: Vec<_> = findings.iter().collect();
    let all = expected.iter().all(|expected| {
        let place = left.iter().position(|finding| expected.describes(finding));
        place.is_some_and(|place| {
            left.remove(place);
            true
        })
    });
    all && left.is_empty()
}

impl Expected {
    fn verify(&self, outcome: &Outcome) -> bool {
        let Outcome::Checked { findings, .. } = outcome else {
            return false;
        };
        let found = match findings.is_empty() {
            true => PolicyOutcome::Pass,
            false => PolicyOutcome::Violation,
        };
        let mut listed = self.violations.iter();
        found == self.outcome && listed.all(|listed| describes_all(listed, findings))
    }
}

fn verify(rule: &Rule<'_>, case: &Value) -> Result<(bool, PolicyRunState), String> {
    let invalid = |error: serde_yaml_ng::Error| format!("Invalid case. {error}");
    let case: Case = serde_yaml_ng::from_value(case.clone()).map_err(invalid)?;
    let expected = case.expect.get(&rule.rule.id).cloned().unwrap_or_default();
    let expected: Expected = serde_yaml_ng::from_value(expected).map_err(invalid)?;
    let outcome = match case.given()? {
        Given::Files(repository) => rule.check(&Target::Files(&repository)),
        Given::Links(links) => rule.check(&Target::Links(&links)),
    };
    Ok((expected.verify(&outcome), state(outcome, rule, "")))
}

fn case_line(content: &str, cases: &[Value], index: usize) -> Option<usize> {
    let mut from = 0;
    for case in cases.iter().take(index + 1) {
        let name = case.get("name").and_then(Value::as_str)?;
        let places = content[from..].match_indices(name);
        let mut places = places.map(|(at, _)| from + at);
        let start = places.find(|&start| {
            let before = content[..start].trim_end_matches(['"', '\'']).trim_end();
            before.trim_end_matches(['"', '\'']).ends_with("name:")
        })?;
        from = start + name.len();
    }
    (from > 0).then(|| line_at(content, from))
}

pub(super) fn run(
    snapshot: &WorkspaceSnapshot,
    policy: &PolicyProjection,
) -> Result<Vec<PolicyFixtureResult>, PolicyViolation> {
    let file = policy.tests_file.as_ref().unwrap_or(&policy.rules_file);
    let source = snapshot.file(file);
    let content = source.map_or("", |source| source.content.as_str());
    let fixtures = source
        .filter(|_| policy.tests_file.is_some())
        .and_then(|source| crate::ingest::yaml(source, &mut Vec::new()))
        .map(serde_yaml_ng::from_value::<Fixtures>)
        .transpose()
        .map_err(|error| violation(error.to_string(), file.as_str(), None))?
        .unwrap_or_default();
    let mut results = Vec::new();
    for test in &policy.test_cases {
        let rule = policy.rules.iter().find(|rule| rule.id == test.rule_id);
        let Some(rule) = rule else {
            continue;
        };
        let rule = Rule {
            snapshot,
            policy,
            rule,
        };
        let written = test
            .case
            .and_then(|index| Some((index, fixtures.cases.get(index)?)));
        let line = match written {
            Some((index, _)) => case_line(content, &fixtures.cases, index),
            None => line_of(content, &test.name),
        };
        let not_run = |reason| (false, PolicyRunState::NotRun { reason });
        let (verified, result) = match (rule.missing_check(), written) {
            (Some(reason), _) => not_run(reason),
            (None, None) => not_run("The expected outcome has no executable case.".into()),
            (None, Some((_, case))) => verify(&rule, case).unwrap_or_else(|message| {
                let violations = vec![violation(message, file.as_str(), line)];
                (false, PolicyRunState::Violation { violations })
            }),
        };
        results.push(PolicyFixtureResult {
            policy_id: policy.id.clone(),
            rule_id: test.rule_id.clone(),
            name: test.name.clone(),
            file: file.to_string(),
            line,
            expected: test.expected_outcome,
            verified,
            result,
        });
    }
    Ok(results)
}
