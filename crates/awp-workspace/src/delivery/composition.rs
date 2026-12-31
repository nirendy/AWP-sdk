use super::*;

pub(crate) fn bound_profile<'a>(
    s: &'a WorkspaceSnapshot,
    project: &ProjectId,
    name: &str,
) -> Result<&'a Profile> {
    let source = project.as_str().split(['.', '#']).next();
    let mut candidates: Vec<_> = s
        .profiles
        .iter()
        .filter(|p| p.symbol == name || p.id.as_str() == name)
        .collect();
    let local = |p: &&Profile| p.module.as_str().split('.').next() == source;
    if candidates.iter().any(local) {
        candidates.retain(local);
    }
    match candidates.as_slice() {
        [profile] => Ok(profile),
        [] => bail!("Unknown profile {name} in {project}"),
        _ => bail!("Ambiguous profile {name} in {project}"),
    }
}

impl Resolver<'_> {
    pub(super) fn profile(&mut self, profile: &Profile, path: &[String]) {
        for id in &profile.add_ons {
            let path = self.member_path(profile.id.clone(), id, path);
            self.add_ons(std::slice::from_ref(id), None, &path);
        }
        for id in &profile.loadouts {
            let path = self.member_path(profile.id.clone(), id.as_str(), path);
            self.loadouts(std::slice::from_ref(id), &path);
        }
        self.left_behind(profile.id.clone(), path);
    }

    pub(super) fn loadouts(&mut self, roots: &[LoadoutId], parent: &[String]) {
        let mut pending: Vec<_> = roots.iter().rev().map(|id| (id, parent.to_vec())).collect();
        while let Some((id, mut path)) = pending.pop() {
            if path.iter().any(|part| part == id.as_str()) {
                continue;
            }
            let Some(loadout) = self.snapshot.loadout(id) else {
                continue;
            };
            if self.withhold(id.as_str(), Some(&loadout.span), &path) {
                continue;
            }
            path.push(id.to_string());
            let lineage = self.lineage(loadout, &path);
            for (base, path) in &lineage {
                self.guards(&Scope::Loadout(base.clone()), path);
            }
            for add_on in &loadout.add_ons {
                let path = self.member_path(id.clone(), add_on, &path);
                self.add_ons(std::slice::from_ref(add_on), Some(id), &path);
            }
            for policy in loadout
                .policies
                .iter()
                .filter_map(|id| self.snapshot.policy(id))
            {
                let path = self.member_path(id.clone(), policy.id.as_str(), &path);
                self.policy(policy, &path);
            }
            for skill in &loadout.skills {
                let path = self.member_path(id.clone(), skill.as_str(), &path);
                self.skill(skill, Some(id), &path);
            }
            for (base, path) in &lineage {
                for series in &self.snapshot.patch_series {
                    if series.loadout.as_ref() == Some(base) {
                        self.patches(series, path);
                    }
                }
            }
            self.left_behind(id.clone(), &path);
            for nested in loadout.nested_loadouts.iter().rev() {
                let path = self.member_path(id.clone(), nested.as_str(), &path);
                pending.push((nested, path));
            }
        }
    }

    fn policy(&mut self, projection: &PolicyProjection, parent: &[String]) {
        if self.withhold(projection.id.as_str(), None, parent) {
            return;
        }
        let own = branch(parent, projection.id.as_str());
        for item in projection.excluded_rules() {
            let id = format!("{}/{item}", projection.id);
            for path in self.member_paths(projection.id.clone(), item, &own) {
                let excluder = path.iter().rev().find(|part| {
                    let mut policies = self.snapshot.policies.iter();
                    policies.any(|policy| {
                        policy.id.as_str() == part.as_str()
                            && policy.exclude_rules.iter().any(|known| known == item)
                    })
                });
                let by = excluder.unwrap_or(&own[own.len() - 1]);
                self.exclude(&id, by, None, &path);
            }
        }
        for rule in &projection.rules {
            let id = format!("{}/{}", projection.id, rule.id);
            let paths = self.member_paths(projection.id.clone(), &rule.id, &own);
            let location = crate::position::policy_rule_span(self.snapshot, projection, rule);
            if rule.status.approval_group() != ApprovalGroup::InForce {
                for path in &paths {
                    self.omit(&id, "Policy rule is not approved", location.as_ref(), path);
                }
                continue;
            }
            for path in &paths {
                let mut item = Item::new(&id, DeliveryKind::Policy, location.as_ref());
                item.name = &rule.description;
                item.text(&rule.description);
                item.owned = Some(awp_lang::estimate_tokens(&rule.description) as u64);
                self.add(item, path);
            }
        }
    }

    pub(super) fn guards(&mut self, scope: &Scope, path: &[String]) {
        for guard in &self.snapshot.guards {
            let file = self.snapshot.file(&guard.span.file);
            if file.map_or(&Scope::Workspace, |f| &f.scope) != scope {
                continue;
            }
            let id = guard.id.as_str();
            if guard.status.approval_group() != ApprovalGroup::InForce {
                self.omit(id, "Guard is not approved", Some(&guard.span), path);
                continue;
            }
            let mut item = Item::new(id, DeliveryKind::Guard, Some(&guard.span));
            item.name = &guard.symbol;
            item.revision = file
                .and_then(|f| f.content.get(guard.span.start_byte..guard.span.end_byte))
                .filter(|text| !text.is_empty())
                .map(|text| digest(text.as_bytes()));
            self.add(item, path);
        }
    }

    pub(super) fn skill(&mut self, id: &SkillId, loadout: Option<&LoadoutId>, path: &[String]) {
        let s = self.snapshot;
        let Some(skill) = s.skill(id) else { return };
        if self.withhold(id.as_str(), Some(&skill.span), path) {
            return;
        }
        let mut item = Item::new(id.as_str(), DeliveryKind::Skill, Some(&skill.span));
        item.name = &skill.symbol;
        let next = branch(path, id.as_str());
        if let Some(compiled) = loadout
            .and_then(|l| s.compiled_skill_in_loadout(id, l))
            .or_else(|| s.compiled_skill(id))
        {
            item.owned = Some(compiled.budget.trigger_tokens as u64);
            item.on_demand = Some(compiled.budget.body_tokens as u64);
            let raw = s
                .file(&skill.span.file)
                .filter(|f| f.id.as_str().ends_with("SKILL.md"));
            item.text(raw.map_or(&compiled.markdown, |f| &f.content));
            for rule in &compiled.omitted_not_approved {
                let path = self.member_path(id.clone(), rule.as_str(), &next);
                self.omit(
                    rule.as_str(),
                    "Rule or its support is not approved",
                    s.principle(rule).map(|p| &p.span),
                    &path,
                );
            }
        }
        self.add(item, path);
        for overlay in &s.overlays {
            if overlay.target == *id {
                self.overlay(overlay, &next);
            }
        }
    }

    fn overlay(&mut self, overlay: &Overlay, path: &[String]) {
        let mut item = Item::new(
            overlay.id.as_str(),
            DeliveryKind::Overlay,
            Some(&overlay.span),
        );
        item.name = &overlay.symbol;
        item.revision = (!overlay.pin.is_empty()).then(|| overlay.pin.clone());
        self.add(item, path);
    }

    fn lineage(&self, loadout: &Loadout, path: &[String]) -> Vec<(LoadoutId, Vec<String>)> {
        let mut chain = vec![(loadout.id.clone(), path.to_vec())];
        let mut current = loadout;
        while let Some(base) = &current.extends
            && let Some(base) = self.snapshot.loadout(base)
            && chain.iter().all(|(known, _)| *known != base.id)
        {
            let path = branch(&chain[chain.len() - 1].1, base.id.as_str());
            chain.push((base.id.clone(), path));
            current = base;
        }
        chain
    }

    pub(super) fn add_ons(&mut self, ids: &[String], owner: Option<&LoadoutId>, path: &[String]) {
        let s = self.snapshot;
        let mut pending: Vec<_> = ids.iter().rev().map(|id| (id, path.to_vec())).collect();
        while let Some((id, path)) = pending.pop() {
            if path.contains(id) {
                continue;
            }
            let asset = s.catalog_add_on(id);
            let next = branch(&path, id);
            let loadout = path
                .last()
                .and_then(|key| s.loadouts.iter().find(|l| l.id.as_str() == key));
            let mounted = mounted_skill(s, id, asset, loadout);
            if self.withhold(id, asset.map(|a| &a.span), &path)
                || mounted
                    .is_some_and(|skill| self.withhold(skill.id.as_str(), Some(&skill.span), &path))
            {
                continue;
            }
            if let Some(asset) = asset {
                pending.extend(asset.requires.iter().rev().map(|id| (id, next.clone())));
                if let Some(series) = asset
                    .patch_series
                    .as_ref()
                    .and_then(|file| s.patch_series_for_file(file))
                {
                    self.patches(series, &next);
                }
            }
            if let Some(skill) = mounted {
                self.skill(&skill.id, owner.or(loadout.map(|l| &l.id)), &path);
                continue;
            }
            let kind = match asset.map(|a| a.kind) {
                Some(AddOnKind::Patch) => DeliveryKind::Patch,
                Some(AddOnKind::Instruction) => DeliveryKind::Instruction,
                _ => DeliveryKind::AddOn,
            };
            let mut item = Item::new(id, kind, asset.map(|a| &a.span));
            if let Some(asset) = asset {
                item.name = &asset.name;
                if let AddOnSource::Repository { revision, .. } = &asset.source {
                    item.revision = revision.clone();
                }
                if !asset.description.is_empty() && asset.kind == AddOnKind::Skill {
                    item.owned = Some(awp_lang::estimate_tokens(&asset.description) as u64);
                }
                for overlay in &s.overlays {
                    if overlay.span == asset.span {
                        self.overlay(overlay, &next);
                    }
                }
            }
            self.add(item, &path);
        }
    }

    fn patches(&mut self, series: &PatchSeriesRecord, path: &[String]) {
        for patch in &series.patches {
            let id = patch
                .add_on_id
                .clone()
                .unwrap_or_else(|| format!("{}#patch:{}", series.index_file, patch.id));
            let source = patch
                .patch_files
                .first()
                .and_then(|id| self.snapshot.file(id))
                .or_else(|| self.snapshot.file(&series.index_file));
            let mut item = Item::new(&id, DeliveryKind::Patch, None);
            item.name = &patch.id;
            item.span = source.map(|f| span(f, 0..f.content.len()));
            if let [file] = patch.patch_files.as_slice()
                && let Some(file) = self.snapshot.file(file)
            {
                item.revision = Some(digest(file.content.as_bytes()));
            }
            self.add(item, path);
        }
    }
}

pub(crate) fn mounted_skill<'a>(
    s: &'a WorkspaceSnapshot,
    id: &str,
    asset: Option<&CatalogAddOn>,
    loadout: Option<&Loadout>,
) -> Option<&'a Skill> {
    let name = id.strip_prefix("skill:")?;
    if let Some(loadout) = loadout
        && let Some(file) = s.file(&loadout.span.file)
        && let Some(skill) = s.references.iter().find_map(|reference| {
            let AnyEntityId::Skill(skill) = &reference.symbol_id else {
                return None;
            };
            let span = &reference.span;
            (span.file == file.id && file.content.get(span.start_byte..span.end_byte) == Some(name))
                .then(|| s.skill(skill))
                .flatten()
        })
    {
        return Some(skill);
    }
    if let Some(asset) = asset
        && let AddOnSource::Local { path } = &asset.source
        && !path.is_empty()
        && let Some(root) = asset
            .span
            .file
            .as_str()
            .strip_suffix("catalog/catalog.json")
    {
        let file = format!("{root}{}/SKILL.md", path.trim_end_matches('/'));
        if let Some(skill) = s
            .skills
            .iter()
            .find(|skill| skill.span.file.as_str() == file)
        {
            return Some(skill);
        }
    }
    let mut candidates = s.skills.iter().filter(|skill| {
        let folder = skill.span.file.as_str().rsplit('/').nth(1);
        let matches = |key: &str| skill.symbol == key || folder == Some(key);
        skill.id.as_str() == name
            || matches(name)
            || asset.is_some_and(|a| matches(&a.install_name))
    });
    let first = candidates.next()?;
    candidates.next().is_none().then_some(first)
}
