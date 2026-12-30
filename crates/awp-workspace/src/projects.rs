use awp_core::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ProjectGraph {
    pub projects: BTreeMap<ProjectId, ProjectLinks>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ProjectLinks {
    pub depends_on: BTreeSet<ProjectId>,
    pub used_by: BTreeSet<ProjectId>,
    pub related_to: BTreeSet<ProjectId>,
    pub shared_loadouts: BTreeMap<ProjectId, BTreeSet<LoadoutId>>,
    pub shared_repositories: BTreeMap<ProjectId, BTreeSet<String>>,
    pub unresolved: BTreeSet<String>,
}

pub(crate) fn loadouts(
    s: &WorkspaceSnapshot,
    roots: impl IntoIterator<Item = LoadoutId>,
) -> BTreeSet<LoadoutId> {
    let mut pending: Vec<_> = roots.into_iter().collect();
    let mut found = BTreeSet::new();
    while let Some(id) = pending.pop() {
        if found.insert(id.clone())
            && let Some(l) = s.loadout(&id)
        {
            pending.extend(l.nested_loadouts.iter().cloned());
        }
    }
    found
}

pub(crate) fn project_loadouts(s: &WorkspaceSnapshot, p: &Project) -> BTreeSet<LoadoutId> {
    let profiles = p
        .bound_profiles
        .iter()
        .filter_map(|name| crate::delivery::bound_profile(s, &p.id, name).ok());
    loadouts(
        s,
        p.bound_loadouts
            .iter()
            .chain(profiles.flat_map(|p| &p.loadouts))
            .cloned(),
    )
}

pub(crate) fn declared(s: &WorkspaceSnapshot, p: &Project) -> ProjectLinks {
    let mut links = ProjectLinks::default();
    for (names, ids) in [
        (&p.depends_on, &mut links.depends_on),
        (&p.related_to, &mut links.related_to),
    ] {
        for name in names {
            if let Some(other) = p.id.resolve(s.projects.iter().map(|other| &other.id), name) {
                if other != &p.id {
                    ids.insert(other.clone());
                }
            } else {
                links.unresolved.insert(name.clone());
            }
        }
    }
    links
}

pub fn project_graph(s: &WorkspaceSnapshot) -> ProjectGraph {
    let mut graph = ProjectGraph::default();
    let mut by_loadout = BTreeMap::<_, BTreeSet<_>>::new();
    let mut by_repo = BTreeMap::<_, BTreeSet<_>>::new();
    let mut reverse = Vec::new();
    for p in &s.projects {
        let links = declared(s, p);
        reverse.extend(links.depends_on.iter().map(|id| (id.clone(), p.id.clone())));
        for l in project_loadouts(s, p) {
            by_loadout.entry(l).or_default().insert(&p.id);
        }
        for repo in &p.repositories {
            by_repo.entry(repo).or_default().insert(&p.id);
        }
        graph.projects.insert(p.id.clone(), links);
    }
    for (id, user) in reverse {
        graph.projects.get_mut(&id).unwrap().used_by.insert(user);
    }
    for (l, owners) in by_loadout {
        for &id in &owners {
            let links = graph.projects.get_mut(id).unwrap();
            for &other in &owners {
                if other != id {
                    links
                        .shared_loadouts
                        .entry(other.clone())
                        .or_default()
                        .insert(l.clone());
                }
            }
        }
    }
    for (repo, owners) in by_repo {
        for &id in &owners {
            let links = graph.projects.get_mut(id).unwrap();
            for &other in &owners {
                if other != id {
                    links
                        .shared_repositories
                        .entry(other.clone())
                        .or_default()
                        .insert(repo.clone());
                }
            }
        }
    }
    graph
}
