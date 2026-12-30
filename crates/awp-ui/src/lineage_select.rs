use crate::view_filter::{Index, ViewFilter};
use awp_core::{
    AnyEntityId, Bundle, BundleId, GroundingMode, ModuleId, OutcomeId, PrincipleId, Scope, SkillId,
    SymbolInfo, VisionId, WorkspaceSnapshot,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineageScope {
    Workspace,
    Skill(SkillId),
    Bundle(BundleId),
    Principle(PrincipleId),
    Vision(VisionId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layers {
    pub visions: bool,
    pub decisions: bool,
    pub guards: bool,
    pub skills: bool,
}

impl Default for Layers {
    fn default() -> Self {
        Self {
            visions: true,
            decisions: true,
            guards: true,
            skills: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Tier {
    Roots,
    Principles,
    Downstream,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Relation {
    Grounds(GroundingMode),
    Serves,
    Tensions,
    Proves,
    Uses,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Item {
    pub id: AnyEntityId,
    pub title: String,
    pub summary: String,
    pub grounding: Option<GroundingMode>,
    pub lane: LaneKey,
}

pub(crate) type LaneKey = (Scope, Option<ModuleId>);

fn lane_key(scope: Scope, module: &ModuleId) -> LaneKey {
    let is_shared = matches!(scope, Scope::Global | Scope::Workspace);
    (scope, is_shared.then(|| module.clone()))
}

impl Item {
    pub fn tier(&self) -> Tier {
        match self.id {
            AnyEntityId::Premise(_) | AnyEntityId::Vision(_) => Tier::Roots,
            AnyEntityId::Principle(_) => Tier::Principles,
            _ => Tier::Downstream,
        }
    }
}

pub(crate) type Link = (usize, usize, Relation);

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Graph {
    pub items: Vec<Item>,
    pub links: Vec<Link>,
}

type Proof = (PrincipleId, OutcomeId);
type Parents = Vec<(AnyEntityId, Relation)>;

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

fn pairs(principles: &[PrincipleId], outcomes: &[OutcomeId], proofs: &mut BTreeSet<Proof>) {
    for principle in principles {
        let outcomes = outcomes.iter();
        proofs.extend(outcomes.map(|outcome| (principle.clone(), outcome.clone())));
    }
}

struct Selection<'a> {
    snapshot: &'a WorkspaceSnapshot,
    index: Index<'a>,
    filter: ViewFilter<'a>,
    layers: Layers,
    parents: HashMap<AnyEntityId, Parents>,
    chosen: HashSet<AnyEntityId>,
    proofs: BTreeSet<Proof>,
}

impl Selection<'_> {
    fn keeps(&self, id: &AnyEntityId, file: &awp_core::FileId) -> bool {
        (self.filter.keep)(&self.index.scope(id, file))
    }

    fn collect_parents(&mut self) {
        let snapshot = self.snapshot;
        let grounds = Relation::Grounds(GroundingMode::All);
        for vision in &snapshot.visions {
            let parents = snapshot.vision_parents.get(&vision.id);
            let parents = parents.into_iter().flatten().cloned();
            let parents = parents.map(|id| (id, grounds)).collect();
            self.parents.insert(vision.id.clone().into(), parents);
        }
        for principle in &snapshot.principles {
            let grounds = Relation::Grounds(principle.grounding);
            let premises = snapshot
                .direct_premises
                .get(&principle.id)
                .unwrap_or(&principle.from);
            let premises = premises.iter().cloned().map(AnyEntityId::from);
            let visions = principle.from_visions.iter().cloned();
            let above = principle.from_principles.iter().cloned();
            let parents = premises
                .chain(visions.map(AnyEntityId::from))
                .chain(above.map(AnyEntityId::from))
                .map(|id| (id, grounds))
                .collect();
            self.parents.insert(principle.id.clone().into(), parents);
        }
        let tenets = |served: &[AnyEntityId], strained: &[AnyEntityId]| -> Parents {
            let served = served.iter().cloned().map(|id| (id, Relation::Serves));
            let strained = strained.iter().cloned();
            served
                .chain(strained.map(|id| (id, Relation::Tensions)))
                .collect()
        };
        if self.layers.decisions {
            for item in &snapshot.decisions {
                let parents = tenets(&item.serves, &item.tensions);
                self.parents.insert(item.id.clone().into(), parents);
            }
        }
        if self.layers.guards {
            for item in &snapshot.guards {
                let mut parents = tenets(&item.serves_tenets, &item.tensions_tenets);
                let plain = [
                    (&item.serves, Relation::Serves),
                    (&item.tensions, Relation::Tensions),
                ];
                for (ids, relation) in plain {
                    for id in ids.iter().cloned().map(AnyEntityId::from) {
                        if !parents.iter().any(|(known, _)| *known == id) {
                            parents.push((id, relation));
                        }
                    }
                }
                self.parents.insert(item.id.clone().into(), parents);
            }
        }
    }

    fn collect_proofs(&mut self, scope: &LineageScope) {
        let snapshot = self.snapshot;
        let whole = !matches!(scope, LineageScope::Skill(_) | LineageScope::Bundle(_));
        let bundles = match scope {
            LineageScope::Skill(id) => closure(
                snapshot,
                snapshot.skill(id).map_or(&[], |skill| &skill.use_bundles),
            ),
            LineageScope::Bundle(id) => closure(snapshot, std::slice::from_ref(id)),
            _ => snapshot.bundles.iter().collect(),
        };
        for bundle in bundles {
            let members: Vec<_> = closure(snapshot, std::slice::from_ref(&bundle.id))
                .into_iter()
                .flat_map(|bundle| bundle.principles.iter().cloned())
                .collect();
            pairs(&members, &bundle.outcomes, &mut self.proofs);
            if !whole {
                let outcomes = bundle.outcomes.iter().cloned();
                self.chosen.extend(outcomes.map(AnyEntityId::from));
            }
            if matches!(scope, LineageScope::Bundle(_)) {
                self.chosen
                    .extend(members.into_iter().map(AnyEntityId::from));
            }
        }
        for skill in &snapshot.skills {
            let shown = whole || *scope == LineageScope::Skill(skill.id.clone());
            let bare = skill.use_principles.is_empty() && skill.use_bundles.is_empty();
            if !shown || (whole && bare) {
                continue;
            }
            let members = snapshot.effective_principles_for_skill(&skill.id);
            pairs(&members, &skill.outcomes, &mut self.proofs);
            let members = members.into_iter().map(AnyEntityId::from);
            if !whole {
                let outcomes = skill.outcomes.iter().cloned();
                self.chosen.extend(outcomes.map(AnyEntityId::from));
                self.chosen.extend(members.clone());
                self.chosen.insert(skill.id.clone().into());
            }
            if self.layers.skills {
                let parents = members.map(|id| (id, Relation::Uses)).collect();
                self.parents.insert(skill.id.clone().into(), parents);
            }
        }
    }

    fn choose(&mut self, scope: &LineageScope) {
        let center: AnyEntityId = match scope {
            LineageScope::Principle(id) => id.clone().into(),
            LineageScope::Vision(id) => id.clone().into(),
            LineageScope::Workspace => {
                self.choose_kept();
                return self.add_ancestors();
            }
            LineageScope::Skill(_) | LineageScope::Bundle(_) => return self.add_ancestors(),
        };
        self.chosen.insert(center.clone());
        self.add_ancestors();
        let below = self.parents.iter().filter(|(_, parents)| {
            let mut parents = parents.iter();
            parents.any(|(id, _)| *id == center)
        });
        self.chosen.extend(below.map(|(id, _)| id.clone()));
        let proven = self.proofs.iter().filter(
            |(principle, _)| matches!(&center, AnyEntityId::Principle(id) if id == principle),
        );
        self.chosen
            .extend(proven.map(|(_, outcome)| outcome.clone().into()));
    }

    fn choose_kept(&mut self) {
        let snapshot = self.snapshot;
        let mut kept: Vec<AnyEntityId> = Vec::new();
        macro_rules! keep {
            ($($items:ident),+) => {
                $(for item in &snapshot.$items {
                    let id = AnyEntityId::from(item.id.clone());
                    if self.keeps(&id, &item.span.file) {
                        kept.push(id);
                    }
                })+
            };
        }
        keep!(premises, visions, principles, outcomes);
        macro_rules! keep_linked {
            ($($items:ident),+) => {
                $(for item in &snapshot.$items {
                    let id = AnyEntityId::from(item.id.clone());
                    let linked = self.parents.get(&id).is_some_and(|list| !list.is_empty());
                    if linked && self.keeps(&id, &item.span.file) {
                        kept.push(id);
                    }
                })+
            };
        }
        keep_linked!(decisions, guards, skills);
        self.chosen.extend(kept);
    }

    fn add_ancestors(&mut self) {
        let mut pending: Vec<_> = self.chosen.iter().cloned().collect();
        while let Some(id) = pending.pop() {
            for (parent, _) in self.parents.get(&id).into_iter().flatten() {
                if self.chosen.insert(parent.clone()) {
                    pending.push(parent.clone());
                }
            }
        }
    }

    fn graph(self) -> Graph {
        let snapshot = self.snapshot;
        let mut items = Vec::new();
        let mut add = |id: AnyEntityId, (symbol, text): (&str, &str), grounding, module, file| {
            if self.chosen.contains(&id) {
                items.push(Item {
                    title: self
                        .index
                        .symbol(&id)
                        .map_or(symbol, SymbolInfo::label)
                        .to_owned(),
                    summary: text.to_owned(),
                    grounding,
                    lane: lane_key(self.index.scope(&id, file), module),
                    id,
                });
            }
        };
        macro_rules! add {
            ($items:ident, $text:ident) => {
                for item in &snapshot.$items {
                    let id = item.id.clone().into();
                    let text = (item.symbol.as_str(), item.$text.as_str());
                    add(id, text, None, &item.module, &item.span.file);
                }
            };
        }
        if self.layers.visions {
            add!(visions, statement);
        }
        add!(premises, statement);
        for item in &snapshot.principles {
            let parents = self.parents.get(&item.id.clone().into());
            let grounds = parents.is_some_and(|parents| !parents.is_empty());
            let grounding = grounds.then_some(item.grounding);
            let id = item.id.clone().into();
            let text = (item.symbol.as_str(), item.rule.as_str());
            add(id, text, grounding, &item.module, &item.span.file);
        }
        add!(outcomes, check);
        if self.layers.decisions {
            add!(decisions, summary);
        }
        if self.layers.guards {
            add!(guards, prevents);
        }
        if self.layers.skills {
            add!(skills, trigger);
        }
        let index: HashMap<_, _> = items
            .iter()
            .enumerate()
            .map(|(index, item)| (&item.id, index))
            .collect();
        let mut links: BTreeMap<(usize, usize), Relation> = BTreeMap::new();
        for (to, item) in items.iter().enumerate() {
            for (parent, relation) in self.parents.get(&item.id).into_iter().flatten() {
                if let Some(&from) = index.get(parent)
                    && from != to
                {
                    links.entry((from, to)).or_insert(*relation);
                }
            }
        }
        for (principle, outcome) in self.proofs {
            let (principle, outcome) = (principle.into(), outcome.into());
            let ends: (Option<&usize>, _) = (
                index.get::<AnyEntityId>(&principle),
                index.get::<AnyEntityId>(&outcome),
            );
            if let (Some(&from), Some(&to)) = ends {
                links.insert((from, to), Relation::Proves);
            }
        }
        let links = links
            .into_iter()
            .map(|((from, to), relation)| (from, to, relation))
            .collect();
        Graph { items, links }
    }
}

impl Graph {
    pub fn new(
        snapshot: &WorkspaceSnapshot,
        scope: &LineageScope,
        filter: ViewFilter<'_>,
        layers: Layers,
    ) -> Self {
        let mut selection = Selection {
            snapshot,
            index: Index::new(snapshot),
            filter,
            layers,
            parents: HashMap::new(),
            chosen: HashSet::new(),
            proofs: BTreeSet::new(),
        };
        selection.collect_parents();
        selection.collect_proofs(scope);
        selection.choose(scope);
        selection.graph()
    }
}
