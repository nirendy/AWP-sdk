use crate::facts::Link;
use crate::icons::IconKind;
use crate::view_filter::{Index, ViewFilter, slug};
use awp_core::{
    AddOnContract, AddOnInteraction, AddOnKind, AddOnSource, CatalogAddOn, IgnoredUpstream,
    Loadout, LoadoutId, Overlay, OverlayMode, PatchEntry, PatchKind, PatchSeriesRecord, Scope,
    SymbolInfo, TrackedUpstream, WorkspaceSnapshot,
};
use std::collections::HashSet;

pub(crate) struct External<'a> {
    pub overlay: &'a Overlay,
    pub add_on: Option<&'a CatalogAddOn>,
    pub loadouts: Vec<LoadoutId>,
    pub series: Option<&'a PatchSeriesRecord>,
}

pub(crate) struct Records<'a> {
    pub snapshot: &'a WorkspaceSnapshot,
    pub index: Index<'a>,
    filter: ViewFilter<'a>,
}

pub(crate) struct Selection<'a> {
    pub externals: Vec<External<'a>>,
    pub series: Vec<&'a PatchSeriesRecord>,
    pub add_ons: Vec<&'a CatalogAddOn>,
    pub contracts: Vec<&'a AddOnContract>,
    pub interactions: Vec<&'a AddOnInteraction>,
    pub tracked: Vec<&'a TrackedUpstream>,
    pub ignored: Vec<&'a IgnoredUpstream>,
}

pub(crate) fn loadout_folder(loadout: &Loadout) -> Option<&str> {
    let path = loadout.span.file.as_str();
    let root = path.strip_suffix("/.awp/loadout.json")?;
    root.rsplit('/').next()
}

pub(crate) fn source_text(source: &AddOnSource) -> (String, Option<&str>) {
    match source {
        AddOnSource::Local { path } => (path.clone(), None),
        AddOnSource::Repository {
            url,
            path,
            revision,
            ..
        } => {
            let parts: Vec<_> = [url.as_str(), path.as_str()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect();
            (parts.join(" · "), revision.as_deref())
        }
        AddOnSource::Npx { spec } => (spec.clone(), None),
    }
}

impl External<'_> {
    pub fn patches(&self) -> Vec<&PatchEntry> {
        let Some(series) = self.series else {
            return Vec::new();
        };
        let mut reached: HashSet<&str> = self.add_on.iter().map(|item| item.id.as_str()).collect();
        for _ in 0..series.patches.len() {
            let before = reached.len();
            for patch in &series.patches {
                if patch
                    .requires
                    .iter()
                    .any(|id| reached.contains(id.as_str()))
                {
                    reached.extend(patch.add_on_id.as_deref());
                    reached.insert(&patch.id);
                }
            }
            if reached.len() == before {
                break;
            }
        }
        let own: Vec<_> = series
            .patches
            .iter()
            .filter(|patch| reached.contains(patch.id.as_str()))
            .collect();
        if own.is_empty() && self.overlay.mode == OverlayMode::Patched {
            series.patches.iter().collect()
        } else {
            own
        }
    }

    pub fn is_patched(&self) -> bool {
        self.overlay.mode == OverlayMode::Patched || !self.patches().is_empty()
    }

    pub fn holds(&self, search: &str) -> bool {
        let overlay = self.overlay;
        let texts = [&overlay.symbol, &overlay.upstream, &overlay.path];
        let about = self.add_on.into_iter();
        let about = about.flat_map(|item| [&item.name, &item.description, &item.status]);
        let mut texts = texts.into_iter().chain(about);
        texts.any(|text| text.to_lowercase().contains(search))
    }
}

impl<'a> Records<'a> {
    pub fn new(snapshot: &'a WorkspaceSnapshot, filter: ViewFilter<'a>) -> Self {
        Self {
            snapshot,
            index: Index::new(snapshot),
            filter,
        }
    }

    pub fn external(&self, overlay: &'a Overlay) -> External<'a> {
        let add_on = self.snapshot.catalog_add_ons.iter().find(|item| {
            let slug = item.id.strip_prefix("skill:").unwrap_or(&item.id);
            item.kind == AddOnKind::Skill
                && item.span.file == overlay.span.file
                && slug == overlay.symbol
        });
        let owners = add_on.map_or(&[][..], |item| &item.loadouts);
        let owners: Vec<_> = if owners.is_empty() {
            let loadouts = self.snapshot.loadouts.iter();
            loadouts
                .filter(|item| item.skills.contains(&overlay.target))
                .map(|item| item.id.clone())
                .collect()
        } else {
            owners.to_vec()
        };
        let series = add_on.and_then(|item| item.patch_series.as_ref());
        let series = series.and_then(|file| self.snapshot.patch_series_for_file(file));
        External {
            overlay,
            add_on,
            loadouts: owners,
            series: series.filter(|item| item.patch_kind() == PatchKind::Skill),
        }
    }

    pub fn keeps_loadout(&self, id: &LoadoutId) -> bool {
        let keep = self.filter.keep;
        keep(&Scope::Loadout(id.clone()))
            || self
                .snapshot
                .projects
                .iter()
                .any(|project| project.bound_loadouts.contains(id) && keep(&project.scope))
    }

    fn keeps_add_on(&self, item: &CatalogAddOn) -> bool {
        let keep = self.filter.keep;
        keep(&self.index.file_scope(&item.span.file))
            || item.loadouts.iter().any(|id| self.keeps_loadout(id))
            || self
                .snapshot
                .projects
                .iter()
                .any(|project| project.bound_add_ons.contains(&item.id) && keep(&project.scope))
    }

    pub fn filtered(&self, search: &str) -> Selection<'a> {
        let snapshot = self.snapshot;
        let keep = self.filter.keep;
        let matches = |texts: &[&str]| {
            search.is_empty()
                || texts
                    .iter()
                    .any(|text| text.to_lowercase().contains(search))
        };
        let externals = snapshot
            .overlays
            .iter()
            .map(|overlay| self.external(overlay))
            .filter(|item| {
                keep(&self.index.file_scope(&item.overlay.span.file))
                    || item.loadouts.iter().any(|id| self.keeps_loadout(id))
                    || item.add_on.is_some_and(|item| self.keeps_add_on(item))
            })
            .filter(|item| item.holds(search))
            .collect();
        let series = snapshot
            .patch_series
            .iter()
            .filter(|item| item.patch_kind() == PatchKind::Skill)
            .filter(|item| {
                keep(&self.index.file_scope(&item.index_file))
                    || item
                        .loadout
                        .as_ref()
                        .is_some_and(|id| self.keeps_loadout(id))
            })
            .filter(|item| {
                matches(&[
                    &item.id,
                    &item.product_id,
                    &item.artifact,
                    item.index_file.as_str(),
                ]) || item.patches.iter().any(|patch| matches(&[&patch.id]))
            })
            .collect();
        let add_ons = snapshot
            .catalog_add_ons
            .iter()
            .filter(|item| !matches!(item.kind, AddOnKind::Skill | AddOnKind::Patch))
            .filter(|item| {
                self.keeps_add_on(item) && matches(&[&item.name, &item.description, &item.id])
            })
            .collect();
        let mut contracts: Vec<_> = snapshot
            .add_on_contracts
            .iter()
            .filter(|item| {
                keep(&self.index.file_scope(&item.file))
                    || item.providers.iter().any(|id| {
                        snapshot
                            .catalog_add_on(id)
                            .is_some_and(|asset| self.keeps_add_on(asset))
                    })
            })
            .collect();
        let interactions = snapshot
            .add_on_interactions
            .iter()
            .filter(|item| {
                keep(&self.index.file_scope(&item.file))
                    || contracts
                        .iter()
                        .any(|contract| item.contract_ids.contains(&contract.id))
            })
            .filter(|item| matches(&[&item.id, &item.summary, &item.guidance]))
            .collect();
        contracts.retain(|item| matches(&[&item.id, &item.title, &item.summary]));
        let coverage = &snapshot.skill_coverage;
        let mut tracked: Vec<_> = coverage
            .iter()
            .flat_map(|record| &record.tracked)
            .filter(|item| {
                let mut owners = snapshot
                    .loadouts
                    .iter()
                    .filter(|owner| loadout_folder(owner).unwrap_or(&owner.symbol) == item.loadout)
                    .peekable();
                if owners.peek().is_none() {
                    keep(&Scope::Global)
                } else {
                    owners.any(|owner| self.keeps_loadout(&owner.id))
                }
            })
            .collect();
        let ignored = coverage
            .iter()
            .flat_map(|record| &record.ignored)
            .filter(|item| {
                keep(&Scope::Global) || tracked.iter().any(|source| source.url == item.url)
            })
            .filter(|item| matches(&[&item.url, &item.path, &item.reason]))
            .collect();
        tracked.retain(|item| matches(&[&item.loadout, &item.url, &item.root]));
        Selection {
            externals,
            series,
            add_ons,
            contracts,
            interactions,
            tracked,
            ignored,
        }
    }

    pub fn add_on_link(&self, id: &str) -> Link {
        let overlay = self
            .snapshot
            .overlays
            .iter()
            .find(|overlay| id.strip_prefix("skill:") == Some(overlay.symbol.as_str()));
        if let Some(overlay) = overlay {
            return Link::symbol(&self.index, &overlay.id.clone().into());
        }
        let skill = self
            .snapshot
            .skills
            .iter()
            .find(|skill| id.strip_prefix("skill:") == Some(skill.symbol.as_str()));
        match skill {
            Some(skill) => Link::symbol(&self.index, &skill.id.clone().into()),
            None => Link {
                label: id.to_owned(),
                icon: IconKind::Overlay,
                color: None,
                hint: String::new(),
                event: None,
            },
        }
    }

    pub fn series_title(&self, series: &PatchSeriesRecord) -> String {
        patch_series_title(self.snapshot, series)
    }
}

pub fn patch_series_title(snapshot: &WorkspaceSnapshot, series: &PatchSeriesRecord) -> String {
    let owner = match &series.loadout {
        Some(id) => snapshot
            .symbol(&id.clone().into())
            .map_or(slug(id.as_str()), SymbolInfo::label),
        None => &series.artifact,
    };
    let parts = [owner, series.product_id.as_str()];
    let parts: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    parts.join(" · ")
}
