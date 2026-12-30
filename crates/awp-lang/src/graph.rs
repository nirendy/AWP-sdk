use awp_core::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Edge {
    from: AnyEntityId,
    kind: &'static str,
    to: AnyEntityId,
}

fn edges(snapshot: &WorkspaceSnapshot) -> BTreeSet<Edge> {
    let mut edges = BTreeSet::new();
    macro_rules! link {
        ($source:expr, $kind:literal, $target:expr) => {
            edges.insert(Edge {
                from: $source.id.clone().into(),
                kind: $kind,
                to: $target.clone().into(),
            });
        };
    }
    macro_rules! links {
        ($source:expr, $kind:literal, $targets:expr) => {
            for target in &$targets {
                link!($source, $kind, target);
            }
        };
    }
    for vision in &snapshot.visions {
        if let Some(parents) = snapshot.vision_parents.get(&vision.id) {
            for parent in parents {
                link!(vision, "from", parent);
            }
        }
    }
    for decision in &snapshot.decisions {
        links!(decision, "decision_serves", decision.serves);
        links!(decision, "decision_tensions", decision.tensions);
        for upstream in &decision.upstream {
            if let Some(target) = snapshot.decision_named(&decision.module, upstream) {
                link!(decision, "decision_upstream", target.id);
            }
        }
    }
    for principle in &snapshot.principles {
        links!(principle, "from_vision", principle.from_visions);
        links!(principle, "from_principle", principle.from_principles);
        for premise in snapshot
            .direct_premises
            .get(&principle.id)
            .unwrap_or(&principle.from)
        {
            link!(principle, "from", premise);
        }
    }
    for bundle in &snapshot.bundles {
        links!(bundle, "includes", bundle.principles);
        links!(bundle, "includes", bundle.bundles);
        links!(bundle, "proves", bundle.outcomes);
    }
    for guard in &snapshot.guards {
        links!(guard, "serves", guard.serves);
        links!(guard, "serves", guard.serves_tenets);
        links!(guard, "tensions", guard.tensions_tenets);
        links!(guard, "tensions", guard.tensions);
    }
    for skill in &snapshot.skills {
        links!(skill, "uses", skill.use_principles);
        links!(skill, "uses", skill.use_bundles);
        links!(skill, "drops", skill.drop_principles);
        links!(skill, "proves", skill.outcomes);
        for route in &skill.routes {
            link!(skill, "routes", route.target);
        }
    }
    for flow in &snapshot.workflows {
        links!(flow, "from", flow.premises);
        links!(flow, "uses", flow.principles);
        for step in &flow.steps {
            if let Some(target) = step.invocation() {
                link!(flow, "includes", target);
            }
        }
    }
    for loadout in &snapshot.loadouts {
        links!(loadout, "uses", loadout.use_principles);
        links!(loadout, "uses", loadout.use_bundles);
        links!(loadout, "includes", loadout.skills);
    }
    for profile in &snapshot.profiles {
        links!(profile, "includes", profile.loadouts);
    }
    for overlay in &snapshot.overlays {
        if snapshot.skill(&overlay.target).is_some()
            || !snapshot
                .catalog_add_ons
                .iter()
                .any(|asset| asset.span == overlay.span)
        {
            link!(overlay, "compiles_to", overlay.target);
        }
    }
    edges
}

pub(crate) fn dependencies(
    snapshot: &WorkspaceSnapshot,
) -> impl Iterator<Item = (AnyEntityId, AnyEntityId)> + use<> {
    edges(snapshot).into_iter().map(|edge| (edge.from, edge.to))
}

fn reachable(roots: Vec<AnyEntityId>, edges: &BTreeSet<Edge>) -> BTreeSet<AnyEntityId> {
    let mut next = BTreeMap::<_, Vec<_>>::new();
    for edge in edges {
        if edge.kind != "drops" {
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
    let edges = edges(snapshot);
    let mut nodes = BTreeMap::new();
    macro_rules! add {
        ($($items:ident),+) => {
            let mut roots = Vec::new();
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
        for principle in &snapshot.principles {
            if principle.grounding == GroundingMode::Any {
                graph.alternatives.insert(principle.id.clone(), Vec::new());
            }
        }
        for edge in edges(snapshot) {
            if edge.kind == "drops" {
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
        FalsificationReport {
            premise_id: premise.clone(),
            falls_count,
            weakened_count: items.len() - falls_count,
            items,
        }
    }
}
