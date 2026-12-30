use crate::projects::{loadouts, project_loadouts};
use awp_core::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct GroupSummary {
    pub summary: GroupCounts,
    pub composition: GroupComposition,
    pub members: Vec<GroupMember>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct GroupCounts {
    pub count: usize,
    pub tokens: u64,
    pub findings: usize,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct GroupComposition {
    pub by_kind: BTreeMap<String, usize>,
    pub by_loadout: BTreeMap<LoadoutId, usize>,
    pub by_harness: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMember {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub tokens: u64,
    pub findings: usize,
    pub detail: NavigationTarget,
}

impl GroupSummary {
    fn add(
        &mut self,
        member: GroupMember,
        loadouts: BTreeSet<LoadoutId>,
        harnesses: BTreeSet<String>,
    ) {
        self.summary.count += 1;
        self.summary.tokens += member.tokens;
        self.summary.findings += member.findings;
        *self
            .composition
            .by_kind
            .entry(member.kind.clone())
            .or_default() += 1;
        for id in loadouts {
            *self.composition.by_loadout.entry(id).or_default() += 1;
        }
        for id in harnesses {
            *self.composition.by_harness.entry(id).or_default() += 1;
        }
        self.members.push(member);
    }
}

fn surfaces(s: &WorkspaceSnapshot) -> GroupSummary {
    let mut result = GroupSummary::default();
    let report = crate::analyze_surfaces(s);
    for surface in &report.surfaces {
        let detail = s
            .skills
            .iter()
            .find(|item| item.id.as_str() == surface.id)
            .map(|skill| NavigationTarget::Entity(skill.id.clone().into()))
            .or_else(|| surface.file.clone().map(NavigationTarget::Document))
            .or_else(|| surface.path()?.parse().ok().map(NavigationTarget::Document))
            .unwrap_or(NavigationTarget::WorkspaceSources);
        let bindings = surface
            .receivers
            .iter()
            .filter_map(|r| r.parse().ok())
            .collect();
        let harnesses = surface
            .receivers
            .iter()
            .filter(|r| s.harness(r).is_some())
            .cloned()
            .collect();
        result.add(
            GroupMember {
                id: surface.id.clone(),
                label: surface.name.clone(),
                kind: "surface".into(),
                tokens: surface.tokens.unwrap_or_default(),
                detail,
                findings: report
                    .findings
                    .iter()
                    .filter(|f| f.left == surface.id || f.right.as_ref() == Some(&surface.id))
                    .count(),
            },
            bindings,
            harnesses,
        );
    }
    result.summary.findings = report.findings.len();
    result
}

fn memberships(s: &WorkspaceSnapshot) -> BTreeMap<AnyEntityId, BTreeSet<LoadoutId>> {
    let mut index = BTreeMap::new();
    for l in &s.loadouts {
        let ids = loadouts(s, [l.id.clone()]);
        for item in ids.iter().filter_map(|id| s.loadout(id)) {
            for member in item
                .skills
                .iter()
                .cloned()
                .map(AnyEntityId::from)
                .chain(item.policies.iter().cloned().map(Into::into))
                .chain(item.use_principles.iter().cloned().map(Into::into))
                .chain(item.use_bundles.iter().cloned().map(Into::into))
            {
                index
                    .entry(member)
                    .or_insert_with(BTreeSet::new)
                    .insert(l.id.clone());
            }
        }
        index.insert(l.id.clone().into(), ids);
    }
    for p in &s.projects {
        index.insert(p.id.clone().into(), project_loadouts(s, p));
    }
    for a in &s.advisers {
        index.insert(a.id.clone().into(), loadouts(s, a.loadouts.clone()));
    }
    for p in &s.profiles {
        index.insert(p.id.clone().into(), loadouts(s, p.loadouts.clone()));
    }
    index
}

pub fn summarize_group(s: &WorkspaceSnapshot, target: &GroupTarget) -> GroupSummary {
    use GroupTarget::*;
    if target == &AllSurfaces {
        return surfaces(s);
    }
    let index = memberships(s);
    let today = today_utc();
    let retirements = software_patch_findings(s, &today, None);
    let mut result = GroupSummary::default();
    let (scope, selected) = match target {
        Project(id) => (
            Some(awp_core::Scope::Project(id.clone())),
            index.get(&id.clone().into()),
        ),
        Loadout(id) => (
            Some(awp_core::Scope::Loadout(id.clone())),
            index.get(&id.clone().into()),
        ),
        Scope(scope) => (Some(scope.clone()), None),
        _ => (None, None),
    };
    for symbol in &s.symbols {
        let bindings = index.get(&symbol.id).cloned().unwrap_or_default();
        let include =
            match target {
                AllProjects => symbol.kind == SymbolKind::Project,
                AllAdvisers => symbol.kind == SymbolKind::Adviser,
                AllLoadouts => symbol.kind == SymbolKind::Loadout,
                AllSkills => symbol.kind == SymbolKind::Skill,
                AllPolicies => symbol.kind == SymbolKind::Policy,
                AllSoftwarePatches => symbol.kind == SymbolKind::SoftwarePatch,
                _ => scope.as_ref() == Some(&symbol.scope)
                    || selected.is_some_and(|ids| match &symbol.id {
                        AnyEntityId::Loadout(id) => ids.contains(id),
                        AnyEntityId::Skill(_)
                        | AnyEntityId::Policy(_)
                        | AnyEntityId::Principle(_)
                        | AnyEntityId::Bundle(_) => !bindings.is_disjoint(ids),
                        _ => {
                            matches!(&symbol.scope,awp_core::Scope::Loadout(id) if ids.contains(id))
                        }
                    }),
            };
        if !include {
            continue;
        }
        let harnesses = s
            .profiles
            .iter()
            .filter(|p| {
                index
                    .get(&p.id.clone().into())
                    .is_some_and(|ids| !bindings.is_disjoint(ids))
            })
            .flat_map(|p| p.harnesses.iter().cloned())
            .collect();
        let mut findings = symbol.span.as_ref().map_or(0, |span| {
            s.diagnostics_for_file(&span.file)
                .filter(|d| d.span.start_line == span.start_line)
                .count()
        });
        if let AnyEntityId::Project(id) = &symbol.id
            && let Some(project) = s.project(id)
        {
            findings += crate::projects::declared(s, project).unresolved.len();
        }
        let receiver = match &symbol.id {
            AnyEntityId::Project(id) => Some(DeliveryReceiver::Project(id.clone())),
            AnyEntityId::Loadout(id) => Some(DeliveryReceiver::Loadout(id.clone())),
            AnyEntityId::Adviser(id) => Some(DeliveryReceiver::Adviser(id.clone())),
            _ => None,
        };
        let tokens = match &symbol.id {
            AnyEntityId::Skill(id) => s
                .compiled_skill(id)
                .map_or(0, |c| c.budget.total_tokens as u64),
            AnyEntityId::SoftwarePatch(id) => {
                findings += usize::from(retirements.iter().any(|f| &f.id == id));
                s.software_patch(id)
                    .map_or(0, |p| awp_lang::estimate_tokens(&p.why) as u64)
            }
            AnyEntityId::Policy(id) => s
                .policy(id)
                .into_iter()
                .flat_map(|p| &p.rules)
                .map(|rule| {
                    findings += usize::from(
                        rule.status != PremiseStatus::Accepted
                            || rule
                                .review_by
                                .as_ref()
                                .is_some_and(|date| is_review_overdue(date, &today)),
                    );
                    awp_lang::estimate_tokens(&rule.description) as u64
                })
                .sum(),
            _ if selected.is_none() => receiver
                .and_then(|r| crate::resolve_delivery(s, &r, None).ok())
                .map_or(0, |report| {
                    findings += report.left_out_not_approved.len()
                        + report
                            .items
                            .iter()
                            .filter(|item| item.has_difference())
                            .count();
                    report.owned_tokens
                }),
            _ => 0,
        };
        result.add(
            GroupMember {
                id: symbol.id.to_string(),
                label: symbol
                    .display_name
                    .as_ref()
                    .unwrap_or(&symbol.symbol)
                    .clone(),
                kind: symbol.kind.to_string(),
                tokens,
                findings,
                detail: NavigationTarget::Entity(symbol.id.clone()),
            },
            bindings,
            harnesses,
        );
    }
    if let Some(scope) = scope {
        for doc in s.documents.iter().filter(|doc| doc.scope == scope) {
            result.add(
                GroupMember {
                    id: doc.id.to_string(),
                    label: doc.title.clone(),
                    kind: "document".into(),
                    tokens: doc.token_count as u64,
                    findings: s.diagnostics_for_file(&doc.id).count(),
                    detail: NavigationTarget::Document(doc.id.clone()),
                },
                BTreeSet::new(),
                BTreeSet::new(),
            );
        }
    }
    result
}
