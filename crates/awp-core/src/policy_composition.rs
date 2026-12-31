use crate::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyIssue {
    pub policy_id: PolicyId,
    pub subject: String,
    pub code: DiagnosticCode,
}

pub fn compose_policies(policies: &mut [PolicyProjection]) -> Vec<PolicyIssue> {
    let parents: BTreeMap<_, _> = policies
        .iter()
        .map(|policy| (policy.id.clone(), policy.extends.clone()))
        .collect();
    let places: BTreeMap<_, _> = policies
        .iter()
        .enumerate()
        .map(|(place, policy)| (policy.id.clone(), place))
        .collect();
    let plan = plan_inheritance(&parents);
    let mut issues: Vec<_> = plan
        .cycles
        .into_iter()
        .map(|cycle| PolicyIssue {
            policy_id: cycle[0].clone(),
            subject: "extends".into(),
            code: DiagnosticCode::CycleDetected {
                symbols: cycle.iter().map(ToString::to_string).collect(),
            },
        })
        .collect();
    for id in &plan.order {
        let policy = &policies[places[id]];
        let bases: Vec<_> = policy
            .extends
            .iter()
            .filter_map(|id| places.get(id))
            .map(|&place| policies[place].clone())
            .collect();
        settle(&mut policies[places[id]], &bases, &mut issues);
    }
    issues
}

fn settle(
    policy: &mut PolicyProjection,
    bases: &[PolicyProjection],
    issues: &mut Vec<PolicyIssue>,
) {
    let mut report = |subject: &str, code| {
        issues.push(PolicyIssue {
            policy_id: policy.id.clone(),
            subject: subject.to_owned(),
            code,
        })
    };
    let duplicate = |id: &str| DiagnosticCode::DuplicateSymbol { symbol: id.into() };
    let unresolved = |id: &str| DiagnosticCode::UnresolvedSymbol { symbol: id.into() };
    let mut own = std::mem::take(&mut policy.rules);
    own.retain(|rule| rule.origin.is_none());
    let mut rules: Vec<PolicyRule> = Vec::new();
    let mut inherited: Vec<InheritedItem> = Vec::new();
    for base in bases {
        let from = AnyEntityId::from(base.id.clone());
        for rule in &base.rules {
            let is_excluded = policy.exclude_rules.contains(&rule.id);
            if !is_excluded {
                let candidate = inherit(rule, base, policy);
                match rules.iter().find(|known| known.id == rule.id) {
                    Some(known) if known.is_same_rule(&candidate) => {}
                    Some(_) => {
                        report(&rule.id, duplicate(&rule.id));
                        continue;
                    }
                    None => rules.push(candidate),
                }
            }
            note(&mut inherited, &rule.id, &from, is_excluded);
        }
        for past in base.inherited.iter().filter(|past| past.excluded) {
            if !holds(&base.rules, &past.item) {
                note(&mut inherited, &past.item, &from, true);
            }
        }
    }
    for id in &policy.exclude_rules {
        if !inherited.iter().any(|known| &known.item == id) {
            report(id, unresolved(id));
        }
    }
    for change in &policy.override_rules {
        let id = &change.id;
        let problem = match rules.iter().find(|rule| &rule.id == id) {
            Some(rule) => rule.refusal(change),
            None if inherited.iter().any(|known| &known.item == id) => Some("It is excluded."),
            None => {
                report(id, unresolved(id));
                continue;
            }
        };
        if let Some(reason) = problem {
            let detail = format!("Cannot change the inherited rule {id}. {reason}");
            report(id, DiagnosticCode::SyntaxError { detail });
        }
    }
    own.retain(|rule| {
        let is_new = !holds(&rules, &rule.id);
        if !is_new {
            report(&rule.id, duplicate(&rule.id));
        }
        is_new
    });
    inherited.retain(|known| !holds(&own, &known.item));
    rules.extend(own);
    policy.rules = rules;
    policy.inherited = inherited;
}

fn holds(rules: &[PolicyRule], id: &str) -> bool {
    rules.iter().any(|rule| rule.id == id)
}

fn note(items: &mut Vec<InheritedItem>, item: &str, from: &AnyEntityId, excluded: bool) {
    let is_known = |known: &InheritedItem| known.item == item && &known.from == from;
    if !items.iter().any(is_known) {
        items.push(InheritedItem {
            item: item.to_owned(),
            from: from.clone(),
            excluded,
        });
    }
}

fn inherit(rule: &PolicyRule, base: &PolicyProjection, policy: &PolicyProjection) -> PolicyRule {
    let mut rule = rule.clone();
    rule.origin.get_or_insert_with(|| base.id.clone());
    for change in &policy.override_rules {
        if change.id != rule.id || rule.refusal(change).is_some() {
            continue;
        }
        let before = rule.apply(change, &policy.id);
        rule.overrides.push(AppliedOverride {
            by: policy.id.clone(),
            before,
        });
    }
    rule
}

impl PolicyProjection {
    pub fn excluded_rules(&self) -> BTreeSet<&str> {
        let excluded = self.inherited.iter().filter(|known| known.excluded);
        excluded
            .map(|known| known.item.as_str())
            .filter(|id| !holds(&self.rules, id))
            .collect()
    }
}

impl PolicyRule {
    pub fn is_blocking(&self) -> bool {
        self.enforcement == PolicyEnforcement::Required
            && matches!(
                self.status.approval_group(),
                ApprovalGroup::InForce | ApprovalGroup::NoStatus
            )
    }

    pub fn table(&self) -> Option<&str> {
        match &self.check {
            Some(PolicyCheck::CrateDependencies { table, .. }) => Some(table),
            _ => None,
        }
    }

    fn refusal(&self, change: &PolicyRuleOverride) -> Option<&'static str> {
        let id = change.id.clone();
        let blank = PolicyRuleOverride {
            id,
            ..PolicyRuleOverride::default()
        };
        if change == &blank {
            Some("Name at least one setting to change.")
        } else if change.table.is_some() && self.table().is_none() {
            Some("Its check does not use a table.")
        } else {
            None
        }
    }

    fn apply(&mut self, change: &PolicyRuleOverride, by: &PolicyId) -> PolicyRuleOverride {
        let mut before = PolicyRuleOverride {
            id: self.id.clone(),
            ..PolicyRuleOverride::default()
        };
        macro_rules! replace {
            ($($field:ident),+) => {
                $(if let Some(value) = &change.$field {
                    before.$field = Some(std::mem::replace(&mut self.$field, value.clone()));
                })+
            };
        }
        replace!(enforcement, status, scope_paths);
        if change.review_by.is_some() {
            before.review_by = std::mem::replace(&mut self.review_by, change.review_by.clone());
        }
        if let Some(name) = &change.table
            && let Some(PolicyCheck::CrateDependencies { table, .. }) = &mut self.check
        {
            before.table = Some(std::mem::replace(table, name.clone()));
            self.table_owner = Some(by.clone());
        }
        before
    }

    fn is_same_rule(&self, other: &Self) -> bool {
        let settings = |rule: &Self| {
            (
                rule.origin.clone(),
                rule.enforcement,
                rule.status,
                rule.scope_paths.clone(),
                rule.review_by.clone(),
                rule.check.clone(),
                rule.table_owner.clone(),
            )
        };
        settings(self) == settings(other)
    }
}

pub fn rule_offset(content: &str, rule: &str) -> Option<usize> {
    let mut offset = 0;
    let mut is_in_rules = false;
    for line in content.split_inclusive('\n') {
        let text = line.trim_start();
        is_in_rules |= is_rules_key(text);
        if is_in_rules && !text.starts_with('#') {
            let mut keys = line.match_indices("id");
            if let Some(start) = keys.find_map(|(key, _)| id_value(line, key, rule)) {
                return Some(offset + start);
            }
        }
        offset += line.len();
    }
    content.find(rule)
}

fn is_rules_key(text: &str) -> bool {
    let key = text.trim_start_matches(['{', '"', '\'', ' ']);
    let rest = key.strip_prefix("rules");
    rest.is_some_and(|rest| rest.trim_start_matches(['"', '\'']).starts_with(':'))
}

fn id_value(line: &str, key: usize, rule: &str) -> Option<usize> {
    let before = line[..key].trim_end_matches(['"', '\'']).trim();
    if !matches!(before, "" | "-") && !before.ends_with(['{', ',']) {
        return None;
    }
    let after = line[key + 2..].trim_start_matches(['"', '\'']);
    let raw = after.strip_prefix(':')?.trim_start();
    let quote = raw.chars().next().filter(|c| matches!(c, '\'' | '"'));
    let value = quote.map_or(raw, |_| &raw[1..]);
    let tail = value.strip_prefix(rule)?;
    let is_whole = match quote {
        Some(quote) => tail.starts_with(quote),
        None => tail.trim().is_empty() || tail.trim_start().starts_with([',', '}', '#']),
    };
    is_whole.then(|| line.len() - value.len())
}
