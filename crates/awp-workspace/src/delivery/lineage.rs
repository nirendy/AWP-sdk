use super::*;

pub(super) fn excluders(snapshot: &WorkspaceSnapshot) -> BTreeMap<&str, &[String]> {
    let loadouts = snapshot.loadouts.iter();
    let loadouts = loadouts.map(|item| (item.id.as_str(), item.exclude.as_slice()));
    let profiles = snapshot.profiles.iter();
    let profiles = profiles.map(|item| (item.id.as_str(), item.exclude.as_slice()));
    loadouts
        .chain(profiles)
        .filter(|(_, exclude)| !exclude.is_empty())
        .collect()
}

impl Resolver<'_> {
    fn inherited(&self, owner: &AnyEntityId) -> &[InheritedItem] {
        let s = self.snapshot;
        match owner {
            AnyEntityId::Skill(id) => s.skill(id).map(|item| &item.inherited),
            AnyEntityId::Loadout(id) => s.loadout(id).map(|item| &item.inherited),
            AnyEntityId::Profile(id) => s.profile(id).map(|item| &item.inherited),
            AnyEntityId::Policy(id) => s.policy(id).map(|item| &item.inherited),
            _ => None,
        }
        .map_or(&[], Vec::as_slice)
    }

    pub(super) fn member_paths(
        &self,
        owner: impl Into<AnyEntityId>,
        item: &str,
        path: &[String],
    ) -> Vec<Vec<String>> {
        let mut pending = vec![(owner.into(), path.to_vec())];
        let mut paths = Vec::new();
        while let Some((owner, path)) = pending.pop() {
            let entries = self.inherited(&owner).iter();
            let entries = entries.filter(|known| {
                known.item == item && known.from != owner && !path.contains(&known.from.to_string())
            });
            let (excluded, kept): (Vec<_>, Vec<_>) = entries.partition(|known| known.excluded);
            let followed = if kept.is_empty() { excluded } else { kept };
            if followed.is_empty() {
                paths.push(path);
                continue;
            }
            for known in followed.into_iter().rev() {
                let next = branch(&path, known.from.as_str());
                pending.push((known.from.clone(), next));
            }
        }
        paths
    }

    pub(super) fn member_path(
        &self,
        owner: impl Into<AnyEntityId>,
        item: &str,
        path: &[String],
    ) -> Vec<String> {
        let paths = self.member_paths(owner, item, path).into_iter();
        paths.min_by_key(Vec::len).unwrap_or_else(|| path.to_vec())
    }

    pub(super) fn harness_path(
        &self,
        harness: &HarnessRecord,
        field: &str,
        path: &[String],
    ) -> Vec<String> {
        let mut path = path.to_vec();
        let mut current = harness;
        while let Some(base) = current.inherited.get(field)
            && !path.contains(base)
            && let Some(base) = self.snapshot.harness(base)
        {
            path.push(base.id.clone());
            current = base;
        }
        path
    }

    fn names(&self, exclusion: &str, id: &str) -> bool {
        exclusion == id
            || (exclusion.starts_with("skill:") && id.contains("#skill:") && {
                let s = self.snapshot;
                let asset = s.catalog_add_on(exclusion);
                let owners = s.loadouts.iter();
                let owners = owners.filter(|l| l.add_ons.iter().any(|known| known == exclusion));
                owners.map(Some).chain([None]).any(|owner| {
                    composition::mounted_skill(s, exclusion, asset, owner)
                        .is_some_and(|skill| skill.id.as_str() == id)
                })
            })
    }

    pub(super) fn withhold(&mut self, id: &str, span: Option<&Span>, path: &[String]) -> bool {
        let excluder = path.iter().rev().find(|part| {
            let exclude = self.excluders.get(part.as_str());
            exclude.is_some_and(|ids| ids.iter().any(|known| self.names(known, id)))
        });
        let Some(excluder) = excluder else {
            return false;
        };
        self.exclude(id, excluder, span, path);
        true
    }

    pub(super) fn exclude(&mut self, id: &str, by: &str, span: Option<&Span>, path: &[String]) {
        let path = branch(path, id);
        let excluded = &mut self.report.excluded;
        match excluded
            .iter_mut()
            .find(|known| known.id == id && known.excluded_by == by)
        {
            Some(known) if known.paths.contains(&path) => {}
            Some(known) => known.paths.push(path),
            None => excluded.push(DeliveryExclusion {
                id: id.to_owned(),
                excluded_by: by.to_owned(),
                span: span.cloned(),
                paths: vec![path],
            }),
        }
    }

    pub(super) fn left_behind(&mut self, owner: impl Into<AnyEntityId>, path: &[String]) {
        let owner = owner.into();
        let left: Vec<_> = self
            .inherited(&owner)
            .iter()
            .filter(|known| known.excluded)
            .map(|known| known.item.clone())
            .collect();
        for item in left {
            let path = self.member_path(owner.clone(), &item, path);
            let symbol = item.parse().ok().and_then(|id| self.snapshot.symbol(&id));
            let span = symbol.and_then(|info| info.span.as_ref());
            if !self.withhold(&item, span, &path) {
                self.exclude(&item, owner.as_str(), span, &path);
            }
        }
    }
}
