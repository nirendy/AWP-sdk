use super::*;
use crate::tutorial_place::{Site, around, place};

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
    Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, bottom))
}

fn site((screen, room): (Rect, Rect), spots: &[Rect]) -> Site<'_> {
    Site {
        screen,
        room,
        spots,
        menu: None,
        rows: None,
    }
}

fn overlaps(left: Rect, right: Rect) -> bool {
    left.intersect(right).is_positive()
}

#[test]
fn the_scrim_covers_everything_once_except_the_spotlight() {
    let area = rect(0.0, 0.0, 100.0, 80.0);
    let single = [rect(20.0, 10.0, 60.0, 40.0)];
    let several = [
        rect(0.0, 0.0, 30.0, 10.0),
        rect(40.0, 5.0, 60.0, 50.0),
        rect(50.0, 40.0, 90.0, 60.0),
        rect(0.0, 70.0, 100.0, 80.0),
    ];
    assert_eq!(around(area, &single).len(), 4);
    for holes in [&single[..], &several[..], &[]] {
        let panels = around(area, holes);
        for x in 0..100 {
            for y in 0..80 {
                let point = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
                let covered = panels.iter().filter(|panel| panel.contains(point));
                let is_lit = holes.iter().any(|hole| hole.contains(point));
                assert_eq!(covered.count(), usize::from(!is_lit), "{point}");
            }
        }
    }
}

#[test]
fn the_card_stays_in_the_window_and_off_every_spotlight() {
    for (width, height) in [(1440.0, 900.0), (1000.0, 700.0), (760.0, 620.0)] {
        let screen = rect(0.0, 0.0, width, height);
        let room = rect(0.0, 38.0, width, height - 26.0);
        let spots = [
            vec![
                rect(40.0, 6.0, 170.0, 32.0),
                rect(0.0, room.bottom(), width, height),
            ],
            vec![rect(8.0, 46.0, 256.0, 230.0)],
            vec![
                rect(8.0, 46.0, 256.0, 230.0),
                rect(8.0, 238.0, 256.0, room.bottom()),
            ],
            vec![rect(width - 320.0, 38.0, width, room.bottom())],
            vec![rect(8.0, 46.0, width - 8.0, 74.0)],
            vec![rect(272.0, 76.0, width - 8.0, room.bottom())],
            vec![rect(8.0, 76.0, width - 8.0, room.bottom())],
            vec![],
        ];
        for spots in spots {
            for tall in [200.0, 260.0, 420.0] {
                let placed = place(&site((screen, room), &spots), |_| tall);
                assert!(room.contains_rect(placed.card), "{placed:?}");
                assert_eq!(placed.holes.len(), spots.len(), "{placed:?}");
                for hole in placed.holes {
                    assert!(!overlaps(hole, placed.card), "{width}{hole:?}{spots:?}");
                    assert!(screen.contains_rect(hole));
                }
            }
        }
    }
}

#[test]
fn the_lessons_teach_how_to_edit_save_compile_and_import() {
    use crate::{tr, tr_studio, tr_views};
    use egui::Key;
    let taught = |step: TutorialStep, wanted: &[&str], keys: &[(Modifiers, Key)]| {
        let lesson = step.lesson();
        let text = lesson.notes.join(" ");
        for word in wanted {
            assert!(text.contains(word), "{step:?}{word}");
        }
        let mut caps = lesson.keys.iter().flat_map(|group| group.caps);
        for (modifiers, key) in keys {
            let cap = egui::KeyboardShortcut::new(*modifiers, *key);
            assert!(caps.any(|shown| *shown == cap), "{step:?}{key:?}");
        }
    };
    let both = Modifiers::COMMAND | Modifiers::SHIFT;
    taught(
        TutorialStep::Tabs,
        &[tr!(mode_source), tr!(mode_split), tr!(save), tr!(save_all)],
        &[
            (Modifiers::COMMAND, Key::E),
            (Modifiers::COMMAND, Key::S),
            (both, Key::S),
        ],
    );
    let compile = [tr!(compile), tr_studio!(sources_page)];
    taught(TutorialStep::Workspace, &compile, &[]);
    taught(TutorialStep::Patches, &[tr_views!(import_skill)], &[]);
}

#[test]
fn keys_are_named_for_the_system_that_runs_the_app() {
    use egui::os::OperatingSystem;
    for (os, wanted) in [
        (OperatingSystem::Nix, "Ctrl+["),
        (OperatingSystem::Mac, "Cmd+["),
    ] {
        let mut stage = Stage::new();
        stage.ctx.set_os(os);
        let page = TutorialPage {
            step: TutorialStep::Tabs,
            done: &Default::default(),
            is_scarce: false,
            site: site(
                (
                    rect(0.0, 0.0, 1000.0, 700.0),
                    rect(0.0, 38.0, 1000.0, 674.0),
                ),
                &[],
            ),
            drawer: None,
        };
        let texts = stage.texts(|ui, theme| tutorial_view(ui.ctx(), &page, theme));
        assert!(texts.iter().any(|text| text == wanted), "{texts:?}");
    }
}
