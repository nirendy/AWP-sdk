use anyhow::{Result, bail};
use awp_core::*;
use std::{collections::BTreeSet, str::FromStr};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ScopeFilter {
    All,
    Global,
    Project(String),
    Profile(String),
    Adviser(String),
    Loadout(String),
}

impl FromStr for ScopeFilter {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        let named = |make: fn(String) -> Self, slug: &str| {
            (!slug.is_empty()).then(|| make(slug.to_owned()))
        };
        if let Some((_, local)) = value.split_once('#') {
            let kind = value.split_once(':').map(|(kind, _)| kind);
            if !matches!(kind, Some("project" | "profile" | "adviser" | "loadout")) {
                let make = match local.split_once(':') {
                    Some(("project", _)) => Self::Project,
                    Some(("profile", _)) => Self::Profile,
                    Some(("adviser", _)) => Self::Adviser,
                    Some(("loadout", _)) => Self::Loadout,
                    _ => bail!("{value} is not a project, profile, adviser or loadout ID"),
                };
                return Ok(make(value.to_owned()));
            }
        }
        let filter = match value.split_once(':') {
            None if value == "all" => Some(Self::All),
            None if value == "global" => Some(Self::Global),
            Some(("project", slug)) => named(Self::Project, slug),
            Some(("profile", slug)) => named(Self::Profile, slug),
            Some(("adviser", slug)) => named(Self::Adviser, slug),
            Some(("loadout", slug)) => named(Self::Loadout, slug),
            _ => None,
        };
        match filter {
            Some(filter) => Ok(filter),
            None => bail!(
                "Use all, global, project:<slug>, profile:<slug>, adviser:<slug> or loadout:<slug>"
            ),
        }
    }
}

#[derive(Default)]
pub(crate) struct Selection {
    pub scopes: BTreeSet<Scope>,
    pub files: BTreeSet<FileId>,
    pub skills: BTreeSet<SkillId>,
    pub profiles: BTreeSet<ProfileId>,
}

impl Selection {
    pub fn union(scopes: &[ScopeFilter], snapshot: &WorkspaceSnapshot) -> Result<Option<Self>> {
        Self::combine(scopes, snapshot, false)
    }

    pub fn audit(scopes: &[ScopeFilter], snapshot: &WorkspaceSnapshot) -> Result<Option<Self>> {
        Self::combine(scopes, snapshot, true)
    }

    fn combine(
        scopes: &[ScopeFilter],
        snapshot: &WorkspaceSnapshot,
        audit: bool,
    ) -> Result<Option<Self>> {
        let mut union = Self::default();
        let mut is_whole = scopes.is_empty();
        for scope in scopes {
            match scope.select(snapshot)? {
                Some(mut selection) => {
                    if audit {
                        selection.expand_loadouts(snapshot, scope);
                    }
                    union.scopes.extend(selection.scopes);
                    union.files.extend(selection.files);
                    union.skills.extend(selection.skills);
                    union.profiles.extend(selection.profiles);
                }
                None => is_whole = true,
            }
        }
        Ok((!is_whole).then_some(union))
    }

    fn expand_loadouts(&mut self, snapshot: &WorkspaceSnapshot, filter: &ScopeFilter) {
        let mut pending: Vec<&LoadoutId> = Vec::new();
        for scope in &self.scopes {
            match scope {
                Scope::Project(id) => {
                    if let Some(project) = snapshot.project(id) {
                        pending.extend(&project.bound_loadouts);
                    }
                }
                Scope::Loadout(id) => {
                    if let Some(loadout) = snapshot.loadout(id) {
                        pending.extend(&loadout.nested_loadouts);
                    }
                }
                _ => {}
            }
        }
        if matches!(filter, ScopeFilter::Project(_) | ScopeFilter::Profile(_)) {
            for profile in self.profiles.iter().filter_map(|id| snapshot.profile(id)) {
                pending.extend(&profile.loadouts);
            }
        }
        while let Some(id) = pending.pop() {
            if self.scopes.insert(Scope::Loadout(id.clone()))
                && let Some(loadout) = snapshot.loadout(id)
            {
                pending.extend(&loadout.nested_loadouts);
                self.skills.extend(loadout.skills.iter().cloned());
            }
        }
    }

    pub fn holds(&self, symbol: &SymbolInfo) -> bool {
        match &symbol.id {
            AnyEntityId::Skill(id) if self.skills.contains(id) => true,
            AnyEntityId::Profile(id) if self.profiles.contains(id) => true,
            _ => {
                let span = symbol.span.as_ref();
                span.is_some_and(|span| self.files.contains(&span.file))
            }
        }
    }
}

impl ScopeFilter {
    pub fn label(&self) -> String {
        let (kind, name) = match self {
            Self::All => return "all".into(),
            Self::Global => return "global".into(),
            Self::Project(name) => ("project", name),
            Self::Profile(name) => ("profile", name),
            Self::Adviser(name) => ("adviser", name),
            Self::Loadout(name) => ("loadout", name),
        };
        if name.contains('#') {
            name.clone()
        } else {
            format!("{kind}:{name}")
        }
    }

    fn select(&self, snapshot: &WorkspaceSnapshot) -> Result<Option<Selection>> {
        let mut scopes = BTreeSet::new();
        let mut opened: Option<&Loadout> = None;
        let mut profiles: BTreeSet<&ProfileId> = BTreeSet::new();
        match self {
            Self::All => return Ok(None),
            Self::Global => {
                scopes.insert(Scope::Global);
            }
            Self::Project(slug) => {
                let project = named(&snapshot.projects, slug, "project", |item| {
                    (item.id.as_str(), &item.slug)
                })?;
                scopes.insert(project.scope.clone());
                for name in &project.bound_profiles {
                    profiles.extend(bound_profiles(snapshot, &project.id, name)?);
                }
            }
            Self::Profile(slug) => {
                let profile = named(&snapshot.profiles, slug, "profile", |p| {
                    (p.id.as_str(), &p.symbol)
                })?;
                profiles.insert(&profile.id);
            }
            Self::Adviser(slug) => {
                let adviser = named(&snapshot.advisers, slug, "adviser", |item| {
                    (item.id.as_str(), &item.slug)
                })?;
                scopes.insert(adviser.scope.clone());
            }
            Self::Loadout(slug) => {
                let loadout = named(&snapshot.loadouts, slug, "loadout", |item| {
                    (item.id.as_str(), &item.symbol)
                })?;
                scopes.insert(Scope::Loadout(loadout.id.clone()));
                opened = Some(loadout);
            }
        }
        let mut files: BTreeSet<_> = snapshot
            .files
            .iter()
            .filter(|file| scopes.contains(&file.scope))
            .map(|file| file.id.clone())
            .collect();
        let mut skills: BTreeSet<_> = snapshot
            .skills
            .iter()
            .filter(|skill| files.contains(&skill.span.file))
            .map(|skill| skill.id.clone())
            .collect();
        if let Some(loadout) = opened {
            files.insert(loadout.span.file.clone());
            for skill in loadout.skills.iter().filter_map(|id| snapshot.skill(id)) {
                files.insert(skill.span.file.clone());
                skills.insert(skill.id.clone());
            }
        }
        let is_selected = |profile: &Profile| {
            files.contains(&profile.span.file)
                || profiles.contains(&profile.id)
                || opened.is_some_and(|item| profile.loadouts.contains(&item.id))
        };
        let profiles = snapshot
            .profiles
            .iter()
            .filter(|profile| is_selected(profile))
            .map(|profile| profile.id.clone())
            .collect();
        Ok(Some(Selection {
            scopes,
            files,
            skills,
            profiles,
        }))
    }
}

fn source_of(id: &str) -> &str {
    let module = id.split_once('#').map_or(id, |(module, _)| module);
    module.split_once('.').map_or(module, |(source, _)| source)
}

fn bound_profiles<'a>(
    snapshot: &'a WorkspaceSnapshot,
    project: &ProjectId,
    name: &str,
) -> Result<Vec<&'a ProfileId>> {
    let mut found: Vec<_> = snapshot
        .profiles
        .iter()
        .filter(|profile| profile.symbol == name || profile.id.as_str() == name)
        .map(|profile| &profile.id)
        .collect();
    let own = source_of(project.as_str());
    if found.iter().any(|id| source_of(id.as_str()) == own) {
        found.retain(|id| source_of(id.as_str()) == own);
    }
    let sources: BTreeSet<_> = found.iter().map(|id| source_of(id.as_str())).collect();
    if sources.len() > 1 {
        let ids: Vec<_> = found.iter().map(|id| id.as_str()).collect();
        bail!(
            "The profile {name} of {project} is ambiguous. Found: {}",
            ids.join(", ")
        );
    }
    Ok(found)
}

fn named<'a, T>(
    items: &'a [T],
    query: &str,
    kind: &str,
    name: impl Fn(&T) -> (&str, &str),
) -> Result<&'a T> {
    let tiers: [fn(&str, &str, &str) -> bool; 3] = [
        |id, _, query| id == query,
        |_, slug, query| slug == query,
        |_, slug, query| kebab_slug(slug) == kebab_slug(query),
    ];
    let found = tiers
        .iter()
        .map(|is_match| {
            let matches = items.iter().filter(|item| {
                let (id, slug) = name(item);
                is_match(id, slug, query)
            });
            matches.collect::<Vec<_>>()
        })
        .find(|found| !found.is_empty())
        .unwrap_or_default();
    match found[..] {
        [item] => Ok(item),
        [] => {
            let known: BTreeSet<_> = items.iter().map(|item| name(item).1).collect();
            let known: Vec<_> = known.into_iter().collect();
            match known.as_slice() {
                [] => bail!("No {kind} named {query}. This workspace has none."),
                _ => bail!("No {kind} named {query}. Use one of: {}", known.join(", ")),
            }
        }
        _ => {
            let ids: Vec<_> = found.iter().map(|item| name(item).0).collect();
            bail!(
                "The {kind} {query} is ambiguous. Use one of: {}",
                ids.join(", ")
            )
        }
    }
}
