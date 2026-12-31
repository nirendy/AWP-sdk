use crate::{
    AnyEntityId, DiagnosticCode, HarnessRecord, Loadout, LoadoutId, Profile, ProfileId, Skill,
    SkillId,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Not,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InheritedItem {
    pub item: String,
    pub from: AnyEntityId,
    #[serde(default, skip_serializing_if = "Not::not")]
    pub excluded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InheritancePlan<K> {
    pub order: Vec<K>,
    pub cycles: Vec<Vec<K>>,
}

pub fn plan_inheritance<K: Ord + Clone>(parents: &BTreeMap<K, Vec<K>>) -> InheritancePlan<K> {
    walk_dependencies(parents.keys().cloned(), |id| {
        parents.get(id).map(|links| links.iter().cloned())
    })
}

pub fn walk_dependencies<K: Ord + Clone, I: IntoIterator<Item = K>>(
    roots: impl IntoIterator<Item = K>,
    dependencies: impl Fn(&K) -> Option<I>,
) -> InheritancePlan<K> {
    let mut order = Vec::new();
    let mut cycles = Vec::new();
    let mut cyclic = BTreeSet::new();
    let mut settled = BTreeSet::new();
    let mut active = BTreeMap::new();
    let mut trail = Vec::new();
    for root in roots {
        if settled.contains(&root) {
            continue;
        }
        let Some(links) = dependencies(&root) else {
            continue;
        };
        active.insert(root.clone(), 0);
        trail.push((root, links.into_iter()));
        while let Some((_, links)) = trail.last_mut() {
            let Some(next) = links.next() else {
                let (node, _) = trail.pop().unwrap();
                active.remove(&node);
                settled.insert(node.clone());
                order.push(node);
                continue;
            };
            if let Some(&start) = active.get(&next) {
                let mut path: Vec<_> = trail[start..].iter().map(|(id, _)| id.clone()).collect();
                cyclic.extend(path.iter().cloned());
                path.push(next);
                cycles.push(path);
            } else if !settled.contains(&next)
                && let Some(links) = dependencies(&next)
            {
                active.insert(next.clone(), trail.len());
                trail.push((next, links.into_iter()));
            }
        }
    }
    order.retain(|node| !cyclic.contains(node));
    InheritancePlan { order, cycles }
}

pub(crate) fn compose<T, K: Ord + Clone>(
    items: &mut [T],
    id: impl Fn(&T) -> &K,
    parents: impl Fn(&T) -> &[K],
    mut settle: impl FnMut(&mut T, &[&T]),
) -> Vec<Vec<K>> {
    let mut by_id: BTreeMap<_, _> = items
        .iter_mut()
        .map(|item| (id(item).clone(), item))
        .collect();
    let plan = walk_dependencies(by_id.keys().cloned(), |key| {
        by_id.get(key).map(|item| parents(item).iter().cloned())
    });
    for key in plan.order {
        let item = by_id.remove(&key).unwrap();
        let bases: Vec<_> = parents(item)
            .iter()
            .filter_map(|key| by_id.get(key).map(|base| &**base))
            .collect();
        settle(item, &bases);
        by_id.insert(key, item);
    }
    plan.cycles
}

struct Members<'a> {
    exclude: &'a [String],
    owner: AnyEntityId,
    base: Option<AnyEntityId>,
    items: Vec<InheritedItem>,
}

impl Members<'_> {
    fn record(&mut self, item: String, from: AnyEntityId, excluded: bool) {
        if !self.items.iter().any(|known| known.item == item) {
            self.items.push(InheritedItem {
                item,
                from,
                excluded,
            });
        }
    }

    fn merge<T: Clone + PartialEq>(
        &mut self,
        own: &mut Vec<T>,
        base: Option<&Vec<T>>,
        key: impl Fn(&T) -> String,
    ) {
        let mut merged = Vec::new();
        if let (Some(base), Some(from)) = (base, self.base.clone()) {
            for item in base.iter().filter(|item| !own.contains(item)) {
                let key = key(item);
                let excluded = self.exclude.contains(&key);
                self.record(key, from.clone(), excluded);
                if !excluded {
                    merged.push(item.clone());
                }
            }
        }
        for item in own.drain(..) {
            let key = key(&item);
            if self.exclude.contains(&key) {
                self.record(key, self.owner.clone(), true);
            } else {
                merged.push(item);
            }
        }
        *own = merged;
    }

    fn carry_exclusions(&mut self, base: &[InheritedItem], own: &BTreeSet<String>) {
        let Some(from) = self.base.clone() else {
            return;
        };
        for past in base.iter().filter(|past| past.excluded) {
            if !own.contains(&past.item) {
                self.record(past.item.clone(), from.clone(), true);
            }
        }
    }
}

fn inherit_exclusions(exclude: &mut Vec<String>, base: &[String], own: &BTreeSet<String>) {
    for id in base {
        if !own.contains(id) && !exclude.contains(id) {
            exclude.push(id.clone());
        }
    }
}

impl Loadout {
    pub fn member_ids(&self) -> BTreeSet<String> {
        let mut ids: BTreeSet<_> = self.add_ons.iter().cloned().collect();
        ids.extend(self.skills.iter().map(ToString::to_string));
        ids.extend(self.policies.iter().map(ToString::to_string));
        ids.extend(self.nested_loadouts.iter().map(ToString::to_string));
        ids.extend(self.use_principles.iter().map(ToString::to_string));
        ids.extend(self.use_bundles.iter().map(ToString::to_string));
        ids
    }
}

pub fn compose_loadouts(loadouts: &mut [Loadout]) -> Vec<Vec<LoadoutId>> {
    compose(
        loadouts,
        |item| &item.id,
        |item| item.extends.as_slice(),
        |item, bases| settle_loadout(item, bases.first().copied()),
    )
}

fn settle_loadout(loadout: &mut Loadout, base: Option<&Loadout>) {
    if !loadout.inherited.is_empty() {
        return;
    }
    let own = loadout.member_ids();
    let mut exclude = std::mem::take(&mut loadout.exclude);
    if let Some(base) = base {
        inherit_exclusions(&mut exclude, &base.exclude, &own);
    }
    let mut members = Members {
        exclude: &exclude,
        owner: loadout.id.clone().into(),
        base: base.map(|base| base.id.clone().into()),
        items: Vec::new(),
    };
    macro_rules! merge {
        ($($field:ident),+) => {
            $(members.merge(&mut loadout.$field, base.map(|b| &b.$field), ToString::to_string);)+
        };
    }
    merge!(
        use_principles,
        use_bundles,
        skills,
        policies,
        nested_loadouts,
        add_ons
    );
    if let Some(base) = base {
        members.carry_exclusions(&base.inherited, &own);
    }
    loadout.inherited = members.items;
    loadout.exclude = exclude;
}

pub fn compose_profiles(profiles: &mut [Profile]) -> Vec<Vec<ProfileId>> {
    compose(
        profiles,
        |item| &item.id,
        |item| item.extends.as_slice(),
        |item, bases| settle_profile(item, bases.first().copied()),
    )
}

fn settle_profile(profile: &mut Profile, base: Option<&Profile>) {
    if !profile.inherited.is_empty() {
        return;
    }
    let own: BTreeSet<_> = profile
        .add_ons
        .iter()
        .cloned()
        .chain(profile.loadouts.iter().map(ToString::to_string))
        .collect();
    let mut exclude = std::mem::take(&mut profile.exclude);
    if let Some(base) = base {
        inherit_exclusions(&mut exclude, &base.exclude, &own);
    }
    let mut members = Members {
        exclude: &exclude,
        owner: profile.id.clone().into(),
        base: base.map(|base| base.id.clone().into()),
        items: Vec::new(),
    };
    members.merge(
        &mut profile.loadouts,
        base.map(|base| &base.loadouts),
        ToString::to_string,
    );
    members.merge(
        &mut profile.add_ons,
        base.map(|base| &base.add_ons),
        ToString::to_string,
    );
    if let Some(base) = base {
        let from = AnyEntityId::from(base.id.clone());
        members.carry_exclusions(&base.inherited, &own);
        if profile.harnesses.is_empty() && !base.harnesses.is_empty() {
            profile.harnesses.clone_from(&base.harnesses);
            members.record("harness".into(), from.clone(), false);
        }
        if profile.always_on_budget.is_none() && base.always_on_budget.is_some() {
            profile.always_on_budget = base.always_on_budget;
            members.record("always_on_budget".into(), from, false);
        }
    }
    profile.inherited = members.items;
    profile.exclude = exclude;
}

pub fn compose_skills(skills: &mut [Skill]) -> Vec<Vec<SkillId>> {
    compose(
        skills,
        |item| &item.id,
        |item| item.extends.as_slice(),
        |item, bases| settle_skill(item, bases.first().copied()),
    )
}

fn settle_skill(skill: &mut Skill, base: Option<&Skill>) {
    let Some(base) = base.filter(|_| skill.inherited.is_empty()) else {
        return;
    };
    let from = AnyEntityId::from(base.id.clone());
    let own: BTreeSet<_> = skill
        .use_principles
        .iter()
        .map(ToString::to_string)
        .collect();
    let dropped: Vec<_> = skill
        .drop_principles
        .iter()
        .map(ToString::to_string)
        .collect();
    let kept_drops: Vec<_> = base
        .drop_principles
        .iter()
        .filter(|id| !own.contains(id.as_str()) && !skill.drop_principles.contains(id))
        .cloned()
        .collect();
    skill.drop_principles.extend(kept_drops);
    let mut members = Members {
        exclude: &dropped,
        owner: skill.id.clone().into(),
        base: Some(from.clone()),
        items: Vec::new(),
    };
    if skill.title == skill.symbol && base.title != base.symbol {
        skill.title.clone_from(&base.title);
        members.record("title".into(), from.clone(), false);
    }
    if skill.trigger.trim().is_empty() && !base.trigger.trim().is_empty() {
        skill.trigger.clone_from(&base.trigger);
        members.record("trigger".into(), from.clone(), false);
    }
    macro_rules! text {
        ($($field:ident),+) => {
            $(if skill.$field.is_none() && base.$field.is_some() {
                skill.$field.clone_from(&base.$field);
                members.record(stringify!($field).into(), from.clone(), false);
            })+
        };
    }
    text!(description, goal, body);
    members.merge(
        &mut skill.use_principles,
        Some(&base.use_principles),
        ToString::to_string,
    );
    members.merge(
        &mut skill.use_bundles,
        Some(&base.use_bundles),
        ToString::to_string,
    );
    members.merge(
        &mut skill.outcomes,
        Some(&base.outcomes),
        ToString::to_string,
    );
    members.merge(&mut skill.escalations, Some(&base.escalations), |text| {
        format!("escalate:{text}")
    });
    macro_rules! named {
        ($field:ident, $label:literal, $key:ident) => {
            let own = &skill.$field;
            let kept = |item: &&_| !own.iter().any(|mine| same(mine, *item, |x| &x.$key));
            let kept = base.$field.iter().filter(kept).cloned().collect();
            members.merge(&mut skill.$field, Some(&kept), |item| {
                format!(concat!($label, ":{}"), item.$key)
            });
        };
    }
    named!(phases, "phase", symbol);
    named!(routes, "route", when);
    named!(notes, "note", title);
    named!(attachments, "attach", path);
    members.carry_exclusions(&base.inherited, &own);
    skill.inherited = members.items;
}

fn same<T>(left: &T, right: &T, key: impl Fn(&T) -> &String) -> bool {
    key(left) == key(right)
}

pub fn resolve_harnesses(records: &[HarnessRecord]) -> Result<Vec<HarnessRecord>, DiagnosticCode> {
    let mut resolved = records.to_vec();
    for record in &mut resolved {
        record.forget_inherited();
    }
    for record in &resolved {
        if let Some(base) = &record.extends
            && !records.iter().any(|known| &known.id == base)
        {
            return Err(DiagnosticCode::UnresolvedSymbol {
                symbol: base.clone(),
            });
        }
    }
    let cycles = compose(
        &mut resolved,
        |item| &item.id,
        |item| item.extends.as_slice(),
        |record, bases| {
            if let Some(base) = bases.first() {
                record.inherit(base);
            }
        },
    );
    match cycles.into_iter().next() {
        Some(symbols) => Err(DiagnosticCode::CycleDetected { symbols }),
        None => Ok(resolved),
    }
}

macro_rules! harness_fields {
    ($action:ident) => {
        $action!(
            instruction_files,
            hook_events,
            supported_kinds,
            independent_roles,
            file_char_limit,
            owned_token_budget,
            trust_rule
        );
    };
}

impl HarnessRecord {
    fn inherit(&mut self, base: &Self) {
        macro_rules! fill {
            ($($field:ident),+) => {
                $(if self.$field.is_none() && base.$field.is_some() {
                    self.$field.clone_from(&base.$field);
                    self.inherited.insert(stringify!($field).into(), base.id.clone());
                })+
            };
        }
        harness_fields!(fill);
    }

    fn forget_inherited(&mut self) {
        for field in std::mem::take(&mut self.inherited).into_keys() {
            macro_rules! clear {
                ($($name:ident),+) => {
                    $(if field == stringify!($name) {
                        self.$name = None;
                    })+
                };
            }
            harness_fields!(clear);
        }
    }
}
