use crate::resolve_delivery;
use awp_core::*;
use std::collections::{BTreeMap, BTreeSet};

pub fn analyze_surfaces(snapshot: &WorkspaceSnapshot) -> SurfaceReport {
    let mut report = SurfaceReport {
        surfaces: snapshot.surfaces.clone(),
        rulings: snapshot.overlap_rulings.clone(),
        ..Default::default()
    };
    let mut content = BTreeMap::new();
    discover(snapshot, &mut report, &mut content);
    report.surfaces.sort_by(|a, b| a.id.cmp(&b.id));
    for surface in &mut report.surfaces {
        surface.receivers.sort();
        surface.receivers.dedup();
        if let Some(text) = content.get(&surface.id) {
            surface
                .tokens
                .get_or_insert_with(|| awp_lang::estimate_tokens(text) as u64);
        }
        for (topics, role) in [
            (&surface.defines, Responsibility::Defines),
            (&surface.uses, Responsibility::Uses),
            (&surface.adapts, Responsibility::Adapts),
        ] {
            for topic in topics {
                report
                    .matrix
                    .entry(topic.clone())
                    .or_default()
                    .entry(surface.owner.clone())
                    .or_default()
                    .insert(role);
            }
        }
    }
    report.findings = findings(&report, &content);
    report
}

fn owner(scope: &Scope) -> String {
    match scope {
        Scope::Global => "global".into(),
        Scope::Workspace => "workspace".into(),
        Scope::Project(id) => id.to_string(),
        Scope::Adviser(id) => id.to_string(),
        Scope::Loadout(id) => id.to_string(),
    }
}

fn discover<'a>(
    snapshot: &'a WorkspaceSnapshot,
    report: &mut SurfaceReport,
    content: &mut BTreeMap<String, &'a str>,
) {
    let surfaces = &mut report.surfaces;
    let mut reach = BTreeMap::<String, Vec<String>>::new();
    for receiver in snapshot.delivery_receivers() {
        if let Ok(delivery) = resolve_delivery(snapshot, &receiver, None) {
            for item in delivery.items {
                if matches!(item.kind, DeliveryKind::Skill | DeliveryKind::Instruction) {
                    reach.entry(item.id).or_default().push(receiver.id().into());
                }
            }
        }
    }
    for doc in &snapshot.documents {
        if !matches!(
            doc.kind,
            DocumentKind::StandingRule
                | DocumentKind::WorkflowDoc
                | DocumentKind::Soul
                | DocumentKind::Rubric
        ) {
            continue;
        }
        if surfaces.iter().any(|s| matches_file(s, doc.id.as_str())) {
            continue;
        }
        surfaces.push(InstructionSurface {
            id: doc.id.to_string(),
            name: doc.title.clone(),
            owner: owner(&doc.scope),
            file: Some(doc.id.clone()),
            ..Default::default()
        });
    }
    for h in &snapshot.harnesses {
        let order = report.load_orders.entry(h.id.clone()).or_default();
        for (index, path) in h.instruction_files.iter().flatten().enumerate() {
            if !surfaces.iter().any(|s| matches_file(s, path)) {
                surfaces.push(InstructionSurface {
                    id: path.clone(),
                    name: path.clone(),
                    owner: h.id.clone(),
                    source_path: Some(path.clone()),
                    origin: SurfaceOrigin::Runtime,
                    ..Default::default()
                });
            }
            for surface in surfaces.iter_mut().filter(|s| matches_file(s, path)) {
                order.push(surface.id.clone());
                if surface.load_trigger == LoadTrigger::Manual {
                    surface.order = index;
                    surface.load_trigger = LoadTrigger::AlwaysOn;
                }
                surface.receivers.push(h.id.clone());
            }
        }
    }
    for skill in &snapshot.skills {
        let local = skill.span.file.as_str().ends_with("SKILL.md");
        let id = skill.id.as_str();
        let compiled = snapshot.compiled_skill(&skill.id);
        if !surfaces
            .iter()
            .any(|s| s.id == id || (local && matches_file(s, skill.span.file.as_str())))
        {
            surfaces.push(InstructionSurface {
                id: id.into(),
                name: skill.title.clone(),
                owner: skill.module.to_string(),
                file: Some(skill.span.file.clone()),
                source_path: if local {
                    None
                } else {
                    compiled.map(|c| c.relative_path.clone())
                },
                format: "markdown".into(),
                origin: if local {
                    SurfaceOrigin::Authored
                } else {
                    SurfaceOrigin::Built
                },
                load_trigger: LoadTrigger::OnDemand,
                ..Default::default()
            });
        }
        for surface in surfaces
            .iter_mut()
            .filter(|s| s.id == id || (local && matches_file(s, skill.span.file.as_str())))
        {
            if let Some(receivers) = reach.get(id) {
                surface.receivers.extend(receivers.iter().cloned());
            }
            if !local && let Some(compiled) = compiled {
                content.insert(surface.id.clone(), compiled.markdown.as_str());
            }
        }
    }
    for surface in surfaces {
        if surface.file.is_none()
            && let Some(path) = surface.path()
        {
            surface.file = snapshot
                .files
                .iter()
                .find(|f| f.id.as_str() == path)
                .map(|f| f.id.clone());
        }
        if surface.format.is_empty() {
            surface.format = match surface.path().and_then(|p| p.rsplit_once('.')) {
                Some((_, "md")) => "markdown",
                Some((_, ext)) => ext,
                None => "text",
            }
            .into();
        }
        if let Some(file) = surface.file.as_ref().and_then(|id| snapshot.file(id)) {
            if let Some(receivers) = reach.get(file.id.as_str()) {
                surface.receivers.extend(receivers.iter().cloned());
            }
            content.entry(surface.id.clone()).or_insert(&file.content);
        }
    }
}

fn matches_file(surface: &InstructionSurface, path: &str) -> bool {
    surface.id == path
        || surface.path() == Some(path)
        || surface.file.as_ref().is_some_and(|f| f.as_str() == path)
}

fn root<'a>(
    surface: &'a InstructionSurface,
    by_id: &BTreeMap<&str, &'a InstructionSurface>,
) -> &'a str {
    let mut current = surface;
    let mut visited = BTreeSet::new();
    while let Some(parent) = current.built_from.as_deref() {
        if !visited.insert(&current.id) {
            return &surface.id;
        }
        let Some(next) = by_id.get(parent) else {
            return parent;
        };
        current = next;
    }
    &current.id
}

fn findings(report: &SurfaceReport, content: &BTreeMap<String, &str>) -> Vec<SurfaceFinding> {
    use SurfaceFindingKind::*;
    let mut results = BTreeSet::new();
    let mut by_id: BTreeMap<_, _> = report.surfaces.iter().map(|s| (s.id.as_str(), s)).collect();
    for s in &report.surfaces {
        if let Some(path) = s.path() {
            by_id.entry(path).or_insert(s);
        }
    }
    let mut paths = BTreeMap::<_, Vec<&InstructionSurface>>::new();
    let mut copies = BTreeMap::<_, Vec<&InstructionSurface>>::new();
    let mut topics = BTreeMap::<_, Vec<&InstructionSurface>>::new();
    for s in &report.surfaces {
        let mut add = |kind, other: Option<&InstructionSurface>, topic: Option<&String>| {
            let right = other.map(|other| other.id.clone());
            if matches!(kind, ExactCopyWithoutSharedOrigin | OverlapCandidate)
                && report.rulings.iter().any(|r| {
                    matches!(
                        r.decision,
                        OverlapDecision::IntendedCopy | OverlapDecision::NotTheSame
                    ) && r.topic.as_ref().is_none_or(|t| Some(t) == topic)
                        && ((r.left == s.id && Some(&r.right) == right.as_ref())
                            || (r.right == s.id && Some(&r.left) == right.as_ref()))
                })
            {
                return;
            }
            results.insert(SurfaceFinding {
                kind,
                left: s.id.clone(),
                right,
                topic: topic.cloned(),
            });
        };
        if s.receivers.is_empty() {
            add(UnreachedSurface, None, None)
        }
        if let Some(path) = s.path() {
            let writers = paths.entry(path).or_default();
            for other in writers.iter() {
                if other.owner != s.owner {
                    add(MultiWriterCollision, Some(other), None)
                }
            }
            writers.push(s);
        }
        if let Some(text) = content.get(&s.id) {
            if s.origin == SurfaceOrigin::Built
                && let Some(source) = s.built_from.as_deref().and_then(|id| by_id.get(id))
                && content
                    .get(&source.id)
                    .is_some_and(|original| original != text)
            {
                add(BuiltVsSourceDrift, Some(source), None)
            }
            if !text.trim().is_empty() {
                let identical = copies.entry(*text).or_default();
                for other in identical.iter() {
                    if root(other, &by_id) != root(s, &by_id)
                        && (s.path().is_none() || other.path() != s.path())
                    {
                        add(ExactCopyWithoutSharedOrigin, Some(other), None)
                    }
                }
                identical.push(s);
            }
        }
        for topic in &s.defines {
            let defining = topics.entry(topic).or_default();
            for other in defining.iter() {
                if other.id != s.id {
                    add(OverlapCandidate, Some(other), Some(topic))
                }
            }
            defining.push(s);
        }
    }
    results.into_iter().collect()
}
