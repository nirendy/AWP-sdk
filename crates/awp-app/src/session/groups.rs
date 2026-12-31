use super::Session;
use crate::memo::{Memo, Stamp};
use crate::scope::Filter;
use crate::views::SurfaceFilter;
use awp_core::{
    AnyEntityId, GroupTarget, LoadoutId, NavigationTarget, Project, ProjectId, SymbolKind,
    WorkspaceSnapshot,
};
use awp_ui::{GroupData, GroupRow, IconKind, LinkKind, ProjectLink, ProjectRow, labels, tr_studio};
use awp_workspace::{GroupMember, summarize_group};
use std::collections::{BTreeMap, BTreeSet};

type Key = (Stamp, Filter, String);

#[derive(Default)]
pub struct Groups(BTreeMap<GroupTarget, Memo<Key, GroupData>>);

fn row(snapshot: &WorkspaceSnapshot, member: GroupMember) -> GroupRow {
    let (kind, icon) = match &member.detail {
        NavigationTarget::Entity(id) => {
            let kind = id.kind();
            (labels::symbol_kind(kind), IconKind::for_symbol(kind))
        }
        NavigationTarget::Document(id) => {
            let document = snapshot.document(id);
            let kind = document.map(|item| labels::document_kind(item.kind));
            let kind = kind.unwrap_or(tr_studio!(kind_document));
            (kind, IconKind::Document)
        }
        _ => (tr_studio!(kind_surface), IconKind::Split),
    };
    GroupRow {
        id: member.id,
        label: member.label,
        kind,
        icon,
        tokens: member.tokens,
        findings: member.findings,
        target: member.detail,
    }
}

fn data(
    snapshot: &WorkspaceSnapshot,
    target: &GroupTarget,
    is_hidden: impl Fn(&GroupMember) -> bool,
) -> GroupData {
    let found = summarize_group(snapshot, target);
    let total = found.members.len();
    let members = found.members.into_iter().filter(|item| !is_hidden(item));
    let members: Vec<_> = members.map(|member| row(snapshot, member)).collect();
    if members.len() == total {
        return GroupData {
            tokens: found.summary.tokens,
            findings: found.summary.findings,
            hidden: 0,
            loadouts: found.composition.by_loadout.into_iter().collect(),
            harnesses: found.composition.by_harness.into_iter().collect(),
            members,
        };
    }
    GroupData {
        tokens: members.iter().map(|row| row.tokens).sum(),
        findings: members.iter().map(|row| row.findings).sum(),
        hidden: total - members.len(),
        members,
        ..GroupData::default()
    }
}

fn is_shown(snapshot: &WorkspaceSnapshot, filter: &Filter, member: &GroupMember) -> bool {
    match &member.detail {
        NavigationTarget::Entity(id) => {
            let symbol = snapshot.symbol(id);
            symbol.is_none_or(|symbol| filter.holds_symbol(symbol))
        }
        NavigationTarget::Document(id) => {
            let document = snapshot.document(id);
            document.is_none_or(|item| filter.holds(item.id.as_str(), &item.scope))
        }
        _ => true,
    }
}

impl Session {
    pub fn want_group(
        &mut self,
        ctx: &egui::Context,
        target: &GroupTarget,
        filter: &Filter,
        today: String,
    ) {
        let key = (self.stamp, filter.clone(), today);
        let mut groups = std::mem::take(&mut self.groups);
        let group = groups.0.entry(target.clone()).or_default();
        group.want(ctx, key, || {
            let (snapshot, target) = (self.snapshot.clone(), target.clone());
            let filter = filter.clone();
            let shown = SurfaceFilter::new(&self.snapshot, &filter);
            let surfaces = self.surfaces().surfaces.iter();
            let surfaces = surfaces.filter(|item| !shown.holds(item));
            let surfaces: BTreeSet<_> = surfaces.map(|item| item.id.clone()).collect();
            move || {
                let is_surfaces = target == GroupTarget::AllSurfaces;
                data(&snapshot, &target, |member| match is_surfaces {
                    true => surfaces.contains(&member.id),
                    false => !is_shown(&snapshot, &filter, member),
                })
            }
        });
        self.groups = groups;
    }

    pub fn group(&self, target: &GroupTarget) -> Option<&GroupData> {
        self.groups.0.get(target)?.latest()
    }

    fn changed_files(&self, project: &Project) -> usize {
        let declared = self.snapshot.symbol(&project.id.clone().into());
        let declared = declared.and_then(|symbol| Some(&symbol.span.as_ref()?.file));
        let own = [
            declared,
            project.entity_file.as_ref(),
            project.overview_file.as_ref(),
        ];
        let is_own = |id: &awp_core::FileId| {
            let scope = self.snapshot.file(id).map(|file| &file.scope);
            own.contains(&Some(id))
                || project.workflow_files.contains(id)
                || scope == Some(&awp_core::Scope::Project(project.id.clone()))
        };
        self.dirty.iter().filter(|id| is_own(id)).count()
    }

    fn loadout_name(&self, id: &LoadoutId) -> String {
        let symbol = self.snapshot.symbol(&id.clone().into());
        symbol
            .map_or(id.as_str(), |symbol| symbol.label())
            .to_owned()
    }

    pub fn project_rows(&self, data: &GroupData) -> Vec<ProjectRow> {
        let snapshot = &self.snapshot;
        let graph = &self.insights.graph;
        let name = |id: &ProjectId| {
            let project = snapshot.project(id);
            project.map_or(id.as_str(), |item| &item.name).to_owned()
        };
        let names = |ids: &BTreeSet<ProjectId>| ids.iter().map(name).collect::<Vec<_>>();
        let loadout = |id: &LoadoutId| self.loadout_name(id);
        let rows = data.members.iter().filter_map(|member| {
            let mut projects = snapshot.projects.iter();
            let project = projects.find(|item| item.id.as_str() == member.id)?;
            let links = graph.projects.get(&project.id);
            Some(ProjectRow {
                id: member.id.clone(),
                name: project.name.clone(),
                status: project.status.clone().unwrap_or_default(),
                uses: links.map_or_else(Vec::new, |links| names(&links.depends_on)),
                used_by: links.map_or_else(Vec::new, |links| names(&links.used_by)),
                loadouts: project.bound_loadouts.iter().map(loadout).collect(),
                repositories: project.repositories.clone(),
                findings: member.findings,
                changed: self.changed_files(project),
                unresolved: links
                    .map_or_else(Vec::new, |links| links.unresolved.iter().cloned().collect()),
            })
        });
        rows.collect()
    }

    pub fn project_links(&self) -> Vec<ProjectLink> {
        let mut found = BTreeSet::new();
        let slug = |id: &LoadoutId| self.loadout_name(id);
        for (from, links) in &self.insights.graph.projects {
            let mut add = |to: &ProjectId, kind, shared: Vec<String>| {
                let is_directed = kind == LinkKind::DependsOn;
                let (from, to) = match is_directed || from <= to {
                    true => (from, to),
                    false => (to, from),
                };
                found.insert(ProjectLink {
                    from: from.clone(),
                    to: to.clone(),
                    kind,
                    shared,
                });
            };
            for id in &links.depends_on {
                add(id, LinkKind::DependsOn, Vec::new());
            }
            for id in &links.related_to {
                add(id, LinkKind::Related, Vec::new());
            }
            for (id, names) in &links.shared_loadouts {
                add(id, LinkKind::Loadout, names.iter().map(slug).collect());
            }
            for (id, names) in &links.shared_repositories {
                add(id, LinkKind::Repository, names.iter().cloned().collect());
            }
        }
        found.into_iter().collect()
    }

    pub fn entity_named(&self, key: &str) -> Option<&AnyEntityId> {
        let mut symbols = self.snapshot.symbols.iter();
        let is_named = |symbol: &&awp_core::SymbolInfo| symbol.id.as_str() == key;
        let symbol = symbols
            .find(is_named)
            .filter(|item| item.kind != SymbolKind::Module);
        symbol.map(|symbol| &symbol.id)
    }
}

#[cfg(test)]
mod tests {
    use super::{Filter, GroupTarget, Session};
    use std::time::{Duration, Instant};

    #[test]
    fn a_group_is_counted_again_when_the_utc_day_changes() {
        let starter = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/starter");
        let loaded = crate::loading::load(starter.as_ref()).unwrap();
        let mut session = Session::resuming(loaded, None);
        let (ctx, filter) = (egui::Context::default(), Filter::default());
        let target = GroupTarget::AllPolicies;
        for today in ["2026-12-31", "2027-01-01"] {
            let key = (session.stamp, filter.clone(), today.to_owned());
            session.want_group(&ctx, &target, &filter, today.to_owned());
            assert!(!session.groups.0[&target].is_settled(&key));
            let start = Instant::now();
            while !session.groups.0[&target].is_settled(&key) {
                assert!(start.elapsed() < Duration::from_secs(10));
                std::thread::yield_now();
                session.want_group(&ctx, &target, &filter, today.to_owned());
            }
        }
    }
}
