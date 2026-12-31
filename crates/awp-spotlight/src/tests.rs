use crate::placement::{Site, around, place};
use egui::{Pos2, Rect};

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
