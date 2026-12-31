use super::{
    catalog::Catalog,
    read,
    shelf::{Shelf, extend, members, members_of},
};
use crate::{layout::is_loadout_manifest, position::span, safe_path::SKILL};
use awp_core::*;
use serde_yaml_ng::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Composer<'a> {
    pub catalog: &'a Catalog<'a>,
    pub manifests: &'a BTreeMap<LoadoutId, &'a SourceFile>,
    pub policies: &'a [PolicyProjection],
    pub skills: &'a [Skill],
}

#[derive(Default)]
pub(super) struct Composed {
    pub references: Vec<SymbolReference>,
    pub diagnostics: Vec<Diagnostic>,
}

struct Parts {
    nested: Vec<LoadoutId>,
    policies: Vec<PolicyId>,
    add_ons: Vec<String>,
    skills: Vec<SkillId>,
    extends: Option<LoadoutId>,
    exclude: Vec<String>,
}

pub(super) fn manifest<'a>(files: &[&'a SourceFile]) -> Option<&'a SourceFile> {
    files
        .iter()
        .copied()
        .find(|file| is_loadout_manifest(file.id.as_str()))
}

impl<'a> Composer<'a> {
    pub fn compose(&self, loadouts: &mut [Loadout]) -> Composed {
        let mut shelf = Shelf::new(loadouts);
        let parts: Vec<_> = loadouts
            .iter()
            .map(|loadout| self.parts(loadout, &mut shelf))
            .collect();
        let mut composed = Composed {
            references: shelf.references,
            diagnostics: shelf.diagnostics,
        };
        for (loadout, parts) in loadouts.iter_mut().zip(parts) {
            let Some(parts) = parts else {
                continue;
            };
            loadout.nested_loadouts = parts.nested;
            loadout.add_ons = parts.add_ons;
            loadout.policies = parts.policies;
            loadout.extends = parts.extends;
            loadout.exclude = parts.exclude;
            for id in parts.skills {
                if !loadout.skills.contains(&id) {
                    loadout.skills.push(id);
                }
            }
        }
        let mut effective = loadouts.to_vec();
        compose_loadouts(&mut effective);
        composed.diagnostics.extend(self.cycles(&effective));
        composed
    }

    fn parts(&self, loadout: &Loadout, shelf: &mut Shelf<'_>) -> Option<Parts> {
        let source = self.manifests.get(&loadout.id)?;
        let value = if source.id.as_str().ends_with(".json") {
            read::json(source, &mut shelf.diagnostics)?
        } else {
            read::yaml(source, &mut shelf.diagnostics)?
        };
        let about = value.get("loadout").unwrap_or(&value);
        let from = members_start(source);
        let mut add_ons: Vec<String> = Vec::new();
        for add_on in members_of(about, "addOn") {
            if !add_ons.iter().any(|known| known == add_on) {
                add_ons.push(add_on.to_owned());
            }
        }
        let mut policies = Vec::new();
        for name in read::strings(about, "policies") {
            let range = read::quoted(&source.content, 0, &name).unwrap_or_default();
            match resolve_policy(self.policies, &loadout.module, &name) {
                Ok(id) => {
                    shelf.references.push(SymbolReference {
                        symbol_id: id.clone().into(),
                        span: span(source, range),
                    });
                    policies.push(id);
                }
                Err(code) => shelf.diagnostics.push(read::warning(source, range, code)),
            }
        }
        let mut exclude = Vec::new();
        for name in read::strings(about, "exclude") {
            let excluded = self.excluded(loadout, source, &name, shelf);
            extend(&mut exclude, excluded);
        }
        Some(Parts {
            policies,
            extends: shelf.base(source, &loadout.module, about),
            exclude,
            nested: shelf.bind(source, &loadout.module, from, &members(about)),
            skills: add_ons
                .iter()
                .filter_map(|add_on| self.mount(loadout, source, add_on, shelf))
                .collect(),
            add_ons,
        })
    }

    fn excluded(
        &self,
        loadout: &Loadout,
        source: &SourceFile,
        name: &str,
        shelf: &mut Shelf<'_>,
    ) -> Vec<String> {
        if let Some(skill) = name.strip_prefix("skill:") {
            let found = self.find(loadout, name, skill);
            let found = found.iter().map(|skill| skill.id.to_string());
            return found.chain([name.to_owned()]).collect();
        }
        let policy = name.strip_prefix("policy:").unwrap_or(name);
        if let Ok(id) = resolve_policy(self.policies, &loadout.module, policy) {
            return vec![id.to_string()];
        }
        shelf.excluded(source, &loadout.module, name)
    }

    fn mount(
        &self,
        loadout: &Loadout,
        source: &SourceFile,
        add_on: &str,
        shelf: &mut Shelf<'_>,
    ) -> Option<SkillId> {
        let name = add_on.strip_prefix("skill:")?;
        let mut range = read::quoted(&source.content, members_start(source), add_on)?;
        range.start += add_on.len() - name.len();
        match self.find(loadout, add_on, name)[..] {
            [] => None,
            [skill] => {
                shelf.references.push(SymbolReference {
                    symbol_id: skill.id.clone().into(),
                    span: span(source, range),
                });
                Some(skill.id.clone())
            }
            ref several => {
                let ids = several.iter().map(|skill| &skill.id);
                let diagnostic = read::ambiguous(source, range, name, ids);
                shelf.diagnostics.push(diagnostic);
                None
            }
        }
    }

    fn find(&self, loadout: &Loadout, add_on: &str, name: &str) -> Vec<&'a Skill> {
        let shared: BTreeMap<_, _> = self
            .skills
            .iter()
            .filter(|skill| skill.module.as_str().contains(".loadouts."))
            .map(|skill| (&skill.id, skill))
            .collect();
        let index = self.catalog.index(&loadout.module);
        let asset = index.and_then(|(_, index)| asset(index, add_on, name));
        let names: BTreeSet<_> = asset
            .into_iter()
            .flat_map(|asset| ["installName", "name"].map(|key| read::text(asset, &[key])))
            .flatten()
            .chain([name])
            .map(kebab_slug)
            .collect();
        let named: Vec<_> = shared
            .values()
            .copied()
            .filter(|skill| {
                skill.id.as_str() == name
                    || names.contains(&kebab_slug(&skill.symbol))
                    || names.contains(&kebab_slug(read::folder_name(&skill.span.file)))
            })
            .collect();
        let is_own = |skill: &Skill| loadout.skills.contains(&skill.id);
        if !named.iter().any(|skill| is_own(skill))
            && let Some(file) = index.zip(asset).and_then(|((root, _), asset)| {
                let place = asset.get("source")?;
                let is_here = read::text(place, &["type"]) != Some("repository");
                let path = read::text(place, &["path"]).filter(|_| is_here)?;
                Some(format!("{root}{}/{SKILL}", path.trim_end_matches('/')))
            })
            && let Some(placed) = shared
                .values()
                .find(|skill| skill.span.file.as_str() == file)
        {
            return vec![placed];
        }
        let near = read::narrow(named, |skill| {
            read::source_of(&skill.module) == loadout.module.as_str()
        });
        let own = read::narrow(near, is_own);
        read::narrow(own, |skill| skill.symbol == name)
    }

    fn cycles(&self, loadouts: &[Loadout]) -> Vec<Diagnostic> {
        let places: BTreeMap<_, _> = loadouts
            .iter()
            .enumerate()
            .map(|(index, loadout)| (&loadout.id, index))
            .collect();
        let mut settled = BTreeSet::new();
        let mut diagnostics = Vec::new();
        for root in 0..loadouts.len() {
            let mut trail = Vec::new();
            if !settled.contains(&root) {
                trail.push((root, 0));
            }
            while let Some((node, next)) = trail.last_mut() {
                let node = *node;
                let nested = loadouts[node].nested_loadouts.get(*next);
                *next += 1;
                let Some(id) = nested else {
                    settled.insert(node);
                    trail.pop();
                    continue;
                };
                let Some(&child) = places.get(id) else {
                    continue;
                };
                if let Some(start) = trail.iter().position(|(open, _)| *open == child) {
                    let path = trail[start..].iter().map(|(index, _)| *index);
                    let path = path.chain([child]).map(|index| &loadouts[index]);
                    diagnostics.extend(self.cycle(path.collect()));
                } else if !settled.contains(&child) {
                    trail.push((child, 0));
                }
            }
        }
        diagnostics
    }

    fn cycle(&self, path: Vec<&Loadout>) -> Option<Diagnostic> {
        let [.., last, first] = path[..] else {
            return None;
        };
        let source = self.manifests.get(&last.id)?;
        let range = read::quoted(&source.content, members_start(source), &first.symbol)
            .or_else(|| read::quoted(&source.content, 0, "extends"));
        let symbols = path.iter().map(|loadout| loadout.symbol.clone()).collect();
        let code = DiagnosticCode::CycleDetected { symbols };
        Some(read::warning(source, range.unwrap_or_default(), code))
    }
}

fn members_start(source: &SourceFile) -> usize {
    read::quoted(&source.content, 0, "members").map_or(0, |range| range.start)
}

fn asset<'v>(index: &'v Value, add_on: &str, name: &str) -> Option<&'v Value> {
    let assets = read::items(index, "assets");
    let by_id = |asset: &&Value| read::text(asset, &["id"]) == Some(add_on);
    let by_name = |asset: &&Value| {
        read::text(asset, &["kind"]).is_none_or(|kind| kind == "skill")
            && ["id", "installName", "name"]
                .iter()
                .any(|key| read::text(asset, &[key]) == Some(name))
    };
    assets
        .iter()
        .find(by_id)
        .or_else(|| assets.iter().find(by_name))
}
