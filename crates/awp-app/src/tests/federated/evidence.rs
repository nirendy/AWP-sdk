use super::journey::{copied_example, copied_example_with};
use super::*;
use crate::session::{Finding, FindingKind, delivery_findings};
use views::{PeekSubject, Peeked};

const TWICE: [&str; 5] = [
    "",
    "··-·receiver:·everyday",
    "····harness:·a",
    "····items:",
    "······global.md:·{loaded_state:·loaded}",
];

fn profile() -> ProfileId {
    ProfileId::new(["writing#profile", "everyday"].join(":"))
}

fn everyday() -> DeliveryReceiver {
    DeliveryReceiver::Profile(profile())
}

fn harness(id: &str) -> DeliveryReceiver {
    DeliveryReceiver::Harness(id.to_owned())
}

fn below(texts: &[(String, Rect)], label: &str) -> Vec<String> {
    let labels = texts.iter().filter(|(text, _)| text == label);
    let values = labels.flat_map(|(_, label)| {
        texts.iter().filter(|(_, place)| {
            let gap = place.top() - label.bottom();
            (place.left() - label.left()).abs() < 1.0 && (0.0..12.0).contains(&gap)
        })
    });
    values.map(|(text, _)| text.clone()).collect()
}

impl Stage {
    fn item(&mut self, name: &str) -> DeliveryItem {
        let items = self.report().items.into_iter();
        let mut items = items.filter(|item| item.id.ends_with(name));
        items.next().unwrap()
    }

    fn view_as(&mut self, subject: Subject) {
        let snapshot = &session(&mut self.app.studio).snapshot;
        let filter = Filter::new([subject], Default::default(), snapshot);
        self.act(Action::Filter(filter));
        self.frame(Vec::new());
    }

    fn harness_name(&mut self, id: &str) -> String {
        awp_ui::part_name(&session(&mut self.app.studio).snapshot, id)
    }

    fn found(&self) -> &[Finding] {
        self.app.studio.session.as_ref().unwrap().findings()
    }
}

#[test]
fn an_edited_file_outdates_the_receipt_that_called_it_current() {
    let (_scratch, mut stage) = copied_example();
    stage.open_everyday();
    let states = ["global.md", "write-note", "review-draft"].map(|name| stage.item(name).status);
    let current = DeliveryStatus::Current;
    assert_eq!(states, [current, current, DeliveryStatus::Drifted]);
    assert_eq!(stage.item("global.md").loaded_state, LoadedState::Loaded);
    stage.append("global.md", "Wait.");
    stage.frame(Vec::new());
    let edited = stage.item("global.md");
    assert_eq!(edited.status, DeliveryStatus::Drifted);
    assert_eq!(edited.loaded_state, LoadedState::Unknown);
    assert_eq!(stage.item("write-note").status, current);
}

#[test]
fn view_as_a_harness_hides_the_other_one_from_the_overview_and_the_findings() {
    let (_scratch, mut stage) = copied_example();
    stage.size = Vec2::new(1440.0, 900.0);
    for (id, other) in [("a", "b"), ("b", "a")] {
        let [name, other] = [id, other].map(|id| stage.harness_name(id));
        stage.view_as(Subject::Harness(id.to_owned()));
        stage.act(Action::Section(Section::Harnesses));
        assert!(stage.shows(&name) && !stage.shows(&other));
        stage.act(Action::Place(Place::Findings));
        let is_a = id == "a";
        assert_eq!(stage.shows(tr_delivery!(drifted)), is_a);
        assert_eq!(stage.shows(tr_delivery!(over_limit)), !is_a);
        assert!(!stage.shows(&other));
    }
}

#[test]
fn a_finding_opens_the_receiver_that_the_view_names() {
    let (_scratch, mut stage) = copied_example();
    let shared = stage.found().iter();
    let shared = shared.filter(|item| item.item == "project.md");
    let receivers: Vec<_> = shared.map(|item| item.receivers.clone()).collect();
    assert_eq!(receivers, [[everyday(), harness("b")]]);
    for (subject, expected) in [
        (Subject::Harness("b".to_owned()), harness("b")),
        (Subject::Profile(profile()), everyday()),
    ] {
        stage.view_as(subject);
        stage.act(Action::Place(Place::Findings));
        stage.frame(Vec::new());
        let name = ["project.md", tr_delivery!(over_limit)].join(" · ");
        stage.press_text(&name);
        stage.frame(Vec::new());
        let report = stage.report();
        assert_eq!(report.receiver, expected);
        assert_eq!(report.harness.as_deref(), Some("b"));
        assert_eq!(stage.row(), "project.md");
    }
}

#[test]
fn a_delivery_that_cannot_be_resolved_says_why_and_still_offers_the_other_harness() {
    let (_scratch, mut stage) = copied_example_with(&TWICE);
    let unresolved = stage.found().iter();
    let unresolved: Vec<_> = unresolved
        .filter(|item| item.kind == FindingKind::Unresolved)
        .cloned()
        .collect();
    assert_eq!(unresolved.len(), 1);
    assert_eq!(unresolved[0].receivers, [everyday()]);
    let detail = unresolved[0].detail.clone().unwrap();
    assert!(detail.contains("global.md"));
    stage.act(Action::Place(Place::Findings));
    stage.press_text(&detail);
    assert!(stage.app.studio.shows_delivery());
    assert!(stage.shows(tr_delivery!(cannot_resolve)) && stage.shows(&detail));
    let other = stage.harness_name("b");
    for by_keyboard in [true, false] {
        stage.act(Action::Ui(UiEvent::UseHarness(Some("a".to_owned()))));
        assert!(stage.shows(tr_delivery!(cannot_resolve)));
        match by_keyboard {
            true => stage.keys(&[Key::ArrowRight]),
            false => stage.press_text(&other),
        }
        assert!(!stage.shows(tr_delivery!(cannot_resolve)));
        let report = stage.report();
        assert_eq!(report.receiver, everyday());
        assert_eq!(report.harness.as_deref(), Some("b"));
    }
}

#[test]
fn sizes_that_nobody_knows_are_never_shown_as_zero() {
    let (_scratch, mut stage) = copied_example();
    stage.size = Vec2::new(1440.0, 900.0);
    let label = tr_delivery!(on_demand);
    stage.open_everyday();
    let known = stage.report().known_on_demand().unwrap();
    assert!(known > 0);
    let texts = stage.painted(Vec::new());
    assert!(below(&texts, label).contains(&known.to_string()));
    stage.act(Action::Ui(UiEvent::OpenHarness("b".to_owned())));
    stage.frame(Vec::new());
    assert_eq!(stage.report().known_on_demand(), None);
    let shown = below(&stage.painted(Vec::new()), label);
    assert!(shown.contains(&tr_delivery!(unknown).to_owned()));
    assert!(!shown.contains(&"0".to_owned()));
}

#[test]
fn enter_on_an_item_without_a_source_explains_it() {
    let (_scratch, mut stage) = copied_example();
    stage.act(Action::Ui(UiEvent::OpenHarness("b".to_owned())));
    stage.act(Action::Focus(Pane::Workbench));
    session(&mut stage.app.studio).delivery.cursor.put("editor");
    stage.frame(Vec::new());
    assert!(!stage.app.studio.peek);
    for _ in 0..2 {
        stage.keys(&[Key::Enter]);
        assert!(stage.app.studio.peek && stage.app.studio.shows_delivery());
        assert!(stage.shows(tr_delivery!(no_source)));
    }
    session(&mut stage.app.studio)
        .delivery
        .cursor
        .put("global.md");
    assert!(!stage.shows(tr_delivery!(no_source)));
}

#[test]
fn the_end_key_brings_the_last_change_into_view() {
    let (_scratch, mut stage) = copied_example();
    let count = 40;
    for place in 0..count {
        let file = FileId::new(format!("extra/note-{place:02}.awp"));
        let text = spaced("module·note-").replace("note-", &format!("note{place}"));
        session(&mut stage.app.studio).edit(&file, text);
    }
    assert_eq!(stage.dirty().len(), count);
    let last = stage.dirty().pop().unwrap().to_string();
    stage.act(Action::Place(Place::Changes));
    stage.frame(Vec::new());
    let bottom = |stage: &mut Stage| {
        let texts = stage.painted(Vec::new());
        let row = texts.iter().find(|(text, _)| *text == last);
        row.map_or(f32::MAX, |(_, place)| place.bottom())
    };
    let edge = stage.size.y - 26.0;
    assert!(bottom(&mut stage) > edge);
    stage.keys(&[Key::End]);
    for _ in 0..20 {
        stage.frame(Vec::new());
    }
    assert!(bottom(&mut stage) < edge);
}

#[test]
fn findings_are_never_worked_out_on_the_window_thread() {
    let (scratch, mut stage) = copied_example();
    let path = scratch.0.join("delivery.yaml");
    let mut opened = studio(&path);
    let session_ref = session(&mut opened);
    let expected = delivery_findings(&session_ref.snapshot);
    assert!(!expected.is_empty());
    assert_eq!(session_ref.findings(), expected);

    let long = "Plain\n".repeat(200);
    fs::write(scratch.0.join("delivery/global.md"), &long).unwrap();
    session_ref.refresh(load(&path).unwrap());
    let refreshed = delivery_findings(&session_ref.snapshot);
    assert_ne!(refreshed, expected);
    assert_eq!(session_ref.findings(), refreshed);

    let before = stage.found().to_vec();
    session(&mut stage.app.studio).edit(&FileId::new("global.md"), long);
    let expected = delivery_findings(&session(&mut stage.app.studio).snapshot);
    assert_ne!(expected, before);
    stage.app.studio.sync_view(&stage.ctx);
    assert_eq!(stage.found(), before);
    stage.wait("findings", |studio| {
        studio.session.as_ref().unwrap().findings() == expected
    });
}

#[test]
fn a_long_peek_stays_inside_the_window_and_scrolls() {
    let (_scratch, mut stage) = copied_example();
    let space = Rect::from_min_size(Pos2::ZERO, Vec2::new(760.0, 500.0));
    let lines: Vec<_> = (0..80).map(|line| format!("place{line}")).collect();
    let theme = awp_ui::apply_theme(&stage.ctx, ThemeKind::Obsidian);
    for top in [40.0, 420.0] {
        let peeked = Peeked {
            row: Rect::from_min_size(Pos2::new(20.0, top), Vec2::new(300.0, 28.0)),
            is_beside: false,
            subject: PeekSubject::Note("Title".to_owned(), lines.clone()),
        };
        let mut texts = Vec::new();
        for _ in 0..4 {
            let input = RawInput {
                screen_rect: Some(space),
                ..Default::default()
            };
            let studio = &stage.app.studio;
            let output = stage.ctx.run_ui(input, |ui| {
                views::peek(ui.ctx(), studio, &peeked, space, &theme);
            });
            texts.clear();
            for clipped in &output.shapes {
                collect(&clipped.shape, &mut texts);
            }
            output.drop_without_applying_deltas();
        }
        let place = |name: &str| texts.iter().find(|(text, _)| text == name).unwrap().1;
        let (title, keys) = (place("Title"), place(tr_delivery!(peek_keys)));
        assert!(space.contains_rect(title) && space.contains_rect(keys));
        assert!(keys.bottom() - title.top() < 420.0);
        assert!(keys.top() - title.top() > 250.0, "{title:?}{keys:?}");
    }
    stage.frame(Vec::new());
}
