mod glossary;
use awp_core::*;

pub fn relation_index(snapshot: &WorkspaceSnapshot) -> RelationIndex {
    let mut edges = awp_lang::dependency_edges(snapshot);
    let mut link = |from: AnyEntityId, kind, to: AnyEntityId| {
        edges.insert(RelationEdge { from, kind, to });
    };
    for workflow in &snapshot.workflows {
        for id in workflow.loadout.iter().chain(
            workflow
                .steps
                .iter()
                .filter_map(|step| step.loadout.as_ref()),
        ) {
            link(
                workflow.id.clone().into(),
                RelationKind::Uses,
                id.clone().into(),
            );
        }
        for id in workflow.steps.iter().flat_map(|step| &step.tenets) {
            link(workflow.id.clone().into(), RelationKind::Uses, id.clone());
        }
    }
    for loadout in &snapshot.loadouts {
        for nested in &loadout.nested_loadouts {
            link(
                loadout.id.clone().into(),
                RelationKind::Includes,
                nested.clone().into(),
            );
        }
    }
    for project in &snapshot.projects {
        let links = crate::projects::declared(snapshot, project);
        for id in links.depends_on {
            link(project.id.clone().into(), RelationKind::Uses, id.into());
        }
        for id in links.related_to {
            link(project.id.clone().into(), RelationKind::Related, id.into());
        }
        for name in &project.bound_profiles {
            if let Ok(profile) = crate::delivery::bound_profile(snapshot, &project.id, name) {
                link(
                    project.id.clone().into(),
                    RelationKind::Binds,
                    profile.id.clone().into(),
                );
            }
        }
        for loadout in &project.bound_loadouts {
            link(
                project.id.clone().into(),
                RelationKind::Binds,
                loadout.clone().into(),
            );
        }
        for workflow in &snapshot.workflows {
            if project.workflow_files.contains(&workflow.span.file)
                || workflow
                    .backing_doc
                    .as_ref()
                    .is_some_and(|f| project.workflow_files.contains(f))
            {
                link(
                    project.id.clone().into(),
                    RelationKind::Includes,
                    workflow.id.clone().into(),
                );
            }
        }
    }
    for adviser in &snapshot.advisers {
        for id in adviser
            .skills
            .iter()
            .cloned()
            .map(AnyEntityId::from)
            .chain(adviser.loadouts.iter().cloned().map(Into::into))
        {
            link(adviser.id.clone().into(), RelationKind::Uses, id);
        }
        for name in &adviser.workflows {
            let mut matches = snapshot.workflows.iter().filter(|w| {
                w.id.as_str() == name || w.symbol == *name || w.span.file.as_str() == name
            });
            if let Some(workflow) = matches.next()
                && matches.next().is_none()
            {
                link(
                    adviser.id.clone().into(),
                    RelationKind::Uses,
                    workflow.id.clone().into(),
                );
            }
        }
    }
    for patch in &snapshot.software_patches {
        if let Scope::Project(project) = snapshot.patch_owner(patch) {
            link(
                patch.id.clone().into(),
                RelationKind::BelongsTo,
                project.into(),
            );
        }
    }
    for (from, ids) in snapshot
        .profiles
        .iter()
        .map(|p| (AnyEntityId::from(p.id.clone()), &p.add_ons))
        .chain(
            snapshot
                .projects
                .iter()
                .map(|p| (p.id.clone().into(), &p.bound_add_ons)),
        )
        .chain(
            snapshot
                .loadouts
                .iter()
                .map(|p| (p.id.clone().into(), &p.add_ons)),
        )
    {
        for id in ids {
            let asset = snapshot.catalog_add_on(id);
            if let Some(skill) = crate::delivery::mounted_skill(snapshot, id, asset, None) {
                link(
                    from.clone(),
                    RelationKind::Includes,
                    skill.id.clone().into(),
                );
            }
            if let Some(asset) = asset {
                for overlay in snapshot.overlays.iter().filter(|o| o.span == asset.span) {
                    link(
                        from.clone(),
                        RelationKind::Includes,
                        overlay.id.clone().into(),
                    );
                }
            }
        }
    }
    let mut index = RelationIndex {
        glossary: glossary::usages(snapshot, &mut edges),
        ..Default::default()
    };
    for edge in edges {
        if edge.from != edge.to {
            index
                .uses
                .entry(edge.from.clone())
                .or_default()
                .push(edge.clone());
            index.used_by.entry(edge.to.clone()).or_default().push(edge);
        }
    }
    index
}
