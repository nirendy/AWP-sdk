use awp_core::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub fn dependency_edges(snapshot: &WorkspaceSnapshot) -> BTreeSet<RelationEdge> {
    let mut edges = BTreeSet::new();
    macro_rules! link {
        ($source:expr, $kind:ident, $target:expr) => {
            edges.insert(RelationEdge {
                from: $source.id.clone().into(),
                kind: RelationKind::$kind,
                to: $target.clone().into(),
            });
        };
    }
    macro_rules! links {
        ($source:expr, $kind:ident, $targets:expr) => {
            for target in &$targets {
                link!($source, $kind, target);
            }
        };
    }
    for patch in &snapshot.software_patches {
        if let Some(premise) = &patch.bug_premise {
            link!(patch, BugPremise, premise);
        }
    }
    for vision in &snapshot.visions {
        if let Some(parents) = snapshot.vision_parents.get(&vision.id) {
            for parent in parents {
                link!(vision, From, parent);
            }
        }
    }
    for decision in &snapshot.decisions {
        links!(decision, DecisionServes, decision.serves);
        links!(decision, DecisionTensions, decision.tensions);
        for upstream in &decision.upstream {
            if let Some(target) = snapshot.decision_named(&decision.module, upstream) {
                link!(decision, DecisionUpstream, target.id);
            }
        }
    }
    for principle in &snapshot.principles {
        links!(principle, FromVision, principle.from_visions);
        links!(principle, FromPrinciple, principle.from_principles);
        for premise in snapshot
            .direct_premises
            .get(&principle.id)
            .unwrap_or(&principle.from)
        {
            link!(principle, From, premise);
        }
    }
    for bundle in &snapshot.bundles {
        links!(bundle, Includes, bundle.principles);
        links!(bundle, Includes, bundle.bundles);
        links!(bundle, Proves, bundle.outcomes);
    }
    for guard in &snapshot.guards {
        links!(guard, Serves, guard.serves);
        links!(guard, Serves, guard.serves_tenets);
        links!(guard, Tensions, guard.tensions_tenets);
        links!(guard, Tensions, guard.tensions);
    }
    for skill in &snapshot.skills {
        links!(skill, Uses, skill.use_principles);
        links!(skill, Uses, skill.use_bundles);
        links!(skill, Drops, skill.drop_principles);
        links!(skill, Proves, skill.outcomes);
        for route in &skill.routes {
            link!(skill, Routes, route.target);
        }
    }
    for flow in &snapshot.workflows {
        links!(flow, From, flow.premises);
        links!(flow, Uses, flow.principles);
        for step in &flow.steps {
            if let Some(target) = step.invocation() {
                link!(flow, Includes, target);
            }
        }
    }
    for loadout in &snapshot.loadouts {
        links!(loadout, Uses, loadout.use_principles);
        links!(loadout, Uses, loadout.use_bundles);
        links!(loadout, Includes, loadout.skills);
        links!(loadout, Includes, loadout.policies);
    }
    for profile in &snapshot.profiles {
        links!(profile, Includes, profile.loadouts);
    }
    for overlay in &snapshot.overlays {
        if snapshot.skill(&overlay.target).is_some()
            || !snapshot
                .catalog_add_ons
                .iter()
                .any(|asset| asset.span == overlay.span)
        {
            link!(overlay, CompilesTo, overlay.target);
        }
    }
    edges
}

pub(crate) fn dependencies(
    snapshot: &WorkspaceSnapshot,
) -> impl Iterator<Item = (AnyEntityId, AnyEntityId)> + use<> {
    dependency_edges(snapshot)
        .into_iter()
        .map(|edge| (edge.from, edge.to))
}

fn reachable(roots: Vec<AnyEntityId>, edges: &BTreeSet<RelationEdge>) -> BTreeSet<AnyEntityId> {
    let mut next = BTreeMap::<_, Vec<_>>::new();
    for edge in edges {
        if edge.kind != RelationKind::Drops {
            next.entry(&edge.from).or_default().push(&edge.to);
        }
    }
    let mut pending = roots;
    let mut visible = BTreeSet::new();
    while let Some(id) = pending.pop() {
        if let Some(targets) = next.remove(&id) {
            pending.extend(targets.into_iter().cloned());
        }
        visible.insert(id);
    }
    visible
}

pub fn compile_graph_json(snapshot: &WorkspaceSnapshot) -> Value {
    let local: BTreeSet<_> = snapshot
        .files
        .iter()
        .filter(|file| file.path.ends_with(".awp"))
        .map(|file| &file.id)
        .collect();
    let edges = dependency_edges(snapshot);
    let mut nodes = BTreeMap::new();
    let mut roots = Vec::new();
    for patch in &snapshot.software_patches {
        if !local.is_empty() && !patch.file.as_ref().is_some_and(|file| local.contains(file)) {
            continue;
        }
        let id = AnyEntityId::from(patch.id.clone());
        roots.push(id.clone());
        let mut node = json!(patch);
        node["kind"] = json!(SymbolKind::SoftwarePatch);
        nodes.insert(id, node);
    }
    macro_rules! add {
        ($($items:ident),+) => {
            $(for item in &snapshot.$items {
                if local.contains(&item.span.file) {
                    roots.push(AnyEntityId::from(item.id.clone()));
                }
            })+
            let visible = reachable(roots, &edges);
            $(for item in &snapshot.$items {
                let id = AnyEntityId::from(item.id.clone());
                if !local.is_empty() && !visible.contains(&id) {
                    continue;
                }
                let mut node = json!(item);
                if id.kind() == SymbolKind::Skill {
                    node["skill_kind"] = node["kind"].take();
                }
                node["kind"] = json!(id.kind());
                nodes.insert(id, node);
            })+
        };
    }
    add!(
        visions, decisions, premises, principles, outcomes, bundles, terms, guards, skills,
        workflows, loadouts, profiles, overlays
    );
    let edges: Vec<_> = edges
        .into_iter()
        .filter(|edge| nodes.contains_key(&edge.from) && nodes.contains_key(&edge.to))
        .map(|edge| {
            json!({
                "from": edge.from.as_str(), "kind": edge.kind, "to": edge.to.as_str(),
            })
        })
        .collect();
    json!({ "nodes": nodes.into_values().collect::<Vec<_>>(), "edges": edges })
}

pub fn what_if_false(snapshot: &WorkspaceSnapshot, premise: &PremiseId) -> FalsificationReport {
    Lineage::new(snapshot).report(premise)
}

#[derive(Default)]
pub(crate) struct Lineage {
    dependents: BTreeMap<AnyEntityId, Vec<AnyEntityId>>,
    labels: BTreeMap<AnyEntityId, String>,
    alternatives: BTreeMap<PrincipleId, Vec<AnyEntityId>>,
    drops: BTreeSet<(SkillId, PrincipleId)>,
}

impl Lineage {
    pub fn new(snapshot: &WorkspaceSnapshot) -> Self {
        let mut graph = Self::default();
        macro_rules! labels {
            ($($items:ident),+) => {
                $(for item in &snapshot.$items {
                    graph.labels.insert(item.id.clone().into(), item.symbol.clone());
                })+
            };
        }
        labels!(
            visions, principles, bundles, guards, skills, workflows, loadouts
        );
        for decision in &snapshot.decisions {
            graph
                .labels
                .insert(decision.id.clone().into(), decision.title.clone());
        }
        for patch in &snapshot.software_patches {
            if patch.status.approval_group() != ApprovalGroup::Retired {
                graph
                    .labels
                    .insert(patch.id.clone().into(), patch.name.clone());
            }
        }
        for principle in &snapshot.principles {
            if principle.grounding == GroundingMode::Any {
                graph.alternatives.insert(principle.id.clone(), Vec::new());
            }
        }
        for edge in dependency_edges(snapshot) {
            if edge.kind == RelationKind::Drops {
                if let (AnyEntityId::Skill(skill), AnyEntityId::Principle(principle)) =
                    (edge.from, edge.to)
                {
                    graph.drops.insert((skill, principle));
                }
            } else if graph.labels.contains_key(&edge.from) {
                if let AnyEntityId::Principle(id) = &edge.from
                    && let Some(parents) = graph.alternatives.get_mut(id)
                {
                    parents.push(edge.to.clone());
                }
                graph.dependents.entry(edge.to).or_default().push(edge.from);
            }
        }
        graph
    }

    pub fn report(&self, premise: &PremiseId) -> FalsificationReport {
        let root = AnyEntityId::from(premise.clone());
        let mut pending = VecDeque::from([(
            vec![root.clone()],
            None::<PrincipleId>,
            ImpactSeverity::Falls,
        )]);
        let mut seen = BTreeSet::new();
        let mut affected = BTreeMap::<AnyEntityId, ImpactedItem>::new();
        while let Some((path, origin, severity)) = pending.pop_front() {
            let Some(next) = self.dependents.get(path.last().unwrap()) else {
                continue;
            };
            for id in next {
                let (origin, severity) = match id {
                    AnyEntityId::Principle(principle) => {
                        let standing = |parent: &AnyEntityId| {
                            *parent != root
                                && affected
                                    .get(parent)
                                    .is_none_or(|item| item.severity != ImpactSeverity::Falls)
                        };
                        let impact = if severity == ImpactSeverity::Weakened
                            || self
                                .alternatives
                                .get(principle)
                                .is_some_and(|parents| parents.iter().any(standing))
                        {
                            ImpactSeverity::Weakened
                        } else {
                            ImpactSeverity::Falls
                        };
                        (Some(principle.clone()), impact)
                    }
                    AnyEntityId::Skill(skill)
                        if origin
                            .as_ref()
                            .is_some_and(|p| self.drops.contains(&(skill.clone(), p.clone()))) =>
                    {
                        continue;
                    }
                    _ => (origin.clone(), severity),
                };
                if !seen.insert((
                    id.clone(),
                    origin.clone(),
                    severity == ImpactSeverity::Falls,
                )) {
                    continue;
                }
                let mut chain = path.clone();
                chain.push(id.clone());
                if affected.get(id).is_none_or(|item| {
                    severity == ImpactSeverity::Falls && item.severity == ImpactSeverity::Weakened
                }) {
                    affected.insert(
                        id.clone(),
                        ImpactedItem {
                            id: id.clone(),
                            kind: id.kind(),
                            label: self.labels[id].clone(),
                            severity,
                            path: chain.clone(),
                        },
                    );
                }
                pending.push_back((chain, origin, severity));
            }
        }
        let items: Vec<_> = affected.into_values().collect();
        let falls_count = items
            .iter()
            .filter(|item| item.severity == ImpactSeverity::Falls)
            .count();
        let ready_to_retire = items
            .iter()
            .filter_map(|item| match &item.id {
                AnyEntityId::SoftwarePatch(id) => Some(id.clone()),
                _ => None,
            })
            .collect();
        FalsificationReport {
            ready_to_retire,
            premise_id: premise.clone(),
            falls_count,
            weakened_count: items.len() - falls_count,
            items,
        }
    }
}
