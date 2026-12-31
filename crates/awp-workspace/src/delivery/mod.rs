mod composition;
mod lineage;
pub(crate) use composition::{bound_profile, mounted_skill};

use crate::{load::digest, position::span};
use anyhow::{Context, Result, bail, ensure};
use awp_core::*;
use std::collections::BTreeMap;

pub fn delivery_receiver(s: &WorkspaceSnapshot, query: &str) -> Result<DeliveryReceiver> {
    let receivers = s.delivery_receivers();
    if let Some(exact) = receivers.iter().find(|r| r.id() == query) {
        return Ok(exact.clone());
    }
    let matches: Vec<_> = receivers
        .into_iter()
        .filter(|r| {
            let Some((_, local)) = r.id().split_once('#') else {
                return false;
            };
            local == query
                || local
                    .split_once(':')
                    .is_some_and(|(_, slug)| slug == kebab_slug(query))
        })
        .collect();
    match matches.as_slice() {
        [receiver] => Ok(receiver.clone()),
        [] => bail!("Unknown receiver {query}"),
        _ => bail!(
            "Ambiguous receiver {query}. Use a full ID: {}",
            matches
                .iter()
                .map(DeliveryReceiver::id)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

pub fn resolve_delivery(
    snapshot: &WorkspaceSnapshot,
    receiver: &DeliveryReceiver,
    harness: Option<&str>,
) -> Result<DeliveryReport> {
    use DeliveryReceiver::*;
    let profile = match receiver {
        Profile(id) => Some(snapshot.profile(id).context("Unknown profile")?),
        _ => None,
    };
    let selected = match receiver {
        Harness(id) => {
            ensure!(
                harness.is_none_or(|other| other == id),
                "Conflicting harness IDs"
            );
            Some(id.as_str())
        }
        _ => harness.or_else(|| {
            let [id] = profile?.harnesses.as_slice() else {
                return None;
            };
            snapshot.harness(id).map(|h| h.id.as_str())
        }),
    };
    let harness = selected
        .map(|id| {
            snapshot
                .harness(id)
                .with_context(|| format!("Unknown harness {id}"))
        })
        .transpose()?;
    let budget = harness
        .and_then(|h| h.owned_token_budget)
        .or_else(|| profile?.always_on_budget.map(|n| n as u64));
    let mut resolver = Resolver {
        snapshot,
        harness,
        evidence: BTreeMap::new(),
        positions: BTreeMap::new(),
        excluders: lineage::excluders(snapshot),
        report: DeliveryReport {
            receiver: receiver.clone(),
            harness: selected.map(str::to_owned),
            owned_tokens: 0,
            owned_budget: budget,
            on_demand_tokens: 0,
            runtime_tokens: None,
            has_unknown_sizes: false,
            items: Vec::new(),
            left_out_not_approved: Vec::new(),
            excluded: Vec::new(),
        },
    };
    for observation in &snapshot.delivery_observations {
        if observation
            .harness
            .as_deref()
            .is_some_and(|h| Some(h) != selected)
        {
            continue;
        }
        if let Some(id) = &observation.receiver
            && delivery_receiver(snapshot, id).as_ref().ok() != Some(receiver)
        {
            continue;
        }
        if let Some(tokens) = observation.runtime_tokens {
            ensure!(
                resolver.report.runtime_tokens.replace(tokens).is_none(),
                "Multiple runtime measurements for {}",
                receiver.id()
            );
        }
        for (id, item) in &observation.items {
            let id = composition::mounted_skill(snapshot, id, snapshot.catalog_add_on(id), None)
                .map_or(id.as_str(), |skill| skill.id.as_str());
            ensure!(
                resolver.evidence.insert(id, item).is_none(),
                "Multiple receipts for {id}"
            );
        }
    }
    let root = vec![receiver.id().to_owned()];
    if let Some(h) = harness {
        let mut path = root.clone();
        if !matches!(receiver, Harness(_)) {
            path.push(h.id.clone());
        }
        let files = resolver.harness_path(h, "instruction_files", &path);
        for file in h.instruction_files.iter().flatten() {
            resolver.instruction(file, &files);
        }
        let roles = resolver.harness_path(h, "independent_roles", &path);
        for role in h.independent_roles.iter().flatten() {
            resolver.add(Item::new(role, DeliveryKind::IndependentRole, None), &roles);
        }
    }
    match receiver {
        Profile(_) => resolver.profile(profile.unwrap(), &root),
        Loadout(id) => {
            ensure!(snapshot.loadout(id).is_some(), "Unknown loadout {id}");
            resolver.loadouts(std::slice::from_ref(id), &[]);
        }
        Project(id) => {
            let project = snapshot.project(id).context("Unknown project")?;
            resolver.guards(&project.scope, &root);
            resolver.add_ons(&project.bound_add_ons, None, &root);
            for name in &project.bound_profiles {
                let profile = composition::bound_profile(snapshot, id, name)?;
                resolver.profile(profile, &branch(&root, profile.id.as_str()));
            }
            resolver.loadouts(&project.bound_loadouts, &root);
        }
        Adviser(id) => {
            let adviser = snapshot.adviser(id).context("Unknown adviser")?;
            resolver.guards(&adviser.scope, &root);
            if let Some(file) = &adviser.soul_file {
                resolver.instruction(file.as_str(), &root);
            }
            for skill in &adviser.skills {
                resolver.skill(skill, None, &root);
            }
            resolver.loadouts(&adviser.loadouts, &root);
        }
        Harness(_) => {}
    }
    resolver.guards(&Scope::Workspace, &root);
    resolver.guards(&Scope::Global, &root);
    Ok(resolver.report)
}

fn branch(path: &[String], id: &str) -> Vec<String> {
    let mut full = path.to_vec();
    full.push(id.to_owned());
    full
}

struct Resolver<'a> {
    snapshot: &'a WorkspaceSnapshot,
    harness: Option<&'a HarnessRecord>,
    evidence: BTreeMap<&'a str, &'a DeliveryEvidence>,
    positions: BTreeMap<String, usize>,
    excluders: BTreeMap<&'a str, &'a [String]>,
    report: DeliveryReport,
}

struct Item<'a> {
    id: &'a str,
    name: &'a str,
    kind: DeliveryKind,
    span: Option<Span>,
    revision: Option<String>,
    owned: Option<u64>,
    on_demand: Option<u64>,
    chars: Option<u64>,
}

impl<'a> Item<'a> {
    fn new(id: &'a str, kind: DeliveryKind, span: Option<&Span>) -> Self {
        Self {
            id,
            name: id,
            kind,
            span: span.cloned(),
            revision: None,
            owned: None,
            on_demand: None,
            chars: None,
        }
    }

    fn text(&mut self, text: &str) {
        self.chars = Some(text.chars().count() as u64);
        self.revision = Some(digest(text.as_bytes()));
    }
}

impl Resolver<'_> {
    fn instruction(&mut self, id: &str, path: &[String]) {
        let mut item = Item::new(id, DeliveryKind::Instruction, None);
        if let Some(file) = self.snapshot.files.iter().find(|f| f.id.as_str() == id) {
            item.span = Some(span(file, 0..file.content.len()));
            item.text(&file.content);
            item.owned = Some(awp_lang::estimate_tokens(&file.content) as u64);
        }
        self.add(item, path);
    }

    fn omit(&mut self, id: &str, reason: &str, span: Option<&Span>, path: &[String]) {
        if self.withhold(id, span, path) {
            return;
        }
        let omitted = &mut self.report.left_out_not_approved;
        let path = branch(path, id);
        if let Some(existing) = omitted.iter_mut().find(|o| o.id == id) {
            if !existing.paths.contains(&path) {
                existing.paths.push(path);
            }
        } else {
            omitted.push(DeliveryOmission {
                id: id.to_owned(),
                reason: reason.to_owned(),
                span: span.cloned(),
                paths: vec![path],
            });
        }
    }

    fn add(&mut self, item: Item<'_>, parent: &[String]) {
        if self.withhold(item.id, item.span.as_ref(), parent) {
            return;
        }
        let path = branch(parent, item.id);
        let report = &mut self.report;
        if let Some(&index) = self.positions.get(item.id) {
            let paths = &mut report.items[index].paths;
            if !paths.contains(&path) {
                paths.push(path);
            }
            return;
        }
        self.positions
            .insert(item.id.to_owned(), report.items.len());
        let evidence = self.evidence.get(item.id).copied();
        let observed_rev = evidence.and_then(|e| e.source_rev.clone());
        let source_rev = item.revision.or_else(|| observed_rev.clone());
        let fresh = evidence.filter(|_| observed_rev.is_none() || observed_rev == source_rev);
        let installed_rev = evidence.and_then(|e| e.installed_rev.clone());
        let status = match (&source_rev, &installed_rev) {
            (_, None) if evidence.is_some_and(|e| e.missing) => DeliveryStatus::Missing,
            (Some(source), Some(installed)) if source == installed => DeliveryStatus::Current,
            (Some(_), Some(_)) => DeliveryStatus::Drifted,
            _ => DeliveryStatus::Unknown,
        };
        let owned_tokens = fresh.and_then(|e| e.owned_tokens).or(item.owned);
        let on_demand_tokens = fresh.and_then(|e| e.on_demand_tokens).or(item.on_demand);
        if let Some(tokens) = owned_tokens {
            report.owned_tokens = report.owned_tokens.saturating_add(tokens);
        } else {
            report.has_unknown_sizes = true;
        }
        if let Some(tokens) = on_demand_tokens {
            report.on_demand_tokens = report.on_demand_tokens.saturating_add(tokens);
        }
        let limit = self.harness.and_then(|h| h.file_char_limit);
        let skill_patches = self
            .snapshot
            .overlays
            .iter()
            .filter(|overlay| {
                overlay.patch_kind() == Some(PatchKind::Skill)
                    && match item.kind {
                        DeliveryKind::Skill => overlay.target.as_str() == item.id,
                        DeliveryKind::AddOn => item.span.as_ref() == Some(&overlay.span),
                        _ => false,
                    }
            })
            .map(|overlay| overlay.id.clone())
            .collect();
        report.items.push(DeliveryItem {
            skill_patches,
            id: item.id.to_owned(),
            name: item.name.to_owned(),
            kind: item.kind,
            span: item.span,
            paths: vec![path],
            source_rev,
            installed_rev,
            status,
            loaded_state: fresh.map_or(LoadedState::Unknown, |e| e.loaded_state),
            owned_tokens,
            on_demand_tokens,
            file_chars: item.chars,
            exceeds_limit: item.chars.zip(limit).is_some_and(|(n, limit)| n > limit),
        });
    }
}
