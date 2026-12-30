use super::journey::copied_example;
use super::*;
use crate::tabs::Page;
use awp_ui::TabAction;
use std::collections::BTreeSet;

impl Stage {
    fn tabs(&self) -> Vec<(String, bool)> {
        let labels = self.app.studio.tab_labels().into_iter();
        labels.map(|label| (label.title, label.is_kept)).collect()
    }

    fn wait_text(&mut self, text: &str) {
        for _ in 0..500 {
            if self.shows(text) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("{text}");
    }

    fn harnesses(&self) -> Vec<Option<String>> {
        let tabs = &self.app.studio.tabs;
        let ids = [Some(tabs.active), tabs.beside];
        let shown = ids.into_iter().flatten();
        let shown = shown.filter_map(|id| tabs.all.iter().find(|tab| tab.id == id));
        shown
            .filter_map(|tab| match &tab.page {
                Page::Target(NavigationTarget::DeliveryReceiver { harness, .. }) => {
                    Some(harness.clone())
                }
                _ => None,
            })
            .collect()
    }
}

#[test]
fn browsing_reuses_one_tab_and_an_edit_keeps_it() {
    let (_scratch, mut stage) = copied_example();
    stage.act(Action::Section(Section::Loadouts));
    stage.frame(Vec::new());
    let count = stage.tabs().len();
    stage.act(Action::Section(Section::Skills));
    stage.frame(Vec::new());
    assert_eq!(stage.tabs().len(), count);
    assert!(!stage.tabs().last().unwrap().1);

    stage.act(Action::Tab(CenterTab::Source));
    stage.show("global.md");
    stage.frame(Vec::new());
    assert!(!stage.app.studio.tabs.current().unwrap().is_kept);
    stage.click(Pos2::new(600.0, 250.0));
    stage.frame(vec![Event::Text("z".to_owned())]);
    stage.frame(Vec::new());
    assert_eq!(stage.dirty(), ids(&["global.md"]));
    assert!(stage.app.studio.tabs.current().unwrap().is_kept);
    let count = stage.tabs().len();
    stage.act(Action::Section(Section::Loadouts));
    stage.frame(Vec::new());
    assert_eq!(stage.tabs().len(), count + 1);
}

#[test]
fn a_closed_tab_returns_and_the_last_one_leaves_a_page() {
    let (_scratch, mut stage) = copied_example();
    stage.open_everyday();
    stage.act(Action::Keep);
    stage.act(Action::Section(Section::Loadouts));
    stage.frame(Vec::new());
    let before = stage.tabs();
    stage.act(Action::Tabs(TabAction::CloseActive));
    stage.frame(Vec::new());
    assert_eq!(stage.tabs().len(), before.len() - 1);
    stage.act(Action::Tabs(TabAction::Reopen));
    stage.frame(Vec::new());
    assert_eq!(stage.tabs().len(), before.len());
    for _ in 0..before.len() + 1 {
        stage.act(Action::Tabs(TabAction::CloseActive));
        stage.frame(Vec::new());
    }
    assert_eq!(stage.tabs().len(), 1);
}

#[test]
fn two_harnesses_of_one_receiver_stay_apart_side_by_side() {
    let (_scratch, mut stage) = copied_example();
    stage.size = Vec2::new(1440.0, 900.0);
    stage.open_everyday();
    stage.act(Action::CompareHarness(Some("b".to_owned())));
    stage.settle();
    let named = |id: &str| Some(id.to_owned());
    assert_eq!(stage.harnesses(), [named("a"), named("b")]);
    let row = stage.row();
    stage.act(Action::Focus(Pane::Workbench));
    stage.keys(&[Key::ArrowDown]);
    assert_ne!(stage.row(), row);
    let beside = stage.app.studio.tabs.beside.unwrap();
    stage.act(Action::Tabs(TabAction::Open(beside)));
    stage.settle();
    assert_eq!(stage.report().harness, named("b"));
    assert_eq!(stage.harnesses(), [named("b"), named("a")]);
}

#[test]
fn cells_of_a_half_width_delivery_table_never_cross() {
    let (_scratch, mut stage) = copied_example();
    stage.size = Vec2::new(1180.0, 800.0);
    stage.open_everyday();
    stage.act(Action::CompareHarness(Some("b".to_owned())));
    stage.settle();
    let texts = stage.painted(Vec::new());
    let rows = texts
        .iter()
        .filter(|(text, _)| text.starts_with("global.md"));
    let rows: BTreeSet<_> = rows.map(|(_, place)| place.center().y as i32).collect();
    let mut checked = 0;
    for row in rows {
        let mut cells: Vec<_> = texts
            .iter()
            .filter(|(text, place)| !text.is_empty() && (place.center().y as i32 - row).abs() < 3)
            .collect();
        cells.sort_by(|left, right| left.1.left().total_cmp(&right.1.left()));
        for pair in cells.windows(2) {
            assert!(pair[0].1.right() <= pair[1].1.left() + 1.0, "{pair:?}");
            checked += 1;
        }
    }
    assert!(checked > 4);
}

#[test]
fn a_search_result_opens_its_line_in_the_same_tab_strip() {
    let (_scratch, mut stage) = copied_example();
    stage.act(Action::Section(Section::Search));
    stage.frame(Vec::new());
    stage.frame(vec![Event::Text("exporter".to_owned())]);
    stage.wait("search", |studio| {
        let found = studio.background.search.latest();
        found.is_some_and(|found| found.total > 0)
    });
    stage.keys(&[Key::Enter]);
    stage.frame(vec![Event::Text("z".to_owned())]);
    stage.frame(Vec::new());
    let text = stage.content("rules/software-patches.yaml");
    assert!(text.lines().nth(4).unwrap().starts_with('z'), "{text}");
    let studio = &stage.app.studio;
    let is_search = |tab: &crate::tabs::Tab| tab.page == Page::Target(NavigationTarget::Search);
    assert!(studio.tabs.all.iter().any(is_search));
    assert!(!studio.tabs.current().is_some_and(is_search));
}

#[test]
fn a_restart_restores_the_tabs_and_never_replaces_a_damaged_file() {
    let (scratch, _) = copied_example();
    let root = scratch.0.join("delivery.yaml");
    let settings = scratch.0.join("config/settings.conf");
    let mut stage = Stage::open(root.clone(), Some(settings.clone()));
    stage.settle();
    stage.open_everyday();
    stage.act(Action::CompareHarness(Some("b".to_owned())));
    stage.settle();
    let project = stage.app.studio.session.as_ref().unwrap();
    let project = project.snapshot.projects[0].id.clone();
    let pin = awp_ui::Organize::Pin(project.clone(), true);
    stage.act(Action::Ui(UiEvent::Organize(pin)));
    let before = (stage.tabs(), stage.harnesses());
    eframe::App::on_exit(&mut stage.app);
    drop(stage);

    let mut stage = Stage::open(root.clone(), Some(settings.clone()));
    stage.settle();
    assert_eq!((stage.tabs(), stage.harnesses()), before);
    assert!(stage.app.studio.personal.pinned.contains(&project));
    drop(stage);

    let sessions = fs::read_dir(scratch.0.join("config/sessions")).unwrap();
    let file = sessions.map(|entry| entry.unwrap().path()).next().unwrap();
    fs::write(&file, "{").unwrap();
    let mut stage = Stage::open(root, Some(settings));
    stage.settle();
    assert!(matches!(
        stage.app.studio.notice,
        Some(Notice::SessionFailed(_))
    ));
    stage.open_everyday();
    eframe::App::on_exit(&mut stage.app);
    assert_eq!(fs::read_to_string(&file).unwrap(), "{");
}

#[test]
fn compile_writes_to_the_chosen_target_and_a_reset_restores_the_declared_one() {
    let (scratch, mut stage) = copied_example();
    let has = |name: &str| scratch.0.join("delivery/dist").join(name).exists();
    stage.act(Action::Output(Some("release".to_owned())));
    stage.act(Action::Compile);
    stage.settle();
    assert!(has("release") && !has("preview"));
    let reset = awp_ui::SettingsAction::Reset(awp_ui::Setting::OutputTarget);
    stage.act(Action::Settings(reset));
    stage.act(Action::Compile);
    stage.settle();
    assert!(has("preview"));
}

#[test]
fn the_projects_page_never_grows_wider_than_its_half_of_the_window() {
    let (_scratch, mut stage) = copied_example();
    stage.size = Vec2::new(1440.0, 900.0);
    stage.act(Action::Section(Section::Projects));
    stage.act(Action::Keep);
    stage.open_everyday();
    stage.act(Action::Tabs(TabAction::ToggleCompare));
    stage.settle();
    assert!(stage.app.studio.tabs.beside.is_some());
    let texts = stage.painted(Vec::new());
    let heading = texts
        .iter()
        .rfind(|(text, _)| text == awp_ui::tr_studio!(map));
    let left = heading.unwrap().1.left() - 60.0;
    let edge = stage.size.x - 318.0;
    let hint = awp_ui::tr_studio!(map_hint);
    let (_, place) = texts.iter().find(|(text, _)| text == hint).unwrap();
    assert!(place.left() > left && place.right() <= edge, "{place:?}");
}

#[test]
fn compile_refuses_a_workspace_file_that_changed_after_it_was_loaded() {
    let (scratch, mut stage) = copied_example();
    let manifest = scratch.0.join("delivery.yaml");
    let loaded = fs::read_to_string(&manifest).unwrap();
    let has = |name: &str| scratch.0.join("delivery/dist").join(name).exists();
    let moved = loaded.replace("dist/preview", "dist/other");
    fs::write(&manifest, &moved).unwrap();
    stage.act(Action::Section(Section::Sources));
    let inspected = |studio: &Studio| {
        let data = studio.background.sources.latest()?.as_ref().ok()?;
        Some((data.targets[0].path.clone(), data.text.clone()))
    };
    stage.wait("sources", |studio| inspected(studio).is_some());
    let shown = inspected(&stage.app.studio).unwrap();
    assert_eq!(shown, (PathBuf::from("dist/preview"), loaded));

    stage.act(Action::Compile);
    assert_eq!(stage.app.studio.notice, Some(Notice::CompileStale));
    assert!(!has("preview") && !has("other"));
    stage.press_text(awp_ui::tr_studio!(reload));
    stage.settle();
    stage.wait("reload", |studio| {
        inspected(studio).is_some_and(|(path, text)| path.ends_with("other") && text == moved)
    });
    stage.act(Action::Compile);
    assert!(has("other") && !has("preview"));

    fs::remove_file(&manifest).unwrap();
    stage.act(Action::Compile);
    assert_eq!(stage.app.studio.notice, Some(Notice::CompileStale));
}

#[test]
fn two_tabs_of_one_file_keep_their_own_cursor_and_scroll() {
    let (_scratch, mut stage) = copied_example();
    stage.size = Vec2::new(1440.0, 360.0);
    let symbol = |stage: &mut Stage, name: &str| {
        let symbols = &session(&mut stage.app.studio).snapshot.symbols;
        let found = symbols.iter().find(|symbol| symbol.symbol == name);
        found.unwrap().id.clone()
    };
    let open = |stage: &mut Stage, name: &str| {
        let id = symbol(stage, name);
        stage.act(Action::Ui(UiEvent::Select(id)));
        stage.act(Action::Tab(CenterTab::Source));
        stage.act(Action::Keep);
        stage.act(Action::Focus(Pane::Workbench));
        stage.frame(Vec::new());
        stage.frame(Vec::new());
        stage.app.studio.tabs.active
    };
    let write = |stage: &mut Stage, text: &str| {
        stage.keys(&[Key::End]);
        stage.frame(vec![Event::Text(text.to_owned())]);
        stage.frame(Vec::new());
    };
    let first = open(&mut stage, "ReviewDraft");
    write(&mut stage, " ");
    let second = open(&mut stage, "NotesDesk");
    write(&mut stage, " ");
    assert_ne!(first, second);
    stage.act(Action::Tabs(TabAction::Compare(first)));
    let tops = |stage: &mut Stage| {
        stage.frame(Vec::new());
        let texts = stage.painted(Vec::new()).into_iter();
        let editors =
            texts.filter(|(text, _)| text.contains("NotesDesk") && text.contains("ReviewDraft"));
        let places = editors.map(|(_, place)| (place.left() as i32, place.top() as i32));
        let mut places: Vec<_> = places.collect();
        places.sort_unstable();
        places
    };
    let before = tops(&mut stage);
    assert_eq!(before.len(), 2);
    assert_ne!(before[0].1, before[1].1);

    let lines = stage.content("writing.awp").lines().count();
    stage.act(Action::Tabs(TabAction::Open(first)));
    assert_eq!(tops(&mut stage), before);
    stage.act(Action::Focus(Pane::Workbench));
    stage.keys(&[Key::Enter]);
    stage.frame(vec![Event::Text(" ".to_owned())]);
    stage.frame(Vec::new());
    let text = stage.content("writing.awp").to_owned();
    assert_eq!(text.lines().count(), lines);
    let line = |start: &str| {
        let line = text.lines().find(|line| line.starts_with(start)).unwrap();
        line.len() - line.trim_end().len()
    };
    assert_eq!(
        (
            line(&["skill", "ReviewDraft"].join(" ")),
            line(&["project", "NotesDesk"].join(" "))
        ),
        (2, 1)
    );
}

#[test]
fn a_double_click_on_a_group_member_keeps_its_tab() {
    for (section, name) in [(Section::Loadouts, "Notes"), (Section::Projects, "Desk")] {
        let (_scratch, mut stage) = copied_example();
        stage.size = Vec2::new(1440.0, 900.0);
        let mut symbols = session(&mut stage.app.studio).snapshot.symbols.iter();
        let symbol = symbols.find(|symbol| symbol.symbol == name).unwrap();
        let name = &symbol.label().to_owned();
        stage.act(Action::Section(section));
        stage.act(Action::Toggle(Pane::Sidebar));
        stage.act(Action::Toggle(Pane::Inspector));
        stage.wait_text(name);
        stage.settle();
        let texts = stage.painted(Vec::new());
        let mut rows = texts.iter().filter(|(text, _)| text == name);
        let row = match section {
            Section::Projects => rows.next(),
            _ => rows.next_back(),
        };
        let row = row.unwrap().1.center();
        stage.click(row);
        assert!(!stage.app.studio.tabs.current().unwrap().is_kept);
        stage.click(row);
        stage.frame(Vec::new());
        let open = session(&mut stage.app.studio).selected_symbol();
        assert_eq!(open.unwrap().label(), name);
        assert!(stage.app.studio.tabs.current().unwrap().is_kept, "{name}");
    }
}
