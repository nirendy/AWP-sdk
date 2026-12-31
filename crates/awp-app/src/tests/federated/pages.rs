use super::*;
use crate::views::Item;
use awp_ui::{tr, tr_relations, tr_views};
use std::collections::BTreeSet;

const GRAPH: [&str; 2] = [
    r#"const·finish:·Stage·=·{directory:'02-end/show',name:'Show'};"#,
    r#"export·const·flow·=·{name:"Order",nodes:([{directory:"01-begin/sort",name:"Sort",entry:true},·finish]).map(node·=>·stage("basic",node)),edges:[edge("sort","show","optional","ready")]};"#,
];
const PATCHES: &str = "catalog/loadouts/tools/patches";

fn press() -> (Scratch, Stage) {
    let scratch = Scratch::new();
    let root = &scratch.0;
    let origin = root.join("origin");
    write(&origin.join("fold/SKILL.md"), &skill("fold"));
    git(&origin, &["init", "-b", "main"]);
    identify(&origin);
    git(&origin, &["add", "."]);
    git(&origin, &["commit", "-m", "First"]);
    let pin = git_text(&origin, &["rev-parse", "HEAD"]);
    let url = ["file://", origin.to_str().unwrap()].concat();
    let shop = root.join("shop");
    let change =
        "--- a/fold/SKILL.md\n+++ b/fold/SKILL.md\n@@ -4,2 +4,2 @@\n ---\n-Headings\n+Creases\n";
    let assets = r#"{"assets":[{"id":"skill/fold","kind":"skill","name":"Fold","status":"active","source":{"type":"repository","url":"URL","path":"fold","revision":"PIN","patches":"PATCHES/index.json"}},
        {"id":"skill/cut","kind":"skill","name":"Cut","status":"active","source":{"type":"repository","url":"https://example.org/paper/cuts.git","path":"cut","revision":"v1"}}]}"#;
    let assets = assets
        .replace("skill/", "skill:")
        .replace("URL", &url)
        .replace("PIN", pin.trim());
    let workflow = "group:·Paper\nworkflows:\n-·id:·trim\n··title:·Trim\n··steps:·[cut]\n";
    for (path, text) in [
        ("catalog/catalog.json", assets.replace("PATCHES", PATCHES)),
        (
            "catalog/loadouts/tools/.awp/loadout.json",
            r#"{"loadout":{"members":[{"ref":"skill/fold"}]}}"#.replace("l/", "l:"),
        ),
        (
            "catalog/loadouts/tools/patches/index.json",
            r#"{"id":"folds","productId":"folds","artifact":"skill","patches":[{"id":"crease"}]}"#
                .into(),
        ),
        (
            "catalog/loadouts/tools/patches/crease/README.md",
            "Why".into(),
        ),
        (
            "catalog/loadouts/tools/patches/crease/change.patch",
            change.into(),
        ),
        (
            "catalog/loadouts/tools/patches/checks.json",
            r#"{"checks":{}}"#.into(),
        ),
        ("catalog/loadouts/tools/skills/sew/SKILL.md", skill("sew")),
        ("catalog/policy.json", r#"{"profiles":[]}"#.into()),
        (
            "catalog/add-on-contracts/size.json",
            r#"{"contracts":[]}"#.into(),
        ),
        (
            "catalog/add-on-interactions.json",
            r#"{"interactions":[]}"#.into(),
        ),
        (
            "catalog/skill-coverage.json",
            r#"{"tracked":[],"ignored":[]}"#.into(),
        ),
        ("shared/budgets.yaml", spaced("file.txt:·3\n")),
        ("standing/tone.md", "Calm\n".into()),
        ("graphs/run.ts", spaced(&GRAPH.join("\n"))),
        ("rubrics/quality.yaml", spaced("criteria:\n-·id:·spine\n")),
        ("names/paper.yaml", spaced(workflow)),
        (
            "workflows/order.md",
            spaced("#·Order\n\n##·Steps\n\n1.·Ask\n"),
        ),
        (
            "entities/album.md",
            spaced("---\ntitle:·Album\n---\nText\n"),
        ),
        ("projects/album/overview.md", spaced("#·Album\n")),
        ("projects/album/specs/cover.md", spaced("#·Cover\n")),
        ("projects/album/retired-skills.yaml", spaced("skills:·{}\n")),
        (
            "projects/album/decisions/thread.md",
            spaced("---\nnode_id:·thread\nstatus:·accepted\n---\n#·Thread\n"),
        ),
        (
            "projects/album/decisions/thread.spec.md",
            spaced("#·Thread·spec\n"),
        ),
        ("advisers/ann/profile.yaml", spaced("name:·Ann\n")),
        ("advisers/ann/SOUL.md", spaced("#·Calm\n")),
    ] {
        write(&shop.join(path), &text);
    }
    let manifest = r#"{"version":1,"name":"Shop","cache_dir":"cache","sources":[
        {"kind":"local","id":"shop","label":"Shop","path":"shop",
         "layout":{"global_tenets_dirs":["shared"],"standing_dirs":["standing"],
                   "global_workflows_dirs":["workflows"],"workflows_graph_dirs":["graphs"],"rubric_paths":["rubrics"],
                   "project_entities_dir":"entities","projects_dir":"projects",
                   "advisers_dir":"advisers","marketplace_root":"."}}]}"#;
    let path = root.join("sources.yaml");
    write(&path, manifest);
    let mut stage = Stage::open(path, None);
    stage.settle();
    (scratch, stage)
}

fn git_text(directory: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    let result = command.args(args).current_dir(directory).output().unwrap();
    String::from_utf8(result.stdout).unwrap()
}

fn await_text(stage: &mut Stage, text: &str) {
    for _ in 0..500 {
        if stage.shows(text) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let shown = stage.painted(Vec::new());
    panic!("{text}{shown:?}");
}

#[test]
fn a_patch_page_fetches_its_base_behind_the_window() {
    let (scratch, mut stage) = press();
    let patch = [PATCHES, "crease/change.patch"].join("/");
    stage.act(Action::Ui(UiEvent::OpenDocument(FileId::new(&patch))));
    await_text(&mut stage, tr_views!(next_change));
    assert!(stage.shows("Headings") && stage.shows("Creases"));
    assert!(stage.shows("description"));
    let bases = &session(&mut stage.app.studio).panes.upstream;
    assert_eq!(bases.upstream_bases.len(), 1);
    assert!(bases.upstream_errors.is_empty());
    assert!(scratch.0.join("cache").is_dir());
}

#[test]
fn a_lost_upstream_reports_itself_and_a_retry_recovers() {
    let (scratch, mut stage) = press();
    let (here, away) = (scratch.0.join("origin"), scratch.0.join("away"));
    fs::rename(&here, &away).unwrap();
    let fold = session(&mut stage.app.studio).snapshot.overlays.iter();
    let fold = fold.clone().find(|item| item.symbol == "fold").unwrap();
    let fold = fold.id.clone();
    select(&mut stage.app.studio, fold);
    stage.app.studio.tab = CenterTab::Visual;
    await_text(&mut stage, tr_views!(retry));
    assert!(stage.shows("+Creases"));
    fs::rename(&away, &here).unwrap();
    stage.press_text(tr_views!(retry));
    await_text(&mut stage, tr_views!(next_change));
}

#[test]
fn every_document_kind_opens_on_a_page_without_raw_text() {
    let (_scratch, mut stage) = press();
    let documents = session(&mut stage.app.studio).snapshot.documents.clone();
    let kinds: BTreeSet<_> = documents
        .iter()
        .map(|item| format!("{:?}", item.kind))
        .collect();
    assert_eq!(kinds.len(), 21, "{kinds:?}");
    for document in documents {
        stage.act(Action::Ui(UiEvent::OpenDocument(document.id.clone())));
        stage.app.studio.tab = CenterTab::Visual;
        stage.frame(Vec::new());
        let texts = stage.painted(Vec::new());
        let center = texts.iter().filter(|(_, place)| place.left() > 290.0);
        let center: Vec<_> = center.map(|(text, _)| text.as_str()).collect();
        let is_shown = center.contains(&tr_remote!(open_source));
        let is_empty = center.contains(&tr!(preview_empty));
        assert!(is_shown && !is_empty, "{document:?}{center:?}");
        let raw = center.iter().find(|text| {
            let text = text.trim_start();
            text.starts_with("{\"") || text.starts_with("---\n")
        });
        assert_eq!(raw, None, "{document:?}");
    }
}

#[test]
fn each_scope_opens_its_own_page() {
    let (_scratch, mut stage) = press();
    let snapshot = &session(&mut stage.app.studio).snapshot;
    let owned = [
        (snapshot.projects[0].scope.clone(), Section::Projects),
        (snapshot.advisers[0].scope.clone(), Section::Advisers),
        (
            Scope::Loadout(snapshot.loadouts[0].id.clone()),
            Section::Loadouts,
        ),
    ];
    for (scope, section) in owned {
        let studio = &mut stage.app.studio;
        studio.tab = CenterTab::Source;
        studio.section = Section::Guards;
        studio.apply(UiEvent::OpenScope(scope.clone()));
        assert_eq!((studio.section, studio.tab), (section, CenterTab::Group));
        assert_eq!(session(studio).open_scope(), Some(scope));
        stage.frame(Vec::new());
    }
    let studio = &mut stage.app.studio;
    studio.apply(UiEvent::OpenScope(Scope::Global));
    assert_eq!(studio.section, Section::Global);
    assert!(session(studio).selected().is_none());
}

#[test]
fn a_section_always_leads_to_its_overview() {
    let (_scratch, mut stage) = press();
    for section in Section::all() {
        let id = session(&mut stage.app.studio).snapshot.loadouts[0]
            .id
            .clone();
        select(&mut stage.app.studio, id);
        let studio = &mut stage.app.studio;
        studio.tab = CenterTab::Compiled;
        studio.open_section(section);
        let first = match section.group() {
            Some(_) => CenterTab::Group,
            None => CenterTab::Visual,
        };
        assert_eq!((studio.section, studio.tab), (section, first));
        assert!(session(studio).selected().is_none());
    }
}

#[test]
fn a_patched_skill_leads_from_its_delivery_to_the_patch() {
    let (scratch, mut stage) = press();
    stage.size = Vec2::new(1440.0, 900.0);
    let member = r#"{"loadout":{"members":[{"ref":"skill/fold","kind":"addOn"}]}}"#;
    let file = "shop/catalog/loadouts/tools/.awp/loadout.json";
    write(&scratch.0.join(file), &member.replace("l/", "l:"));
    stage.act(Action::Refresh);
    stage.settle();
    let snapshot = &session(&mut stage.app.studio).snapshot;
    let mut loadouts = snapshot.loadouts.iter();
    let tools = loadouts.find(|item| item.symbol == "tools").unwrap();
    let tools = tools.id.clone();
    stage.act(Action::Ui(UiEvent::Select(tools.into())));
    stage.act(Action::Tab(CenterTab::Effective));
    stage.press_text(tr_relations!(skill_patch));
    let open = session(&mut stage.app.studio);
    let Some(AnyEntityId::Overlay(id)) = open.selected() else {
        panic!("{:?}", open.selected());
    };
    assert!(id.as_str().ends_with("fold"));
    stage.act(Action::Tab(CenterTab::Visual));
    await_text(&mut stage, "Creases");
}

#[test]
fn externals_and_patches_sit_in_folders() {
    let (_scratch, mut stage) = press();
    let snapshot = &session(&mut stage.app.studio).snapshot;
    let (folders, filter) = (BTreeMap::new(), Filter::default());
    let groups = views::groups(snapshot, (Section::Overlays, &filter), closed(&folders));
    let items = || groups.iter().flat_map(|(_, items)| items);
    let titles: Vec<_> = items()
        .filter_map(|item| match item {
            Item::Folder(folder) => Some((folder.title.as_str(), folder.count)),
            _ => None,
        })
        .collect();
    assert!(titles.contains(&("paper/cuts", 1)), "{titles:?}");
    assert!(
        titles
            .iter()
            .any(|(title, count)| title.contains("folds") && *count == 4)
    );
    let loose = items().any(|item| matches!(item, Item::Symbol(_)));
    assert!(!loose);
}

#[test]
fn an_overview_is_never_hidden_behind_the_compiled_half() {
    let (_scratch, mut stage) = press();
    let snapshot = &session(&mut stage.app.studio).snapshot;
    let project = snapshot.projects[0].scope.clone();
    let skill = snapshot.skills[0].id.clone();
    let studio = &mut stage.app.studio;
    let split = |studio: &mut Studio| {
        select(studio, skill.clone());
        studio.tab = CenterTab::Split;
        studio.split_compiled = true;
    };
    split(studio);
    studio.open_section(Section::Projects);
    assert_eq!(
        (studio.tab, studio.split_compiled),
        (CenterTab::Split, false)
    );
    for scope in [project, Scope::Global, Scope::Workspace] {
        split(studio);
        studio.apply(UiEvent::OpenScope(scope));
        assert!(!studio.split_compiled);
    }
}

#[test]
fn opening_global_keeps_the_chosen_view() {
    let (_scratch, mut stage) = press();
    let project = session(&mut stage.app.studio).snapshot.projects[0]
        .scope
        .clone();
    for (before, after) in [
        (CenterTab::Compiled, CenterTab::Group),
        (CenterTab::Source, CenterTab::Group),
        (CenterTab::Split, CenterTab::Split),
    ] {
        let view = Filter::owned_by(project.clone(), &session(&mut stage.app.studio).snapshot);
        let studio = &mut stage.app.studio;
        studio.filter = view.clone();
        studio.tab = before;
        studio.apply(UiEvent::OpenScope(Scope::Global));
        assert_eq!(studio.filter, view);
        assert_eq!((studio.section, studio.tab), (Section::Global, after));
        assert!(session(studio).selected().is_none());
    }
}

#[test]
fn a_branch_pin_follows_its_upstream_and_survives_its_loss() {
    let (scratch, mut stage) = press();
    let origin = scratch.0.join("origin");
    let url = ["file://", origin.to_str().unwrap()].concat();
    let pinned = (url.clone(), "main".to_owned());
    let path = "fold/SKILL.md".to_owned();
    let fetch = |stage: &mut Stage| {
        let bases = &mut session(&mut stage.app.studio).panes.upstream;
        *bases = Default::default();
        bases.wanted = [(pinned.clone(), [path.clone()].into())].into();
        stage.frame(Vec::new());
        stage.wait("upstream", |studio| {
            let bases = &studio.session.as_ref().unwrap().panes.upstream;
            !bases.upstream_bases.is_empty() || !bases.upstream_errors.is_empty()
        });
        let bases = &session(&mut stage.app.studio).panes.upstream;
        assert!(bases.upstream_errors.is_empty(), "{bases:?}");
        bases.upstream_bases.values().next().unwrap().clone()
    };
    assert!(fetch(&mut stage).contains("Headings"));
    write(&origin.join("fold/SKILL.md"), "Moved\n");
    git(&origin, &["commit", "-am", "Second"]);
    assert_eq!(fetch(&mut stage), "Moved\n");
    fs::rename(&origin, scratch.0.join("away")).unwrap();
    assert_eq!(fetch(&mut stage), "Moved\n");
}

#[test]
fn equal_repository_names_on_two_hosts_keep_separate_folders() {
    let (_scratch, mut stage) = press();
    let snapshot = &mut session(&mut stage.app.studio).snapshot;
    let mut twin = snapshot.overlays.iter().find(|item| item.symbol == "cut");
    let mut twin = twin.take().unwrap().clone();
    twin.id = OverlayId::canonical(&twin.module, "slice");
    twin.upstream = "https://example.net/paper/cuts".into();
    let mut symbol = snapshot.symbols.iter();
    let symbol = symbol.find(|item| item.symbol == "cut" && item.kind == SymbolKind::Overlay);
    let mut symbol = symbol.unwrap().clone();
    symbol.id = twin.id.clone().into();
    symbol.symbol = "slice".into();
    snapshot.overlays.push(twin);
    snapshot.symbols.push(symbol);
    let (folders, filter) = (BTreeMap::new(), Filter::default());
    let groups = views::groups(snapshot, (Section::Overlays, &filter), closed(&folders));
    let folders: Vec<_> = groups
        .iter()
        .flat_map(|(_, items)| items)
        .filter_map(|item| match item {
            Item::Folder(folder) if folder.title.starts_with("paper/cuts") => {
                Some((folder.title.as_str(), folder.count))
            }
            _ => None,
        })
        .collect();
    let titles = ["example.net", "example.org"].map(|host| ["paper/cuts", host].join(" · "));
    assert_eq!(folders, [(titles[0].as_str(), 1), (titles[1].as_str(), 1)]);
}

#[test]
fn a_runtime_patch_is_listed_as_a_software_patch_and_not_with_the_skill_patches() {
    let (_scratch, mut stage) = press();
    let snapshot = &mut session(&mut stage.app.studio).snapshot;
    let titles = |snapshot: &WorkspaceSnapshot| -> Vec<String> {
        let (filter, folders) = (Filter::default(), Default::default());
        let groups = views::groups(snapshot, (Section::Overlays, &filter), closed(&folders));
        let filled = groups.into_iter().filter(|(_, items)| !items.is_empty());
        filled.map(|(title, _)| title).collect()
    };
    let skills = tr_views!(patch_series).to_owned();
    let software = tr_relations!(software_patches).to_owned();
    let before = titles(snapshot);
    assert!(before.contains(&skills) && !before.contains(&software));
    snapshot.patch_series[0].artifact = "runtime".into();
    let after = titles(snapshot);
    assert!(after.contains(&software) && !after.contains(&skills));
}

#[test]
fn typing_in_patch_source_edits_the_target_and_leaves_a_git_applicable_diff() {
    let (scratch, mut stage) = press();
    let patch = [PATCHES, "crease/change.patch"].join("/");
    stage.app.studio.tab = CenterTab::Source;
    stage.show(&patch);
    await_text(&mut stage, "description: fold pages.");
    stage.click(Pos2::new(600.0, 220.0));
    stage.frame(vec![Event::Text("zebra".into())]);
    let origin = scratch.0.join("origin");
    write(&origin.join("change.patch"), stage.content(&patch));
    git(&origin, &["apply", "change.patch"]);
    let edited = fs::read_to_string(origin.join("fold/SKILL.md")).unwrap();
    assert!(edited.contains("zebra"));
    assert_eq!(
        edited.replace("zebra", ""),
        skill("fold").replace("Headings", "Creases")
    );
}
