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
    let mut order = Vec::new();
    let mut cycles = Vec::new();
    let mut cyclic = BTreeSet::new();
    let mut settled = BTreeSet::new();
    for root in parents.keys() {
        let mut trail = Vec::new();
        if !settled.contains(root) {
            trail.push((root, 0));
        }
        while let Some((node, next)) = trail.last_mut() {
            let node = *node;
            let Some(parent) = parents[node].get(*next) else {
                settled.insert(node);
                order.push(node.clone());
                trail.pop();
                continue;
            };
            *next += 1;
            if let Some(start) = trail.iter().position(|(open, _)| *open == parent) {
                let mut path: Vec<K> = trail[start..].iter().map(|(k, _)| (*k).clone()).collect();
                cyclic.extend(path.iter().cloned());
                path.push(parent.clone());
                cycles.push(path);
            } else if !settled.contains(parent)
                && let Some((parent, _)) = parents.get_key_value(parent)
            {
                trail.push((parent, 0));
            }
        }
    }
    order.retain(|node| !cyclic.contains(node));
    InheritancePlan { order, cycles }
}

fn compose<T: Clone, K: Ord + Clone>(
    items: &mut [T],
    id: impl Fn(&T) -> &K,
    parent: impl Fn(&T) -> Option<&K>,
    settle: impl Fn(&mut T, Option<&T>),
) -> Vec<Vec<K>> {
    let parents = items
        .iter()
        .map(|item| {
            (
                id(item).clone(),
                parent(item).cloned().into_iter().collect(),
            )
        })
        .collect();
    let places: BTreeMap<K, usize> = items
        .iter()
        .enumerate()
        .map(|(place, item)| (id(item).clone(), place))
        .collect();
    let plan = plan_inheritance(&parents);
    for key in &plan.order {
        let place = places[key];
        let base = parent(&items[place])
            .and_then(|key| places.get(key))
            .map(|&base| items[base].clone());
        settle(&mut items[place], base.as_ref());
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
        |item| item.extends.as_ref(),
        settle_loadout,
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
        |item| item.extends.as_ref(),
        settle_profile,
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
        |item| item.extends.as_ref(),
        settle_skill,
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
        |item| item.extends.as_ref(),
        |record, base| {
            if let Some(base) = base {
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
