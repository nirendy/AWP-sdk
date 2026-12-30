use super::*;

pub(super) fn load(files: &[(&str, &str)]) -> WorkspaceSnapshot {
    let layout = SourceLayout {
        project_entities_dir: Some("entities".into()),
        workflows_graph_dirs: vec!["src/workflows".into()],
        marketplace_root: Some(".".into()),
        ..library_layout()
    };
    let (_root, local) = source("sample", RemoteKind::Local, files, layout, |_, _| {
        SourceOrigin::Local
    });
    load_federated(&[local]).unwrap()
}

#[test]
fn direct_tenet_links_survive_cycles_and_reach_decisions_without_kind_warnings() {
    let snapshot = load(&[
        (
            "shared/tenets/base-tenets.yaml",
            r#"tenets:
  premise:dry:
    status: accepted
    text: Soil dries.
    when_false: Soil stays damp.
    priority: 3
  vision:green:
    status: accepted
    role: vision
    text: A green field.
    confidence: 4
    derives_from: [premise:dry]
  vision:calm:
    status: accepted
    text: A calm place.
  principle:water:
    status: accepted
    text: Water often.
    from: [vision:green]
"#,
        ),
        (
            "projects/plot/tenets.yaml",
            r#"imports: {garden: ../../shared/tenets/base-tenets.yaml}
tenets:
  principle:plant:
    text: Plant early.
    priority: 5
    status: proposed
    derives_from: [garden#principle:water, principle:watch]
  principle:watch:
    status: proposed
    text: Watch moisture.
    from: [principle:plant]
"#,
        ),
        (
            "projects/plot/guards.yaml",
            r#"guards:
  - id: meter
    prevents: Dry soil.
    tenets:
      serves: [garden#premise:dry, garden#vision:green, principle:plant]
      tensions: [garden#vision:calm]
"#,
        ),
        ("projects/plot/decisions/site/index.md", "# Site"),
        ("projects/plot/decisions/site/drip.spec.md", "# Spec"),
        (
            "projects/plot/decisions/site/drip.md",
            r#"---
node_id: drip
area: watering
status: proposed
summary: Use a timer.
review_trigger: Rain.
tenets:
  serves: [principle:watch]
  tensions: [garden#vision:calm]
---
# Drip lines

Install a timer.
"#,
        ),
        (
            "projects/plot/decisions/prior.md",
            "---\nnode_id: prior\nupstream: [drip]\ntenets: {serves: [garden#vision:green]}\n---\n",
        ),
        ("projects/plot/decisions/notes.md", "# Notes"),
    ]);
    assert!(
        snapshot.diagnostics.is_empty(),
        "{:?}",
        snapshot.diagnostics
    );
    assert_eq!(snapshot.visions.len(), 2);
    assert_eq!(snapshot.premises[0].priority, Some(3));
    let water = snapshot
        .principles
        .iter()
        .find(|p| p.symbol == "water")
        .unwrap();
    assert_eq!(
        snapshot.vision(&water.from_visions[0]).unwrap().confidence,
        Some(4)
    );
    let plant = snapshot
        .principles
        .iter()
        .find(|p| p.symbol == "plant")
        .unwrap();
    assert_eq!(plant.from_principles.len(), 2);
    assert_eq!(plant.from, [snapshot.premises[0].id.clone()]);
    assert_eq!(
        (plant.status, plant.priority),
        (PremiseStatus::Proposed, Some(5))
    );
    let guard = &snapshot.guards[0];
    assert_eq!(guard.serves_tenets.len(), 3);
    assert_eq!(guard.serves, std::slice::from_ref(&plant.id));
    assert!(guard.tensions.is_empty());
    assert_eq!(snapshot.decisions.len(), 2);
    let decision = &snapshot.decisions[0];
    assert_eq!(decision.title, "Drip lines");
    assert_eq!(decision.body_lines, 3);
    assert_eq!(decision.status, DecisionStatus::Proposed);
    assert_eq!(decision.review_trigger.as_deref(), Some("Rain."));
    assert_eq!(
        snapshot
            .document(decision.spec_file.as_ref().unwrap())
            .unwrap()
            .kind,
        DocumentKind::DecisionSpec
    );
    assert_eq!(decision.serves[0].kind(), SymbolKind::Principle);
    assert_eq!(decision.tensions[0].kind(), SymbolKind::Vision);
    assert_eq!(
        snapshot
            .symbol(&decision.id.clone().into())
            .unwrap()
            .label(),
        "Drip lines"
    );
    assert!(
        snapshot
            .references_for(&decision.serves[0])
            .any(|r| r.span.file == decision.span.file)
    );
    let report = &snapshot.falsifications[0];
    assert_eq!(
        report
            .items
            .iter()
            .filter(|item| item.kind == SymbolKind::Decision)
            .count(),
        2
    );
    let path = &report
        .items
        .iter()
        .find(|item| item.id == AnyEntityId::Decision(decision.id.clone()))
        .unwrap()
        .path;
    assert!(path.contains(&AnyEntityId::Principle(plant.id.clone())));
    assert!(path.contains(&AnyEntityId::Vision(water.from_visions[0].clone())));
    let graph = awp_lang::compile_graph_json(&snapshot);
    for kind in [
        "decision_serves",
        "decision_tensions",
        "decision_upstream",
        "from_principle",
        "from_vision",
        "serves",
        "tensions",
    ] {
        assert!(
            graph["edges"]
                .as_array()
                .unwrap()
                .iter()
                .any(|edge| edge["kind"] == kind),
            "{kind}"
        );
    }
    let edited = apply_in_memory_edit(
        &snapshot,
        &decision.span.file,
        "---\nnode_id: [\n---\n".into(),
    );
    assert_eq!(edited.decisions.len(), 1);
    assert!(
        edited
            .diagnostics_for_file(&decision.span.file)
            .any(|item| item.severity == DiagnosticSeverity::Warning)
    );
    assert_eq!(reanalyze(&snapshot), snapshot);
}

#[test]
fn project_entities_merge_once_and_reanalysis_refreshes_adapters_budgets_and_seats() {
    let snapshot = load(&[
        (
            "entities/plot.md",
            "---\ntitle: Trial Plot\ndescription: Growth trial.\nproject_category: Garden\nstatus: active\nrepositories: [repo]\n---",
        ),
        ("entities/plan.md", "---\ntitle: Future plan\n---"),
        ("projects/plot/overview.md", "# Overview"),
        ("projects/plot/specs/details.md", "# Plan"),
        (
            "projects/plot/specs/loadouts/soil/tenets.yaml",
            "tenets: {vision:wet: {status: accepted, text: Wet soil.}}",
        ),
        (
            "projects/plot/specs/loadouts/soil/glossary.yaml",
            "terms: [{term: Soil, definition: Ground, status: active, related: [Dirt], imports: [Field]}]",
        ),
        (
            "projects/plot/proposed-tenets.yaml",
            "tenets: {vision:more: {status: proposed, text: More fruit.}}",
        ),
        (
            "projects/plot/specs/loadouts/soil/budgets.yaml",
            "class doc: 2-45\n**/*.md: doc\nfile.txt: 3\nlock: exempt - Generated",
        ),
        (
            "projects/plot/workflows/site/run.md",
            "# Run\n## Prepare\n~~~\n## Ignore\n~~~\n## Finish\n",
        ),
        (
            "projects/plot/workflow.json",
            r#"{"projectAdapter":{"interface":{"dispatcher":".awp/workflows/site/run.md","entrypoint":"start","markers":{"route":"Route"}},"modules":[{"id":"control","label":"Control","enabled":true,"resources":[{},{}]}]}}"#,
        ),
        (
            "projects/plot/marketplace.json",
            r#"{"members":[{"kind":"addOn","ref":"skill:sow"}]}"#,
        ),
        (
            "advisers/helper/profile.yaml",
            "name: Helper\npresence: active\ncouncil_seat: true\nadapters: {bot-runtime: {agent_name: Guide, agent_folder: support}}",
        ),
        (
            "catalog/advisers.json",
            r#"{"advisers":[{"id":"helper","name":"Coach","botId":"agent"},{"id":"spare"}]}"#,
        ),
    ]);
    assert_eq!(snapshot.stats.error_count, 0, "{:?}", snapshot.diagnostics);
    assert_eq!(snapshot.stats.warning_count, 3);
    assert_eq!(snapshot.projects.len(), 2);
    assert_eq!(snapshot.projects[0].name, "Future plan");
    let p = &snapshot.projects[1];
    assert_eq!(p.name, "Trial Plot");
    assert_eq!(p.description, "Growth trial.");
    assert_eq!(p.repositories, ["repo"]);
    assert_eq!(p.category.as_deref(), Some("Garden"));
    assert!(p.has_specs && p.has_glossary && p.has_tenets && p.has_budgets);
    assert!(p.overview_file.is_some());
    assert_eq!(p.bound_add_ons, ["skill:sow"]);
    assert_eq!(p.dispatcher.as_deref(), Some(p.workflow_files[0].as_str()));
    let adapter = p.adapter.as_ref().unwrap();
    assert_eq!(adapter.markers, ["Route"]);
    assert_eq!(adapter.modules[0].resource_count, 2);
    assert_eq!(snapshot.visions.len(), 2);
    assert_eq!(snapshot.terms[0].related, ["Dirt"]);
    assert_eq!(snapshot.terms[0].imports, ["Field"]);
    assert_eq!(snapshot.workflows[0].steps.len(), 2);
    assert_eq!(
        snapshot.workflows[0].steps[0].next[0],
        snapshot.workflows[0].steps[1].symbol
    );
    let budget = &snapshot.budgets[0];
    assert_eq!(budget.classes[0].max, 45);
    assert_eq!(budget.rules[0].class_name.as_deref(), Some("doc"));
    assert_eq!(budget.rules[1].ceiling, Some(3));
    assert_eq!(budget.rules[2].exempt_reason.as_deref(), Some("Generated"));
    let seat = &snapshot.advisers[0];
    assert_eq!(seat.presence.as_deref(), Some("active"));
    assert_eq!(seat.council_seat, Some(true));
    assert_eq!(seat.runtime_name.as_deref(), Some("Guide"));
    assert_eq!(seat.bot_id.as_deref(), Some("agent"));
    assert!(snapshot.advisers[1].marketplace_only);
    let next = apply_in_memory_edit(
        &snapshot,
        p.entity_file.as_ref().unwrap(),
        "---\ntitle: New\n---".into(),
    );
    assert_eq!(next.projects[1].name, "New");
    assert!(next.projects[1].repositories.is_empty());
    assert_eq!(reanalyze(&snapshot), snapshot);
}

#[test]
fn external_assets_keep_their_patch_evidence_and_workflow_owners() {
    let snapshot = load(&[
        (
            "catalog/catalog.json",
            r#"{"assets":[
          {"id":"skill:sort","kind":"skill","name":"Sort","source":{"type":"repository","url":"https://example.org/tasks","path":"tasks/sort","patches":"catalog/loadouts/tools/patches/index.json"},"versionPolicy":{"type":"pin","value":"v2"}},
          {"id":"skill:fetch","kind":"skill","source":{"type":"npx","spec":"fetch@1"}},
          {"id":"patch:fix","kind":"patch","source":{"type":"local","path":"fix"},"requires":["patch:base"],"config":{"indexPath":"catalog/loadouts/tools/patches/index.json"}}
        ]}"#,
        ),
        (
            "catalog/loadouts/tools/.awp/loadout.json",
            r#"{"loadout":{"members":[{"kind":"addOn","ref":"skill:sort"}]}}"#,
        ),
        (
            "catalog/loadouts/tools/skills/sort/SKILL.md",
            "---\nname: sort\ndescription: Sort items.\n---\n# Sort items\n",
        ),
        (
            "catalog/loadouts/tools/patches/index.json",
            r#"{"productId":"tool","artifact":"skill","patches":[{"id":"fix","addOnId":"patch:fix","files":["change.patch"],"behaviorChecks":["sorted"]}]}"#,
        ),
        (
            "catalog/loadouts/tools/patches/checks.json",
            r#"{"checks":{"sorted":[]}}"#,
        ),
        ("catalog/loadouts/tools/patches/fix/README.md", "# Fix"),
        (
            "catalog/loadouts/tools/patches/fix/change.patch",
            "@@ -1 +1 @@\n-old\n+new",
        ),
        ("catalog/runtime-patches/tool/runtime.patch", "@@ -1 +1 @@"),
        (
            "catalog/add-on-contracts/sort.json",
            r#"{"contracts":[{"id":"ordered","description":"Sort ascending.","selector":{"addOnIds":["skill:sort"]}}]}"#,
        ),
        (
            "catalog/add-on-interactions.json",
            r#"{"interactions":[{"id":"combine","kind":"bridge","severity":"info","when":{"all":[{"anyContractIds":["ordered"]}]}}]}"#,
        ),
        (
            "catalog/skill-coverage.json",
            r#"{"tracked":[{"loadout":"tools","url":"https://example.org/tasks","root":"tasks","pin":"v2"}],"ignored":[{"url":"https://example.org/tasks","path":"old","reason":"Retired"}]}"#,
        ),
        ("src/workflows/stage.ts", "invalid"),
        (
            "src/workflows/run.ts",
            r#"const finish: Stage = {directory:'02-end/show', name:'Show results'};
export const flow = {
  name: "Order items",
  nodes: ([{directory:"01-begin/sort", name:"Sort", entry:true, triggers:["sort these"], loadoutId:"tools", skillId:"skill:sort"}, finish] satisfies Stage[]).map(node => stage("basic",node)),
  edges: [edge("sort","show","optional","ready"),edge("show","sort","loop-back","retry")]
};"#,
        ),
    ]);
    assert!(
        snapshot.diagnostics.is_empty(),
        "{:?}",
        snapshot.diagnostics
    );
    assert_eq!(snapshot.catalog_add_ons.len(), 3);
    let asset = snapshot.catalog_add_on("skill:sort").unwrap();
    assert_eq!(asset.loadouts, [snapshot.loadouts[0].id.clone()]);
    assert_eq!(snapshot.overlays.len(), 2);
    let overlay = snapshot
        .overlays
        .iter()
        .find(|o| o.mode == OverlayMode::Patched)
        .unwrap();
    assert_eq!(overlay.target, snapshot.skills[0].id);
    assert_eq!(overlay.pin, "v2");
    assert_eq!(snapshot.patch_series.len(), 2);
    let series = snapshot
        .patch_series_for_file(asset.patch_series.as_ref().unwrap())
        .unwrap();
    assert!(series.checks_file.is_some());
    assert_eq!(
        series.upstream_url.as_deref(),
        Some("https://example.org/tasks")
    );
    assert_eq!(series.upstream_pin.as_deref(), Some("v2"));
    let patch = &series.patches[0];
    assert_eq!(patch.requires, ["patch:base"]);
    assert!(patch.readme_file.is_some());
    assert_eq!(patch.patch_files.len(), 1);
    assert_eq!(patch.behavior_checks, ["sorted"]);
    assert_eq!(
        snapshot.add_on_contract("ordered").unwrap().providers,
        ["skill:sort"]
    );
    assert_eq!(
        snapshot.add_on_interaction("combine").unwrap().contract_ids,
        ["ordered"]
    );
    assert_eq!(snapshot.skill_coverage[0].ignored[0].path, "old");
    let covering = snapshot.skill_coverage[0].file.as_ref().unwrap();
    let covering = snapshot.document(covering).unwrap();
    assert_eq!(covering.kind, DocumentKind::SkillCoverage);
    assert_eq!(snapshot.skill_coverage[0].tracked[0].loadout, "tools");
    assert_eq!(snapshot.workflows.len(), 1);
    let flow = &snapshot.workflows[0];
    assert_eq!(flow.title, "Order items");
    assert_eq!(flow.steps.len(), 2);
    assert_eq!(flow.steps[0].skill.as_ref(), Some(&overlay.target));
    assert_eq!(flow.steps[0].next, ["show"]);
    assert_eq!(flow.steps[1].symbol, "show");
    assert_eq!(flow.triggers, ["sort these"]);
    assert_eq!(flow.edges[1].label.as_deref(), Some("retry"));
    assert!(
        snapshot
            .files
            .iter()
            .all(|file| !file.id.as_str().ends_with("stage.ts"))
    );
    assert_eq!(reanalyze(&snapshot), snapshot);
}
