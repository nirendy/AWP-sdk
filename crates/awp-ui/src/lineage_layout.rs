use awp_core::{
    AnyEntityId, Bundle, BundleId, GroundingMode, OutcomeId, PremiseId, PrincipleId, SkillId,
    WorkspaceSnapshot,
};
use egui::{Pos2, Rect, Vec2};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub(crate) const NODE_SIZE: Vec2 = Vec2::new(216.0, 46.0);
const COLUMN_STEP: f32 = NODE_SIZE.x + 132.0;
const ROW_STEP: f32 = NODE_SIZE.y + 14.0;
const ORDER_SWEEPS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineageScope {
    Workspace,
    Skill(SkillId),
    Bundle(BundleId),
    Principle(PrincipleId),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Node {
    pub id: AnyEntityId,
    pub title: String,
    pub summary: String,
    pub grounding: Option<GroundingMode>,
    pub column: usize,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Edge {
    pub from: usize,
    pub to: usize,
    pub grounding: GroundingMode,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Lineage {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

struct Selection {
    premises: HashSet<PremiseId>,
    principles: HashSet<PrincipleId>,
    outcomes: HashSet<OutcomeId>,
    proofs: BTreeSet<(PrincipleId, OutcomeId)>,
}

fn closure<'a>(snapshot: &'a WorkspaceSnapshot, roots: &[BundleId]) -> Vec<&'a Bundle> {
    let mut pending = roots.to_vec();
    let mut visited = HashSet::new();
    let mut bundles = Vec::new();
    while let Some(id) = pending.pop() {
        if visited.insert(id.clone())
            && let Some(bundle) = snapshot.bundle(&id)
        {
            pending.extend(bundle.bundles.iter().cloned());
            bundles.push(bundle);
        }
    }
    bundles
}

fn bundle_principles(snapshot: &WorkspaceSnapshot, roots: &[BundleId]) -> Vec<PrincipleId> {
    closure(snapshot, roots)
        .into_iter()
        .flat_map(|bundle| bundle.principles.iter().cloned())
        .collect()
}

fn pairs(
    principles: &[PrincipleId],
    outcomes: &[OutcomeId],
    proofs: &mut BTreeSet<(PrincipleId, OutcomeId)>,
) {
    for principle in principles {
        proofs.extend(
            outcomes
                .iter()
                .map(|outcome| (principle.clone(), outcome.clone())),
        );
    }
}

impl Selection {
    fn new(snapshot: &WorkspaceSnapshot, scope: &LineageScope) -> Self {
        let mut proofs = BTreeSet::new();
        let mut principles: HashSet<PrincipleId> = HashSet::new();
        let mut outcomes: HashSet<OutcomeId> = HashSet::new();
        let (bundles, skills) = match scope {
            LineageScope::Workspace | LineageScope::Principle(_) => (
                snapshot.bundles.iter().collect(),
                snapshot.skills.iter().collect(),
            ),
            LineageScope::Skill(id) => {
                let skills: Vec<_> = snapshot.skill(id).into_iter().collect();
                let roots = skills
                    .first()
                    .map_or(&[][..], |skill| skill.use_bundles.as_slice());
                (closure(snapshot, roots), skills)
            }
            LineageScope::Bundle(id) => (closure(snapshot, std::slice::from_ref(id)), Vec::new()),
        };
        for bundle in &bundles {
            let members = bundle_principles(snapshot, std::slice::from_ref(&bundle.id));
            pairs(&members, &bundle.outcomes, &mut proofs);
            outcomes.extend(bundle.outcomes.iter().cloned());
            if matches!(scope, LineageScope::Bundle(_)) {
                principles.extend(members);
            }
        }
        for skill in &skills {
            let members = snapshot.effective_principles_for_skill(&skill.id);
            pairs(&members, &skill.outcomes, &mut proofs);
            outcomes.extend(skill.outcomes.iter().cloned());
            if matches!(scope, LineageScope::Skill(_)) {
                principles.extend(members);
            }
        }
        match scope {
            LineageScope::Workspace => {
                principles.extend(snapshot.principles.iter().map(|item| item.id.clone()));
                outcomes.extend(snapshot.outcomes.iter().map(|item| item.id.clone()));
            }
            LineageScope::Principle(id) => {
                principles.insert(id.clone());
                outcomes = proofs
                    .iter()
                    .filter(|proof| &proof.0 == id)
                    .map(|proof| proof.1.clone())
                    .collect();
            }
            LineageScope::Skill(_) | LineageScope::Bundle(_) => {}
        }
        let premises = if *scope == LineageScope::Workspace {
            snapshot
                .premises
                .iter()
                .map(|item| item.id.clone())
                .collect()
        } else {
            snapshot
                .principles
                .iter()
                .filter(|item| principles.contains(&item.id))
                .flat_map(|item| item.from.iter().cloned())
                .collect()
        };
        Self {
            premises,
            principles,
            outcomes,
            proofs,
        }
    }
}

impl Lineage {
    pub fn new(snapshot: &WorkspaceSnapshot, scope: &LineageScope) -> Self {
        let selection = Selection::new(snapshot, scope);
        let mut nodes = Vec::new();
        for item in &snapshot.premises {
            if selection.premises.contains(&item.id) {
                nodes.push(node(
                    0,
                    item.id.clone(),
                    &item.symbol,
                    &item.statement,
                    None,
                ));
            }
        }
        for item in &snapshot.principles {
            if selection.principles.contains(&item.id) {
                let grounding = (!item.from.is_empty()).then_some(item.grounding);
                nodes.push(node(
                    1,
                    item.id.clone(),
                    &item.symbol,
                    &item.rule,
                    grounding,
                ));
            }
        }
        for item in &snapshot.outcomes {
            if selection.outcomes.contains(&item.id) {
                nodes.push(node(2, item.id.clone(), &item.symbol, &item.check, None));
            }
        }
        let index: HashMap<_, _> = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.id.clone(), index))
            .collect();
        let find = |id: AnyEntityId| index.get(&id).copied();
        let mut links = BTreeMap::new();
        for item in &snapshot.principles {
            let Some(to) = find(item.id.clone().into()) else {
                continue;
            };
            for from in item.from.iter().filter_map(|id| find(id.clone().into())) {
                links.insert((from, to), item.grounding);
            }
        }
        for (principle, outcome) in &selection.proofs {
            if let (Some(from), Some(to)) =
                (find(principle.clone().into()), find(outcome.clone().into()))
            {
                links.insert((from, to), GroundingMode::All);
            }
        }
        let edges = links
            .into_iter()
            .map(|((from, to), grounding)| Edge {
                from,
                to,
                grounding,
            })
            .collect();
        let mut lineage = Self { nodes, edges };
        lineage.arrange();
        lineage
    }

    fn arrange(&mut self) {
        let mut columns: [Vec<usize>; 3] = Default::default();
        for (index, node) in self.nodes.iter().enumerate() {
            columns[node.column].push(index);
        }
        let mut neighbors = vec![Vec::new(); self.nodes.len()];
        for edge in &self.edges {
            neighbors[edge.from].push(edge.to);
            neighbors[edge.to].push(edge.from);
        }
        let mut height = vec![0.0_f32; self.nodes.len()];
        for column in &columns {
            place(column, &mut height);
        }
        for _ in 0..ORDER_SWEEPS {
            for column in [1, 2, 1, 0] {
                let center: HashMap<_, _> = columns[column]
                    .iter()
                    .map(|&index| {
                        let near = &neighbors[index];
                        let mean = near.iter().map(|&other| height[other]).sum::<f32>()
                            / near.len() as f32;
                        (index, if near.is_empty() { f32::MAX } else { mean })
                    })
                    .collect();
                columns[column].sort_by(|a, b| center[a].total_cmp(&center[b]));
                place(&columns[column], &mut height);
            }
        }
        for node in &mut self.nodes {
            node.rect = node
                .rect
                .translate(Vec2::new(node.column as f32 * COLUMN_STEP, 0.0));
        }
        for (node, y) in self.nodes.iter_mut().zip(height) {
            node.rect = node.rect.translate(Vec2::new(0.0, y));
        }
    }

    pub fn bounds(&self) -> Rect {
        Rect::from_min_max(
            Pos2::new(0.0, 0.0),
            Pos2::new(COLUMN_STEP * 2.0 + NODE_SIZE.x, 0.0),
        )
        .union(
            self.nodes
                .iter()
                .fold(Rect::NOTHING, |bounds, node| bounds.union(node.rect)),
        )
    }

    pub fn hit(&self, point: Pos2) -> Option<usize> {
        self.nodes.iter().position(|node| node.rect.contains(point))
    }

    pub fn find(&self, id: &AnyEntityId) -> Option<usize> {
        self.nodes.iter().position(|node| &node.id == id)
    }

    pub fn trace(&self, start: usize) -> Trace {
        let mut trace = Trace {
            nodes: HashSet::from([start]),
            edges: HashSet::new(),
        };
        trace.follow(&self.edges, start, |edge| (edge.from, edge.to));
        trace.follow(&self.edges, start, |edge| (edge.to, edge.from));
        trace
    }
}

pub(crate) struct Trace {
    pub nodes: HashSet<usize>,
    pub edges: HashSet<usize>,
}

impl Trace {
    fn follow(&mut self, edges: &[Edge], start: usize, step: impl Fn(&Edge) -> (usize, usize)) {
        let mut pending = vec![start];
        let mut seen = HashSet::from([start]);
        while let Some(current) = pending.pop() {
            for (index, edge) in edges.iter().enumerate() {
                let (near, far) = step(edge);
                if near == current {
                    self.edges.insert(index);
                    if seen.insert(far) {
                        pending.push(far);
                    }
                }
            }
        }
        self.nodes.extend(seen);
    }
}

fn place(column: &[usize], height: &mut [f32]) {
    let middle = (column.len() as f32 - 1.0) * 0.5;
    for (row, &index) in column.iter().enumerate() {
        height[index] = (row as f32 - middle) * ROW_STEP;
    }
}

fn node(
    column: usize,
    id: impl Into<AnyEntityId>,
    title: &str,
    summary: &str,
    grounding: Option<GroundingMode>,
) -> Node {
    Node {
        id: id.into(),
        title: title.to_owned(),
        summary: summary.to_owned(),
        grounding,
        column,
        rect: Rect::from_min_size(Pos2::new(0.0, -NODE_SIZE.y * 0.5), NODE_SIZE),
    }
}
