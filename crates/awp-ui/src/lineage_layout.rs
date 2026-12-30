use crate::lineage_select::{Graph, Item, LaneKey, Relation, Tier};
use awp_core::{AnyEntityId, GroundingMode, Scope, SymbolKind};
use egui::{Pos2, Rect, Vec2};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub(crate) const NODE_SIZE: Vec2 = Vec2::new(216.0, 46.0);
pub(crate) const COLUMN_STEP: f32 = NODE_SIZE.x + 80.0;
const ROW_STEP: f32 = NODE_SIZE.y + 10.0;
const FAMILY_GAP: f32 = 12.0;
const BANNER_HEIGHT: f32 = 34.0;
const LANE_PADDING: f32 = 14.0;
const LANE_GAP: f32 = 12.0;
const MAX_DEPTH: usize = 5;
const CROWDED: usize = 30;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Node {
    pub id: AnyEntityId,
    pub title: String,
    pub summary: String,
    pub grounding: Option<GroundingMode>,
    pub tier: Tier,
    pub column: usize,
    pub hidden_links: usize,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Edge {
    pub from: usize,
    pub to: usize,
    pub relation: Relation,
    pub is_main: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Lane {
    pub key: LaneKey,
    pub is_open: bool,
    pub counts: BTreeMap<SymbolKind, usize>,
    pub banner: Rect,
    pub area: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Column {
    pub tier: Tier,
    pub count: usize,
    pub left: f32,
    pub right: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Lineage {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub lanes: Vec<Lane>,
    pub tiers: Vec<Column>,
    pub matches: usize,
}

pub(crate) struct Openness<'a> {
    pub chosen: &'a BTreeMap<LaneKey, bool>,
    pub focus: &'a BTreeSet<Scope>,
    pub traced: Option<&'a AnyEntityId>,
    pub search: &'a str,
}

impl Item {
    pub fn matches(&self, search: &str) -> bool {
        let holds = |text: &str| text.to_lowercase().contains(search);
        !search.is_empty() && (holds(&self.title) || holds(&self.summary))
    }
}

fn rank(scope: &Scope) -> usize {
    match scope {
        Scope::Global => 0,
        Scope::Workspace => 1,
        Scope::Project(_) => 2,
        Scope::Adviser(_) => 3,
        Scope::Loadout(_) => 4,
    }
}

fn depths(graph: &Graph, tier: Tier) -> Vec<usize> {
    let mut parents = vec![Vec::new(); graph.items.len()];
    for &(from, to, _) in &graph.links {
        if graph.items[from].tier() == tier && graph.items[to].tier() == tier {
            parents[to].push(from);
        }
    }
    let mut depth = vec![0; graph.items.len()];
    for _ in 0..MAX_DEPTH {
        for index in 0..depth.len() {
            let above = parents[index].iter().map(|&parent| depth[parent] + 1).max();
            depth[index] = above.unwrap_or(0).min(MAX_DEPTH);
        }
    }
    let mut used: Vec<_> = (0..depth.len())
        .filter(|&index| graph.items[index].tier() == tier)
        .map(|index| depth[index])
        .collect();
    used.sort_unstable();
    used.dedup();
    for value in &mut depth {
        *value = used.binary_search(value).unwrap_or(0);
    }
    depth
}

fn columns(graph: &Graph) -> (Vec<usize>, Vec<Column>) {
    let mut column = vec![0; graph.items.len()];
    let mut tiers = Vec::new();
    let mut start = 0;
    for tier in [Tier::Roots, Tier::Principles, Tier::Downstream] {
        let depth = match tier {
            Tier::Downstream => vec![0; graph.items.len()],
            _ => depths(graph, tier),
        };
        let members: Vec<_> = (0..graph.items.len())
            .filter(|&index| graph.items[index].tier() == tier)
            .collect();
        let Some(width) = members.iter().map(|&index| depth[index] + 1).max() else {
            continue;
        };
        for &index in &members {
            column[index] = start + depth[index];
        }
        let left = start as f32 * COLUMN_STEP;
        start += width;
        tiers.push(Column {
            tier,
            count: members.len(),
            left,
            right: start as f32 * COLUMN_STEP - (COLUMN_STEP - NODE_SIZE.x),
        });
    }
    (column, tiers)
}

struct Lanes {
    lanes: Vec<Lane>,
    members: Vec<Vec<usize>>,
}

fn lanes(graph: &Graph, openness: &Openness<'_>) -> Lanes {
    let mut groups: BTreeMap<(usize, &LaneKey), Vec<usize>> = BTreeMap::new();
    for (index, item) in graph.items.iter().enumerate() {
        let key = (rank(&item.lane.0), &item.lane);
        groups.entry(key).or_default().push(index);
    }
    let is_small = graph.items.len() <= CROWDED;
    let is_wanted = |scope: &Scope| match openness.focus.is_empty() {
        true => *scope == Scope::Global,
        false => openness.focus.contains(scope),
    };
    let has_default = groups.keys().any(|(_, key)| is_wanted(&key.0));
    let mut lanes = Vec::new();
    let mut members = Vec::new();
    for ((_, key), items) in groups {
        let mut counts = BTreeMap::new();
        for &index in &items {
            *counts.entry(graph.items[index].id.kind()).or_default() += 1;
        }
        let holds = |wanted: &dyn Fn(&Item) -> bool| items.iter().any(|&i| wanted(&graph.items[i]));
        let is_default = if has_default {
            is_wanted(&key.0)
        } else {
            lanes.is_empty()
        };
        let chosen = openness.chosen.get(key).copied();
        let is_open = chosen.unwrap_or(is_small || is_default)
            || holds(&|item| Some(&item.id) == openness.traced)
            || (chosen.is_none() && holds(&|item| item.matches(openness.search)));
        lanes.push(Lane {
            key: key.clone(),
            is_open,
            counts,
            banner: Rect::NOTHING,
            area: Rect::NOTHING,
        });
        members.push(items);
    }
    Lanes { lanes, members }
}

fn main_parents(graph: &Graph, column: &[usize]) -> Vec<Option<usize>> {
    let mut parents: Vec<Option<(usize, usize)>> = vec![None; graph.items.len()];
    for &(from, to, relation) in &graph.links {
        let is_shared = graph.items[from].lane == graph.items[to].lane;
        if !is_shared || column[from] >= column[to] {
            continue;
        }
        let distance =
            (column[to] - column[from]) * 2 + usize::from(relation == Relation::Tensions);
        if parents[to].is_none_or(|(_, known)| distance < known) {
            parents[to] = Some((from, distance));
        }
    }
    parents
        .into_iter()
        .map(|parent| parent.map(|(from, _)| from))
        .collect()
}

struct Forest<'a> {
    children: Vec<Vec<usize>>,
    column: &'a [usize],
    top: Vec<f32>,
}

impl Forest<'_> {
    fn place(&mut self, node: usize, top: f32) -> f32 {
        self.top[node] = top;
        let mut children = std::mem::take(&mut self.children[node]);
        children.sort_by_key(|&child| (self.column[child], child));
        let mut bottom = top;
        for child in children {
            bottom = self.place(child, bottom);
        }
        bottom.max(top + ROW_STEP)
    }

    fn lane(&mut self, members: &[usize], parents: &[Option<usize>], top: f32) -> f32 {
        let roots = members.iter().filter(|&&index| parents[index].is_none());
        let (alone, trees): (Vec<usize>, Vec<usize>) =
            roots.partition(|&&index| self.children[index].is_empty());
        let mut bottom = top;
        for root in trees {
            bottom = self.place(root, bottom) + FAMILY_GAP;
        }
        let mut free: HashMap<usize, f32> = HashMap::new();
        for index in alone {
            let next = free.entry(self.column[index]).or_insert(bottom);
            self.top[index] = *next;
            *next += ROW_STEP;
        }
        free.into_values().fold(bottom, f32::max)
    }
}

impl Lineage {
    pub fn new(graph: Graph, openness: &Openness<'_>) -> Self {
        let (column, tiers) = columns(&graph);
        let parents = main_parents(&graph, &column);
        let Lanes { mut lanes, members } = lanes(&graph, openness);
        let mut children = vec![Vec::new(); graph.items.len()];
        for (index, parent) in parents.iter().enumerate() {
            if let Some(parent) = parent {
                children[*parent].push(index);
            }
        }
        let mut forest = Forest {
            children,
            column: &column,
            top: vec![0.0; graph.items.len()],
        };
        let left = -LANE_PADDING;
        let right = tiers.last().map_or(0.0, |tier| tier.right) + LANE_PADDING;
        let mut is_shown = vec![false; graph.items.len()];
        let mut top = 0.0;
        for (lane, members) in lanes.iter_mut().zip(&members) {
            let start = top;
            lane.banner =
                Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, top + BANNER_HEIGHT));
            top += BANNER_HEIGHT;
            if lane.is_open {
                top = forest.lane(members, &parents, top + LANE_PADDING);
                for &index in members {
                    is_shown[index] = true;
                }
            }
            lane.area = Rect::from_min_max(Pos2::new(left, start), Pos2::new(right, top));
            top += LANE_GAP;
        }
        let matches = graph
            .items
            .iter()
            .filter(|item| item.matches(openness.search));
        let mut lineage = Self {
            matches: matches.count(),
            lanes,
            tiers,
            ..Self::default()
        };
        let top = forest.top;
        lineage.fill(graph, &column, &top, (&is_shown, &parents));
        lineage
    }

    fn fill(
        &mut self,
        graph: Graph,
        column: &[usize],
        top: &[f32],
        (is_shown, parents): (&[bool], &[Option<usize>]),
    ) {
        let mut place = vec![None; graph.items.len()];
        for (index, item) in graph.items.into_iter().enumerate() {
            if is_shown[index] {
                place[index] = Some(self.nodes.len());
                let corner = Pos2::new(column[index] as f32 * COLUMN_STEP, top[index]);
                self.nodes.push(Node {
                    tier: item.tier(),
                    id: item.id,
                    title: item.title,
                    summary: item.summary,
                    grounding: item.grounding,
                    column: column[index],
                    hidden_links: 0,
                    rect: Rect::from_min_size(corner, NODE_SIZE),
                });
            }
        }
        for (from, to, relation) in graph.links {
            match (place[from], place[to]) {
                (Some(start), Some(end)) => self.edges.push(Edge {
                    from: start,
                    to: end,
                    relation,
                    is_main: parents[to] == Some(from),
                }),
                (Some(node), None) | (None, Some(node)) => self.nodes[node].hidden_links += 1,
                (None, None) => {}
            }
        }
    }

    pub fn bounds(&self) -> Rect {
        let areas = self.lanes.iter().map(|lane| lane.area);
        areas.fold(Rect::NOTHING, Rect::union)
    }

    pub fn hit(&self, point: Pos2) -> Option<usize> {
        self.nodes.iter().position(|node| node.rect.contains(point))
    }

    pub fn banner_at(&self, point: Pos2) -> Option<&Lane> {
        self.lanes.iter().find(|lane| lane.banner.contains(point))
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

pub(crate) fn header_rects(spans: &[(f32, f32)], bounds: Rect, gap: f32) -> Vec<Rect> {
    let mut taken = bounds.left();
    spans
        .iter()
        .enumerate()
        .map(|(index, &(left, right))| {
            let following = spans
                .get(index + 1)
                .map_or(bounds.right(), |next| next.0 - gap);
            let left = left.max(taken);
            let right = right.min(following).min(bounds.right()).max(left);
            taken = right + gap;
            Rect::from_min_max(
                Pos2::new(left, bounds.top()),
                Pos2::new(right, bounds.bottom()),
            )
        })
        .collect()
}
