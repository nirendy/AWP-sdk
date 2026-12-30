use super::*;
use crate::views::{Folder, Item};
use awp_ui::{ImportAction, tr, tr_views};

const CATALOG: &str = "catalog/catalog.json";
const TOOLS: &str = "catalog/loadouts/tools/.awp/loadout.json";

fn shop() -> (Scratch, Stage) {
    let scratch = Scratch::new();
    let root = scratch.0.join("shop");
    for (slug, title) in [("bakery", "Corner·Bakery"), ("bindery", "Paper·Bindery")] {
        let entity = "---\ntitle:·TITLE\nstatus:·active\n---\n";
        let entity = spaced(entity).replace("TITLE", &spaced(title));
        write(&root.join("entities").join([slug, ".md"].concat()), &entity);
        let home = root.join("projects").join(slug);
        let tenets = "tenets:\n··vision:1-goal:\n····text:·SLUG-goal\n··principle:1-keep:\n····text:·SLUG-keep\n";
        write(
            &home.join("tenets.yaml"),
            &spaced(tenets).replace("SLUG", slug),
        );
        for (area, node) in [("tools", "press"), ("space", "shelf")] {
            let decision = "---\nnode_id:·NODE\narea:·AREA\nstatus:·accepted\ntenets:·{serves:·[principle:1-keep]}\n---\n#·Use·a·NODE\n";
            let decision = spaced(decision).replace("NODE", node).replace("AREA", area);
            write(
                &home.join("decisions").join([node, ".md"].concat()),
                &decision,
            );
        }
        let glossary = "terms:\n-·term:·SLUG-Sheet\n··definition:·One·sheet.\n··avoid:·[page]\n";
        write(
            &home.join("glossary.yaml"),
            &spaced(glossary).replace("SLUG", slug),
        );
    }
    let shared = "tenets:\n··premise:1-fade:\n····text:·Paper·fades.\n";
    write(&root.join("shared/tenets.yaml"), &spaced(shared));
    write(&root.join(CATALOG), "{\"assets\":[]}\n");
    write(&root.join(TOOLS), "{\"loadout\":{\"members\":[]}}\n");
    let manifest = r#"{"version":1,"name":"Shop","cache_dir":"cache","sources":[
        {"kind":"local","id":"shop","label":"Shop","path":"shop",
         "layout":{"global_tenets_dirs":["shared"],"project_entities_dir":"entities",
                   "projects_dir":"projects","marketplace_root":"."}}]}"#;
    let path = scratch.0.join("sources.yaml");
    write(&path, manifest);
    let mut stage = Stage::open(path, None);
    stage.settle();
    (scratch, stage)
}

impl Stage {
    fn press_chip(&mut self, label: &str, is_removal: bool) {
        self.frame(Vec::new());
        let texts = self.painted(Vec::new());
        let chip = texts.iter().find(|(shown, _)| shown == label).unwrap().1;
        let crosses = texts.iter().filter(|(shown, place)| {
            shown == "×" && place.left() > chip.right() && chip.y_range().contains(place.center().y)
        });
        let cross = crosses.min_by(|a, b| a.1.left().total_cmp(&b.1.left()));
        let place = if is_removal { cross.unwrap().1 } else { chip };
        self.click(place.center());
    }
}

fn project(stage: &Stage, slug: &str) -> Scope {
    let snapshot = &stage.app.studio.session.as_ref().unwrap().snapshot;
    let found = snapshot.projects.iter().find(|item| item.slug == slug);
    found.unwrap().scope.clone()
}

fn row(item: &Item<'_>) -> (String, u8) {
    match item {
        Item::Symbol(symbol) => (symbol.label().to_owned(), 0),
        Item::Document(document) => (document.title.clone(), 0),
        Item::Folder(Folder {
            title,
            count,
            depth,
            ..
        }) => ([title.as_str(), &count.to_string()].join(":"), *depth),
        Item::Member(symbol, depth) => (symbol.label().to_owned(), *depth),
        Item::Page(document, depth) => (document.id.to_string(), *depth),
    }
}

#[test]
fn an_open_project_shows_its_title_and_nested_folders() {
    let (_scratch, stage) = shop();
    let open = project(&stage, "bindery");
    let snapshot = &stage.app.studio.session.as_ref().unwrap().snapshot;
    let mut decisions = snapshot.decisions.iter();
    let decision = decisions
        .find(|item| item.symbol == "press" && item.span.file.as_str().contains("bindery"));
    let decision = decision.unwrap().id.as_str();
    let mut folders = BTreeMap::new();
    let filter = Filter::default();
    let rows = |folders: &BTreeMap<String, bool>, active| -> Vec<(String, u8)> {
        let expansion = views::Expansion {
            open: Some(&open),
            folders,
            active,
        };
        let groups = views::groups(snapshot, (Section::Projects, &filter), expansion);
        groups
            .iter()
            .flat_map(|(_, items)| items.iter().map(row))
            .collect()
    };
    let shown = rows(&folders, None);
    let find = |rows: &[(String, u8)], name: &str| {
        let name = spaced(name);
        rows.iter().position(|(shown, _)| *shown == name)
    };
    assert_eq!(shown[0], (spaced("Corner·Bakery"), 0));
    let owner = find(&shown, "Paper·Bindery").unwrap();
    let decisions = [tr_views!(decisions), "2"].join(":");
    let tenets = [tr!(tenets), "2"].join(":");
    let order = [
        "Paper·Bindery",
        &decisions,
        "space:1",
        "Use·a·shelf",
        "tools:1",
        "Use·a·press",
        &tenets,
    ];
    let order: Vec<_> = order
        .iter()
        .map(|name| find(&shown, name).unwrap())
        .collect();
    assert_eq!(order[0], owner);
    assert!(order.is_sorted(), "{shown:?}");
    let depths: Vec<_> = order.iter().map(|index| shown[*index].1).collect();
    assert_eq!(depths, [0, 1, 2, 3, 2, 3, 1]);

    let expansion = views::Expansion {
        open: Some(&open),
        folders: &folders,
        active: None,
    };
    let groups = views::groups(snapshot, (Section::Projects, &filter), expansion);
    let keys = groups.iter().flat_map(|(_, items)| items);
    let keys: Vec<_> = keys
        .filter_map(|item| match item {
            Item::Folder(folder) => Some(folder.key.clone()),
            _ => None,
        })
        .collect();
    folders.extend(keys.into_iter().map(|key| (key, false)));
    let shut = rows(&folders, None);
    assert!(find(&shut, &decisions).is_some() && find(&shut, "tools:1").is_none());
    let active = rows(&folders, Some(decision));
    assert_eq!(active, shut);
    let expansion = views::Expansion {
        open: Some(&open),
        folders: &folders,
        active: Some(decision),
    };
    let groups = views::groups(snapshot, (Section::Projects, &filter), expansion);
    let mut items = groups.iter().flat_map(|(_, items)| items);
    assert!(items.any(|item| matches!(item, Item::Folder(folder) if !folder.is_open && folder.has_active && folder.title == tr_views!(decisions))));
}

#[test]
fn a_filter_for_two_projects_reaches_every_view() {
    let (_scratch, mut stage) = shop();
    let [bakery, bindery] = ["bakery", "bindery"].map(|slug| project(&stage, slug));
    let mut filter = Filter::only(bakery.clone());
    assert!(filter.holds(&bakery) && !filter.holds(&bindery));
    assert!(!filter.holds(&Scope::Global));
    stage.app.studio.section = Section::Glossary;
    stage.act(Action::Filter(filter.clone()));
    assert!(stage.shows("bakery-Sheet") && !stage.shows("bindery-Sheet"));

    filter.toggle(&bindery);
    stage.act(Action::Filter(filter.clone()));
    assert!(stage.shows("bakery-Sheet") && stage.shows("bindery-Sheet"));
    stage.app.studio.section = Section::Tenets;
    assert!(stage.shows("bindery-goal") && !stage.shows(&spaced("Paper·fades.")));
    filter.with_global = true;
    stage.act(Action::Filter(filter.clone()));
    assert!(stage.shows(&spaced("Paper·fades.")));

    let snapshot = &session(&mut stage.app.studio).snapshot;
    let chip = awp_ui::labels::scope(&bindery, Some(snapshot));
    stage.press_chip(&chip, false);
    assert_eq!(stage.app.studio.section, Section::Projects);
    let opened = session(&mut stage.app.studio).open_scope();
    assert_eq!(opened, Some(bindery.clone()));
    assert_eq!(stage.app.studio.filter, filter);
    stage.press_chip(&chip, true);
    let held = stage.app.studio.filter.clone();
    assert_eq!(held.picked, [bakery.clone()].into());
    filter.toggle(&bindery);
    filter.toggle(&bakery);
    assert_eq!(filter, Filter::default());
    assert!(filter.holds(&bindery));
}

#[test]
fn clearing_a_filter_restores_hidden_items_and_their_problems() {
    let (_scratch, mut stage) = shop();
    stage.app.studio.section = Section::Glossary;
    stage.act(Action::Filter(ScopeFilter::Advisers.into()));
    assert!(stage.shows(tr_views!(hidden_by_filter)));
    let count = session(&mut stage.app.studio).snapshot.stats.warning_count;
    let hidden = format!(tr_views!(filtered_count_fmt), filtered = 0, total = count);
    let warnings = |count| format!(tr!(warnings_fmt), count = count);
    let problems = |count| format!("{} · {count}", tr!(dock_problems));
    assert!(stage.shows(&warnings(hidden)) && stage.shows(&problems(0)));
    stage.press_text(tr_views!(clear_filter));
    assert!(stage.shows("bakery-Sheet"));
    assert!(
        count > 0 && stage.shows(&warnings(count.to_string())) && stage.shows(&problems(count))
    );
}

#[test]
fn the_top_bar_picks_a_project_by_its_title() {
    let (_scratch, mut stage) = shop();
    stage.press_text(tr_views!(pick_scopes));
    stage.app.studio.picker = "bind".to_owned();
    stage.press_text(&spaced("Paper·Bindery"));
    let bindery = project(&stage, "bindery");
    assert_eq!(stage.app.studio.filter, Filter::only(bindery));
}

#[test]
fn an_import_waits_as_unsaved_text_until_the_preview_is_confirmed() {
    let (scratch, mut stage) = shop();
    let on_disk = || [CATALOG, TOOLS].map(|file| scratch.read(&["shop", file].join("/")));
    let before = on_disk();
    stage.act(Action::Ui(UiEvent::BeginImport));
    assert!(stage.shows(tr_views!(import_incomplete)));
    let draft = &mut stage.app.studio.import.draft;
    draft.name = spaced("Fold·Paper");
    draft.repo_url = "https://example.org/skills".to_owned();
    draft.revision = "v3".to_owned();
    draft.path = "../fold".to_owned();
    draft.description = "Folds".to_owned();
    draft.reason = "Sheets".to_owned();
    draft.loadout = Some("tools".to_owned());
    stage.act(Action::Import(ImportAction::Stage));
    assert!(stage.app.studio.import.open);
    assert!(stage.app.studio.import.problem.is_some());
    assert!(stage.dirty().is_empty());

    stage.app.studio.import.draft.path = "skills/fold".to_owned();
    stage.press_text(tr_views!(import_preview));
    assert!(!stage.app.studio.import.open);
    assert_eq!(stage.dirty(), ids(&[CATALOG, TOOLS]));
    stage.settle();
    assert_eq!(stage.previews().len(), 1);
    assert_eq!(on_disk(), before);
    let snapshot = &session(&mut stage.app.studio).snapshot;
    assert!(
        snapshot
            .catalog_add_on(&["skill", "fold-paper"].join(":"))
            .is_some()
    );
}

#[test]
fn equal_terms_of_two_projects_count_only_their_own_hits() {
    let (scratch, _) = federation();
    let glossary = spaced("terms:\n-·term:·Bed\n··definition:·Box\n··avoid:·[planter]\n");
    for (project, text) in [("alpha", "planter·planter"), ("beta", "nothing")] {
        let root = scratch.0.join("space/projects").join(project);
        write(&root.join("glossary.yaml"), &glossary);
        let tenets = spaced("tenets:\n··principle:1-sow:\n····text:·TEXT\n");
        write(
            &root.join("tenets.yaml"),
            &tenets.replace("TEXT", &spaced(text)),
        );
    }
    let mut stage = Stage::open(scratch.0.join("sources.yaml"), None);
    stage.settle();
    let snapshot = &session(&mut stage.app.studio).snapshot;
    let found = avoid_hits(snapshot);
    let mut hits: Vec<_> = snapshot
        .terms
        .iter()
        .filter(|term| term.label == "Bed")
        .map(|term| found.get(&term.id).map_or(0, Vec::len))
        .collect();
    hits.sort_unstable();
    assert_eq!(hits, [0, 2]);
}

#[test]
fn items_of_many_owners_sit_in_one_folder_for_each_owner() {
    let (_scratch, mut stage) = shop();
    let bindery = project(&stage, "bindery");
    let snapshot = &session(&mut stage.app.studio).snapshot;
    let folders = BTreeMap::new();
    let shown = |filter: &Filter| -> Vec<(String, u8)> {
        let groups = views::groups(snapshot, (Section::Decisions, filter), closed(&folders));
        let items = groups.iter().flat_map(|(_, items)| items);
        items.map(row).collect()
    };
    let all = shown(&Filter::default());
    let owner = awp_ui::labels::scope(&bindery, Some(snapshot));
    let folder = ([owner.as_str(), "1"].join(":"), 0);
    assert_eq!(all.iter().filter(|row| **row == folder).count(), 2);
    assert!(all.contains(&(spaced("Use·a·press"), 1)));
    let one = shown(&Filter::only(bindery));
    assert_eq!(
        one,
        ["shelf", "press"].map(|name| (spaced(&["Use·a·", name].concat()), 0))
    );
}

#[test]
fn another_section_replaces_the_open_item_only_in_the_visual_tab() {
    let (_scratch, mut stage) = shop();
    let press = session(&mut stage.app.studio).snapshot.decisions[0]
        .id
        .clone();
    let glossary = Pos2::new(24.0, 422.0);
    for (tab, stays) in [(CenterTab::Source, true), (CenterTab::Visual, false)] {
        select(&mut stage.app.studio, press.clone());
        stage.app.studio.tab = tab;
        stage.frame(Vec::new());
        stage.click(glossary);
        assert_eq!(stage.app.studio.section, Section::Glossary);
        let selected = session(&mut stage.app.studio).selected();
        assert_eq!(selected.is_some(), stays);
    }
}

#[test]
fn following_links_adds_scopes_without_losing_selected_projects() {
    let (_scratch, mut stage) = shop();
    let bakery = project(&stage, "bakery");
    let bindery = project(&stage, "bindery");
    let studio = &mut stage.app.studio;
    studio.filter = Filter::only(bakery.clone());
    let snapshot = &session(studio).snapshot;
    let document = snapshot
        .project(&ProjectId::canonical(&ModuleId::new("shop"), "bindery"))
        .unwrap()
        .entity_file
        .clone()
        .unwrap();
    let premise = snapshot.premises[0].id.clone();
    let loadout = snapshot.loadouts[0].id.clone();
    studio.apply(UiEvent::OpenDocument(document));
    select(studio, premise);
    assert_eq!(studio.filter.picked, [bakery, bindery].into());
    assert!(studio.filter.with_global);
    select(studio, loadout.clone());
    assert_eq!(studio.filter.picked.len(), 3);
    assert!(studio.filter.holds(&Scope::Loadout(loadout)));
    assert!(studio.filter.with_global);
}

#[test]
fn the_budget_button_reopens_its_document_after_a_source_jump() {
    let (scratch, _) = shop();
    let file = "projects/bakery/budgets.yaml";
    write(&scratch.0.join("shop").join(file), &spaced("file.txt:·3\n"));
    let mut stage = Stage::open(scratch.0.join("sources.yaml"), None);
    stage.settle();
    let studio = &mut stage.app.studio;
    studio.tab = CenterTab::Visual;
    studio.apply(UiEvent::OpenDocument(FileId::new(file)));
    let session = session(studio);
    session.reveal(&session.snapshot.premises[0].span.clone());
    assert_ne!(session.active_source().unwrap().id.as_str(), file);
    stage.press_text(tr_views!(open_budgets));
    let open = stage.app.studio.session.as_ref().unwrap();
    assert_eq!(open.active_source().unwrap().id.as_str(), file);
}

#[test]
fn an_import_that_would_duplicate_an_overlay_leaves_no_staged_edits() {
    let (scratch, _) = shop();
    let path = scratch.0.join("sources.yaml");
    let layout = scratch.read("sources.yaml").replace(
        "\"marketplace_root\"",
        "\"awp_roots\":[\".\"],\"marketplace_root\"",
    );
    write(&path, &layout);
    let existing = spaced(
        "module·shop\nskill·read·:·rule·{·trigger·\"read\"·}\noverlay·sort·{·upstream·\"url\"·pin·\"v1\"·path·\"sort\"·mode·as_is·compiles_to·read·}\n",
    );
    write(&scratch.0.join("shop/guide.awp"), &existing);
    let mut stage = Stage::open(path, None);
    stage.settle();
    let before = session(&mut stage.app.studio).snapshot.clone();
    assert_eq!(before.stats.error_count, 0, "{:?}", before.diagnostics);
    stage.act(Action::Ui(UiEvent::BeginImport));
    let draft = &mut stage.app.studio.import.draft;
    draft.name = "Sort".into();
    draft.repo_url = "https://example.org/skills".into();
    draft.revision = "v3".into();
    draft.path = ".".into();
    draft.description = "Sort".into();
    draft.reason = "Order".into();
    draft.loadout = Some("tools".into());
    stage.act(Action::Import(ImportAction::Stage));
    assert!(stage.app.studio.import.open);
    assert!(stage.app.studio.import.problem.is_some());
    assert!(stage.dirty().is_empty());
    assert_eq!(session(&mut stage.app.studio).snapshot, before);
}
