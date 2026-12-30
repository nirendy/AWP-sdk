use super::{
    read,
    shelf::{Shelf, extend, members},
};
use crate::{
    layout::{CATALOG_ADVISERS, CATALOG_HOSTS, CATALOG_INDEX, CATALOG_POLICY},
    position::span,
};
use awp_core::*;
use serde_yaml_ng::Value;
use std::collections::BTreeMap;

struct Manifest<'a> {
    source: &'a SourceFile,
    module: ModuleId,
    value: Value,
}

pub(super) struct Catalog<'a> {
    folders: BTreeMap<&'a str, BTreeMap<&'a str, Manifest<'a>>>,
}

impl<'a> Catalog<'a> {
    pub fn read(
        sources: impl Iterator<Item = &'a SourceFile>,
        module: impl Fn(&SourceFile) -> ModuleId,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Self {
        let mut folders: BTreeMap<_, BTreeMap<_, _>> = BTreeMap::new();
        for source in sources {
            let path = source.id.as_str();
            let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
            if let Some(value) = read::json(source, diagnostics) {
                folders.entry(folder).or_default().insert(
                    name,
                    Manifest {
                        source,
                        module: module(source),
                        value,
                    },
                );
            }
        }
        Self { folders }
    }

    pub fn index(&self, module: &ModuleId) -> Option<(&'a str, &Value)> {
        self.folders.iter().find_map(|(folder, files)| {
            let index = files.get(CATALOG_INDEX)?;
            let root = folder.strip_suffix("catalog")?;
            (&index.module == module).then_some((root, &index.value))
        })
    }

    pub fn seat(&self, advisers: &mut Vec<Adviser>, shelf: &mut Shelf<'_>) {
        for manifest in self
            .folders
            .values()
            .filter_map(|f| f.get(CATALOG_ADVISERS))
        {
            manifest.seat(advisers, shelf);
        }
    }

    pub fn profiles(&self, shelf: &mut Shelf<'_>) -> Vec<Profile> {
        let mut profiles = Vec::new();
        for folder in self.folders.values() {
            let policy = folder.get(CATALOG_POLICY);
            let mut always_on = Vec::new();
            if let Some(policy) = policy {
                let named = policy.profiles(shelf);
                always_on = policy.always_on(&named, shelf);
                profiles.extend(named);
            }
            if let Some(hosts) = folder.get(CATALOG_HOSTS) {
                profiles.extend(hosts.hosts(policy, &always_on, shelf));
            }
        }
        profiles
    }
}

impl Manifest<'_> {
    fn position(&self, from: usize, text: &str) -> usize {
        read::quoted(&self.source.content, from, text).map_or(from, |range| range.start)
    }

    fn bind(&self, from: usize, citations: &[&str], shelf: &mut Shelf<'_>) -> Vec<LoadoutId> {
        shelf.bind(self.source, &self.module, from, citations)
    }

    fn seat(&self, advisers: &mut Vec<Adviser>, shelf: &mut Shelf<'_>) {
        let list = |value: &Value, key: &str| read::strings(value, key);
        let defaults = list(&self.value, "defaultLoadouts");
        let defaults: Vec<_> = defaults.iter().map(String::as_str).collect();
        let shared = self.bind(self.position(0, "defaultLoadouts"), &defaults, shelf);
        let mut from = self.position(0, "advisers");
        for entry in read::items(&self.value, "advisers") {
            let Some(slug) = read::text(entry, &["id", "slug"]) else {
                continue;
            };
            let Ok(id) = AdviserId::from_symbol(&self.module, slug) else {
                continue;
            };
            let range = read::quoted(&self.source.content, from, slug).unwrap_or_default();
            from = range.end;
            let own = list(entry, "loadouts");
            let own: Vec<_> = own.iter().map(String::as_str).collect();
            let own = self.bind(from, &own, shelf);
            let found = self.seats(advisers, slug, &id);
            if found.len() > 1 {
                let ids = found.iter().map(|&index| &advisers[index].id);
                let diagnostic = read::ambiguous(self.source, range, slug, ids);
                shelf.diagnostics.push(diagnostic);
                continue;
            }
            if found.is_empty() && slug.contains('#') {
                let symbol = slug.to_owned();
                let code = DiagnosticCode::UnresolvedSymbol { symbol };
                shelf
                    .diagnostics
                    .push(read::warning(self.source, range, code));
                continue;
            }
            let index = found.first().copied().unwrap_or(advisers.len());
            if index == advisers.len() {
                advisers.push(Adviser {
                    slug: slug.to_owned(),
                    name: read::text(entry, &["name"]).unwrap_or(slug).to_owned(),
                    description: String::new(),
                    remit: String::new(),
                    scope: Scope::Adviser(id.clone()),
                    soul_file: None,
                    loadouts: Vec::new(),
                    skills: Vec::new(),
                    workflows: Vec::new(),
                    watches: Vec::new(),
                    adapters: Vec::new(),
                    span: span(self.source, range),
                    id,
                });
            }
            let mounted = &mut advisers[index].loadouts;
            extend(mounted, shared.iter().chain(&own).cloned());
        }
    }

    fn seats(&self, advisers: &[Adviser], slug: &str, id: &AdviserId) -> Vec<usize> {
        let exact = |wanted: &str| advisers.iter().position(|item| item.id.as_str() == wanted);
        if let Some(index) = exact(slug).or_else(|| exact(id.as_str())) {
            return vec![index];
        }
        let named = (0..advisers.len())
            .filter(|&index| kebab_slug(&advisers[index].slug) == kebab_slug(slug))
            .collect();
        read::narrow(named, |index| {
            read::module_of(advisers[index].id.as_str()) == self.module
        })
    }

    fn profile(&self, module: ModuleId, symbol: &str, from: usize) -> Option<Profile> {
        let range = read::quoted(&self.source.content, from, symbol).unwrap_or_default();
        Some(Profile {
            id: ProfileId::from_symbol(&module, symbol).ok()?,
            symbol: symbol.to_owned(),
            module,
            harnesses: Vec::new(),
            always_on_budget: None,
            loadouts: Vec::new(),
            span: span(self.source, range),
        })
    }

    fn profiles(&self, shelf: &mut Shelf<'_>) -> Vec<Profile> {
        let mut profiles: Vec<Profile> = Vec::new();
        let mut from = self.position(0, "profiles");
        for entry in read::items(&self.value, "profiles") {
            let Some(symbol) = read::text(entry, &["id", "name"]) else {
                continue;
            };
            let Some(mut profile) = self.profile(self.module.clone(), symbol, from) else {
                continue;
            };
            from = profile.span.end_byte;
            profile.loadouts = self.bind(from, &members(entry), shelf);
            profile.loadouts.retain(|id| shelf.holds(id));
            profiles.push(profile);
        }
        let from = self.position(0, "hostGlobalProject");
        for symbol in self.always_on_names() {
            if let Some(profile) = self.profile(self.module.clone(), &symbol, from)
                && profiles.iter().all(|known| known.id != profile.id)
            {
                profiles.push(profile);
            }
        }
        profiles
    }

    fn always_on_names(&self) -> Vec<String> {
        self.value
            .get("hostGlobalProject")
            .map(|shared| read::strings(shared, "profiles"))
            .unwrap_or_default()
    }

    fn always_on(&self, profiles: &[Profile], shelf: &mut Shelf<'_>) -> Vec<LoadoutId> {
        let names = self.always_on_names();
        let mut loadouts = Vec::new();
        for profile in profiles
            .iter()
            .filter(|known| names.contains(&known.symbol))
        {
            extend(&mut loadouts, profile.loadouts.iter().cloned());
        }
        if let Some(shared) = self.value.get("hostGlobalProject") {
            let from = self.position(0, "hostGlobalProject");
            extend(&mut loadouts, self.bind(from, &members(shared), shelf));
        }
        loadouts
    }

    fn hosts(
        &self,
        policy: Option<&Manifest<'_>>,
        always_on: &[LoadoutId],
        shelf: &mut Shelf<'_>,
    ) -> Vec<Profile> {
        let hosts = self
            .value
            .as_sequence()
            .map_or_else(|| read::items(&self.value, "hosts"), Vec::as_slice);
        let Ok(module) = ModuleId::try_from(format!("{}.hosts", self.module)) else {
            return Vec::new();
        };
        let mut profiles = Vec::new();
        let mut from = 0;
        for host in hosts {
            let Some(symbol) = read::text(host, &["id", "name"]) else {
                continue;
            };
            let Some(mut profile) = self.profile(module.clone(), symbol, from) else {
                continue;
            };
            from = profile.span.end_byte;
            profile.harnesses = read::strings(host, "harnesses");
            profile.loadouts = always_on.to_vec();
            if let Some(policy) = policy {
                extend(&mut profile.loadouts, policy.host(symbol, shelf));
            }
            profile.loadouts.retain(|id| shelf.holds(id));
            profiles.push(profile);
        }
        profiles
    }

    fn host(&self, symbol: &str, shelf: &mut Shelf<'_>) -> Vec<LoadoutId> {
        let Some(host) = self
            .value
            .get("hostGlobalProject")
            .and_then(|shared| shared.get("hosts")?.get(symbol))
        else {
            return Vec::new();
        };
        let shared = self.position(0, "hostGlobalProject");
        self.bind(self.position(shared, symbol), &members(host), shelf)
    }
}
