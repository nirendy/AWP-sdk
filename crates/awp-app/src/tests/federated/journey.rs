use super::*;
use crate::layout::Showing;
use crate::scope::Relation;
use awp_ui::NavKey;

const ICON_BUTTONS: f32 = 102.0;
const DRIFTED: &str = "review-draft";
const SHELVES: [(&str, &str); 7] = [
    (
        "catalog/catalog.json",
        r#"{"assets":[{"id":"skill/fold","kind":"skill","name":"Fold","status":"active","description":"Folds","source":{"type":"repository","url":"https://example.org/paper/fold.git","path":"fold","revision":"v1"}},
        {"id":"skill/cut","kind":"skill","name":"Cut","status":"active","description":"Cuts","source":{"type":"repository","url":"https://example.org/paper/cut.git","path":"cut","revision":"v2"}}]}"#,
    ),
    (
        "catalog/policy.json",
        r#"{"profiles":[{"id":"everyday","harnesses":["a","b"],"members":[{"ref":"press","kind":"loadout"},{"ref":"shelf","kind":"loadout"},{"ref":"skill/cut","kind":"addOn"}]}]}"#,
    ),
    (
        "catalog/loadouts/press/.awp/loadout.json",
        r#"{"loadout":{"id":"press","members":[{"ref":"skill/fold","kind":"addOn"}]}}"#,
    ),
    (
        "catalog/loadouts/shelf/.awp/loadout.json",
        r#"{"loadout":{"id":"shelf","members":[{"ref":"skill/fold","kind":"addOn"}]}}"#,
    ),
    ("order.md", "Calm\n"),
    (
        "rules/guards.yaml",
        "guards:\n-·id:·page-size\n··status:·proposed\n··mode:·ratchet\n··baseline:·page-sizes.txt\n··prevents:·Longer·pages.\n-·id:·clean-margin\n··status:·accepted\n··mode:·ratchet\n··baseline:·margins.txt\n··prevents:·Lost·margins.\n",
    ),
    ("notes.md", "Plain\n"),
];

pub(super) fn copied_example() -> (Scratch, Stage) {
    copied_example_with(&[])
}

pub(super) fn copied_example_with(more: &[&str]) -> (Scratch, Stage) {
    let scratch = Scratch::new();
    let example = starter_path().join("..");
    copy(&example.join("delivery"), &scratch.0.join("delivery"));
    let manifest = fs::read_to_string(example.join("delivery.yaml")).unwrap();
    let lines = manifest.lines().map(|line| match line.split_once(':') {
        Some(("cache_dir", _)) => spaced("cache_dir:·cache"),
        _ => line.to_owned(),
    });
    let path = scratch.0.join("delivery.yaml");
    let more = more
        .iter()
        .map(|line| spaced(line).replace("_patch/", "_patch:"));
    write(&path, &lines.chain(more).collect::<Vec<_>>().join("\n"));
    let mut stage = Stage::open(path, None);
    stage.settle();
    (scratch, stage)
}

fn shelves() -> (Scratch, Stage) {
    let scratch = Scratch::new();
    for (path, text) in SHELVES {
        write(
            &scratch.0.join("shop").join(path),
            &spaced(text).replace("skill/", "skill:"),
        );
    }
    let manifest = r#"{"version":1,"name":"Paper-And-Binding-Shelves","cache_dir":"cache","sources":[
        {"kind":"local","id":"shop","label":"Shop","path":"shop",
         "layout":{"global_tenets_dirs":["rules"],"marketplace_root":"."}}],
        "harnesses":[
        {"id":"a","name":"First","instruction_files":["order.md"],"owned_token_budget":90},
        {"id":"b","name":"Second","instruction_files":["order.md","notes.md"]}]}"#;
    let path = scratch.0.join("sources.yaml");
    write(&path, manifest);
    let mut stage = Stage::open(path, None);
    stage.settle();
    (scratch, stage)
}

impl Stage {
    pub(super) fn keys(&mut self, keys: &[Key]) {
        for key in keys {
            self.press(*key, Modifiers::NONE);
        }
        self.frame(Vec::new());
    }

    pub(super) fn chord(&mut self, modifiers: Modifiers, key: Key) {
        self.press(key, modifiers);
        self.frame(Vec::new());
    }

    pub(super) fn report(&mut self) -> DeliveryReport {
        let delivered = session(&mut self.app.studio).delivered();
        delivered.unwrap().clone().unwrap()
    }

    pub(super) fn row(&mut self) -> String {
        let cursor = &session(&mut self.app.studio).delivery.cursor;
        cursor.key().unwrap_or_default().to_owned()
    }

    pub(super) fn open_everyday(&mut self) {
        self.chord(Modifiers::COMMAND, Key::Num1);
        self.keys(&[Key::ArrowDown, Key::Enter]);
        assert_eq!(self.app.studio.pane, Pane::Workbench);
        assert!(self.app.studio.shows_delivery());
    }
}

fn slug(id: &str) -> &str {
    id.rsplit(':').next().unwrap()
}

fn drifted(report: &DeliveryReport) -> Vec<&str> {
    let items = report.items.iter();
    let items = items.filter(|item| item.status == DeliveryStatus::Drifted);
    items.map(|item| slug(&item.id)).collect()
}

#[test]
fn the_keyboard_alone_finds_a_drifted_skill_explains_it_and_returns_to_it() {
    let (_scratch, mut stage) = copied_example();
    stage.open_everyday();
    let report = stage.report();
    assert!(report.receiver.id().ends_with("everyday"));
    assert_eq!(report.harness.as_deref(), Some("a"));
    assert_eq!(drifted(&report), [DRIFTED]);

    stage.keys(&[Key::F8]);
    assert_eq!(slug(&stage.row()), DRIFTED);
    stage.keys(&[Key::Space]);
    assert!(stage.app.studio.peek);
    assert!(stage.shows(&stage.peek_hint()));
    let texts = stage.painted(Vec::new());
    for loadout in ["Review", "Notes"] {
        assert!(texts.iter().any(|(text, _)| text.ends_with(loadout)));
    }
    stage.keys(&[Key::ArrowDown]);
    assert!(stage.app.studio.peek && slug(&stage.row()) != DRIFTED);
    stage.keys(&[Key::ArrowUp, Key::Escape]);
    assert!(!stage.app.studio.peek && stage.app.studio.shows_delivery());

    stage.keys(&[Key::Enter]);
    assert_eq!(stage.app.studio.shown_tab(), CenterTab::Source);
    let open = session(&mut stage.app.studio);
    assert!(
        open.active_source()
            .unwrap()
            .id
            .as_str()
            .ends_with("writing.awp")
    );
    assert_eq!(slug(open.selected().unwrap().as_str()), DRIFTED);
    let uses = open.references(open.selected().unwrap());
    let uses = uses.iter().filter_map(|span| open.enclosing(span));
    let uses: Vec<_> = uses.map(SymbolInfo::label).collect();
    assert_eq!(uses, ["Review", "Notes"]);
    stage.chord(Modifiers::ALT, Key::ArrowLeft);
    assert!(stage.app.studio.shows_delivery());
    assert_eq!(slug(&stage.row()), DRIFTED);
    assert_eq!(stage.report(), report);
    assert_eq!(stage.app.studio.pane, Pane::Workbench);
    stage.chord(Modifiers::ALT, Key::ArrowRight);
    assert_eq!(stage.app.studio.shown_tab(), CenterTab::Source);
}

#[test]
fn both_harnesses_are_compared_by_arrow_and_back_keeps_the_chosen_one() {
    let (_scratch, mut stage) = copied_example();
    stage.open_everyday();
    stage.keys(&[Key::ArrowUp, Key::ArrowRight, Key::ArrowDown]);
    let report = stage.report();
    assert_eq!(report.harness.as_deref(), Some("b"));
    assert!(drifted(&report).is_empty());
    assert!(stage.shows(tr_delivery!(over_limit)));
    let over = report.items.iter().filter(|item| item.exceeds_limit);
    let mut over: Vec<_> = over.map(|item| item.id.clone()).collect();
    assert_eq!(over.len(), 3);
    let visited = [(); 3].map(|()| {
        stage.keys(&[Key::F8]);
        stage.row()
    });
    let mut stops = visited.to_vec();
    stops.sort();
    over.sort();
    assert_eq!(stops, over);
    stage.keys(&[Key::Home]);
    let row = stage.row();
    stage.keys(&[Key::Enter]);
    stage.chord(Modifiers::COMMAND, Key::OpenBracket);
    assert_eq!(stage.report(), report);
    assert_eq!(stage.row(), row);
    stage.keys(&[Key::Home, Key::ArrowUp, Key::ArrowLeft]);
    assert_eq!(stage.report().harness.as_deref(), Some("a"));
}

#[test]
fn a_shared_skill_counts_once_and_only_an_accepted_guard_is_delivered() {
    let (_scratch, mut stage) = shelves();
    stage.open_everyday();
    for harness in ["a", "b"] {
        let report = stage.report();
        assert_eq!(report.harness.as_deref(), Some(harness));
        let named = |name: &str| {
            let items = report.items.iter();
            let items = items.filter(|item| item.name == name && item.owned_tokens.is_some());
            items.collect::<Vec<_>>()
        };
        let [shared, direct] = ["Fold", "Cut"].map(|name| named(name)[0]);
        assert_eq!((named("Fold").len(), shared.paths.len()), (1, 2));
        assert_eq!((direct.paths.len(), direct.paths[0].len()), (1, 2));
        let sizes = report.items.iter().filter_map(|item| item.owned_tokens);
        assert_eq!(sizes.sum::<u64>(), report.owned_tokens);
        let is_guard = |item: &&DeliveryItem| item.kind == DeliveryKind::Guard;
        let guards: Vec<_> = report.items.iter().filter(is_guard).collect();
        assert_eq!(guards.len(), 1);
        assert_eq!(guards[0].name, "clean-margin");
        let left_out = &report.left_out_not_approved;
        assert_eq!(left_out.len(), 1);
        assert!(left_out[0].id.ends_with("page-size"));
        stage.keys(&[Key::Home, Key::ArrowUp, Key::ArrowRight, Key::ArrowDown]);
    }
    stage.keys(&[Key::End, Key::Space]);
    let shown = stage.painted(Vec::new());
    for text in [tr_delivery!(ratchet), "page-sizes.txt"] {
        assert!(
            shown.iter().any(|(found, _)| found.contains(text)),
            "{text}"
        );
    }
}

#[test]
fn arrows_in_the_tree_move_without_opening_and_leave_open_popups_alone() {
    let (_scratch, mut stage) = copied_example();
    stage.chord(Modifiers::COMMAND, Key::Num2);
    let before = stage.app.studio.here().unwrap();
    let start = stage.app.studio.sidebar.clone();
    stage.keys(&[Key::ArrowDown, Key::ArrowDown, Key::ArrowDown]);
    assert_ne!(stage.app.studio.sidebar.key(), start.key());
    assert_eq!(stage.app.studio.here().unwrap(), before);
    let place = stage.app.studio.sidebar.clone();
    let view = crate::commands::Command::ChooseView.shortcuts()[0];
    stage.chord(view.modifiers, view.logical_key);
    stage.frame(vec![Event::Text("everyday".into())]);
    let add = crate::commands::Command::Add.shortcuts()[0];
    let before = stage.app.studio.filter.clone();
    stage.chord(add.modifiers | Modifiers::ALT, add.logical_key);
    assert_eq!(stage.app.studio.filter, before);
    stage.keys(&[Key::Enter]);
    assert_eq!(stage.app.studio.sidebar.key(), place.key());
    let filter = &stage.app.studio.filter;
    assert_eq!(filter.relation(), Relation::Receives);
    let subjects: Vec<_> = filter.subjects().iter().collect();
    assert!(matches!(&subjects[..], [Subject::Profile(id)] if id.as_str().ends_with("everyday")));
    stage.keys(&[Key::ArrowUp]);
    assert_ne!(stage.app.studio.sidebar.key(), place.key());
    assert!(NavKey::take(&stage.ctx).is_empty());
}

#[test]
fn a_narrow_window_opens_side_panes_as_drawers_and_escape_unwinds_them() {
    let (_scratch, mut stage) = copied_example();
    stage.size = Vec2::new(760.0, 620.0);
    stage.frame(Vec::new());
    assert_eq!(
        stage.app.studio.layout.showing(Pane::Sidebar),
        Showing::Hidden
    );
    stage.open_everyday();
    assert_eq!(
        stage.app.studio.layout.showing(Pane::Sidebar),
        Showing::Hidden
    );
    stage.chord(Modifiers::COMMAND, Key::I);
    let layout = &stage.app.studio.layout;
    assert_eq!(layout.showing(Pane::Inspector), Showing::Drawer);
    stage.keys(&[Key::Escape]);
    let studio = &stage.app.studio;
    assert_eq!(studio.layout.showing(Pane::Inspector), Showing::Hidden);
    assert_eq!(studio.pane, Pane::Workbench);
    assert!(studio.shows_delivery());
}

#[test]
fn a_drawer_never_covers_the_workbench_that_has_the_keyboard() {
    let (_scratch, mut stage) = copied_example();
    stage.size = Vec2::new(760.0, 620.0);
    let is_open = |stage: &Stage| {
        let layout = &stage.app.studio.layout;
        layout.showing(Pane::Sidebar) == Showing::Drawer
    };
    for place in [Place::Findings, Place::Changes] {
        stage.chord(Modifiers::COMMAND, Key::Num1);
        assert!(is_open(&stage));
        let row = views::place_key(place);
        stage.app.studio.sidebar.put(row);
        stage.keys(&[Key::Enter]);
        assert_eq!(stage.app.studio.section.place(), place);
        assert_eq!(stage.app.studio.pane, Pane::Workbench);
        assert!(!is_open(&stage));
    }
    stage.chord(Modifiers::COMMAND, Key::B);
    assert!(is_open(&stage));
    stage.keys(&[Key::F6]);
    assert_eq!(stage.app.studio.pane, Pane::Workbench);
    assert!(!is_open(&stage));
}

#[test]
fn the_title_bar_and_the_status_bar_never_overlap_themselves() {
    let (_scratch, mut stage) = shelves();
    stage.append("order.md", "Edited");
    for width in [1440.0, 1000.0, 920.0, 900.0, 760.0, 640.0, 480.0] {
        stage.size = Vec2::new(width, 620.0);
        stage.frame(Vec::new());
        let texts = stage.painted(Vec::new());
        let mut names = texts.iter().filter(|(_, place)| place.bottom() < 38.0);
        let edge = width - ICON_BUTTONS;
        let has_room = |(name, place): &(String, Rect)| {
            place.right() < edge || name == tr_delivery!(search_commands)
        };
        assert!(names.all(has_room), "{width}{texts:?}");
        for bar in [Rect::everything_above(38.0), Rect::everything_below(594.0)] {
            let bar = texts
                .iter()
                .filter(|(_, place)| bar.contains(place.center()));
            let bar: Vec<_> = bar.collect();
            assert!(bar.len() > 2);
            let is_status = bar[0].1.top() > 38.0;
            let label = tr_delivery!(diagnostics);
            let has_label = bar.iter().any(|(text, _)| text == label);
            assert_eq!(has_label, is_status, "{width}");
            for (index, (text, place)) in bar.iter().enumerate() {
                assert!(
                    place.left() >= 0.0 && place.right() <= width,
                    "{width}{text}"
                );
                for (other, next) in &bar[index + 1..] {
                    let is_clear = !place.shrink(0.5).intersects(*next);
                    assert!(is_clear, "{width}{text}{other}{place:?}{next:?}");
                }
            }
        }
    }
}
