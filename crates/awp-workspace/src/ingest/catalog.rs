use super::{
    read,
    shelf::{Shelf, add_ons, extend, members},
};
use crate::{
    layout::{CATALOG_ADVISERS, CATALOG_HOSTS, CATALOG_INDEX, CATALOG_POLICY},
    position::span,
};
use awp_core::*;
use serde_yaml_ng::Value;
use std::collections::BTreeMap;

#[derive(Default)]
struct Selection {
    loadouts: Vec<LoadoutId>,
    add_ons: Vec<String>,
    exclude: Vec<String>,
}

pub(super) struct Manifest<'a> {
    pub source: &'a SourceFile,
    pub module: ModuleId,
    pub value: Value,
}

pub(super) struct Catalog<'a> {
    pub folders: BTreeMap<&'a str, BTreeMap<&'a str, Manifest<'a>>>,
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
            let mut always_on = Selection::default();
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
        let has_profiles = advisers.iter().any(|item| !item.marketplace_only);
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
                    presence: Default::default(),
                    council_seat: Default::default(),
                    runtime_name: Default::default(),
                    bot_id: Default::default(),
                    marketplace_only: true,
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
                    span: span(self.source, range.clone()),
                    id,
                });
            }
            let seat = &mut advisers[index];
            let issue = if has_profiles && seat.marketplace_only {
                Some(format!("No adviser profile for catalog seat {slug:?}."))
            } else if seat.marketplace_only {
                None
            } else {
                read::text(entry, &["name"])
                    .filter(|name| *name != seat.name)
                    .map(|other| {
                        let name = &seat.name;
                        format!("Adviser {slug} is named {name:?} in the profile and {other:?} in the catalog.")
                    })
            };
            if let Some(detail) = issue {
                shelf.diagnostics.push(read::warning(
                    self.source,
                    range,
                    DiagnosticCode::SyntaxError { detail },
                ));
            }
            if let Some(bot) = read::text(entry, &["botId"]) {
                seat.bot_id = Some(bot.into());
            }
            let mounted = &mut seat.loadouts;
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
            add_ons: Vec::new(),
            loadouts: Vec::new(),
            extends: None,
            exclude: Vec::new(),
            inherited: Vec::new(),
            span: span(self.source, range),
        })
    }

    fn excluded(&self, value: &Value, shelf: &mut Shelf<'_>) -> Vec<String> {
        let names = read::strings(value, "exclude");
        let names = names.iter();
        names
            .flat_map(|name| shelf.excluded(self.source, &self.module, name))
            .collect()
    }

    fn base(&self, entry: &Value, from: usize, shelf: &mut Shelf<'_>) -> Option<ProfileId> {
        let name = read::text(entry, &["extends"])?;
        let known = read::items(&self.value, "profiles")
            .iter()
            .filter_map(|entry| read::text(entry, &["id", "name"]))
            .filter_map(|symbol| {
                let id = ProfileId::from_symbol(&self.module, symbol).ok()?;
                (symbol == name || id.as_str() == name).then_some(id)
            })
            .next();
        let from = self.position(from, "extends");
        let range = read::quoted(&self.source.content, from, name).unwrap_or_default();
        match &known {
            Some(id) => shelf.references.push(SymbolReference {
                symbol_id: id.clone().into(),
                span: span(self.source, range),
            }),
            None => {
                let symbol = name.to_owned();
                let code = DiagnosticCode::UnresolvedSymbol { symbol };
                let warning = read::warning(self.source, range, code);
                shelf.diagnostics.push(warning);
            }
        }
        known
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
            profile.add_ons = add_ons(entry);
            profile.harnesses = read::strings(entry, "harnesses");
            profile.extends = self.base(entry, from, shelf);
            profile.exclude = self.excluded(entry, shelf);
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
        compose_profiles(&mut profiles);
        profiles
    }

    fn always_on_names(&self) -> Vec<String> {
        self.value
            .get("hostGlobalProject")
            .map(|shared| read::strings(shared, "profiles"))
            .unwrap_or_default()
    }

    fn always_on(&self, profiles: &[Profile], shelf: &mut Shelf<'_>) -> Selection {
        let names = self.always_on_names();
        let mut selected = Selection::default();
        for profile in profiles
            .iter()
            .filter(|known| names.contains(&known.symbol))
        {
            extend(&mut selected.loadouts, profile.loadouts.iter().cloned());
            extend(&mut selected.add_ons, profile.add_ons.iter().cloned());
            extend(&mut selected.exclude, profile.exclude.iter().cloned());
        }
        if let Some(shared) = self.value.get("hostGlobalProject") {
            let from = self.position(0, "hostGlobalProject");
            extend(
                &mut selected.loadouts,
                self.bind(from, &members(shared), shelf),
            );
            extend(&mut selected.add_ons, add_ons(shared));
            extend(&mut selected.exclude, self.excluded(shared, shelf));
        }
        selected
    }

    fn hosts(
        &self,
        policy: Option<&Manifest<'_>>,
        always_on: &Selection,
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
            profile.loadouts = always_on.loadouts.clone();
            profile.add_ons = always_on.add_ons.clone();
            extend(&mut profile.add_ons, add_ons(host));
            if let Some(policy) = policy {
                let selected = policy.host(symbol, shelf);
                let holds = |id: &String| {
                    let loadouts = profile.loadouts.iter().chain(&selected.loadouts);
                    let mut add_ons = profile.add_ons.iter().chain(&selected.add_ons);
                    add_ons.any(|known| known == id)
                        || loadouts.map(LoadoutId::as_str).any(|known| known == id)
                };
                let shared = always_on.exclude.iter().filter(|id| !holds(id));
                profile.exclude = shared.cloned().collect();
                extend(&mut profile.loadouts, selected.loadouts);
                extend(&mut profile.add_ons, selected.add_ons);
                extend(&mut profile.exclude, selected.exclude);
            }
            profile.loadouts.retain(|id| shelf.holds(id));
            profiles.push(profile);
        }
        profiles
    }

    fn host(&self, symbol: &str, shelf: &mut Shelf<'_>) -> Selection {
        let Some(host) = self
            .value
            .get("hostGlobalProject")
            .and_then(|shared| shared.get("hosts")?.get(symbol))
        else {
            return Selection::default();
        };
        let shared = self.position(0, "hostGlobalProject");
        Selection {
            loadouts: self.bind(self.position(shared, symbol), &members(host), shelf),
            add_ons: add_ons(host),
            exclude: self.excluded(host, shelf),
        }
    }
}
