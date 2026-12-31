use super::journey::copied_example;
use super::tutorial::{FULL, NARROW};
use super::*;
use crate::guidance::TOUR;
use crate::layout::Showing;
use awp_ui::{Anchor, TutorialAction, TutorialStep, tr_delivery, tr_tutorial, tutorial_card_id};

const BARE: &str = "module·bare\n";

fn zoomed(percent: f32) -> Vec2 {
    NARROW * 100.0 / percent
}

fn opened_at(root: PathBuf, step: TutorialStep) -> Stage {
    let mut stage = Stage::open(root, None);
    stage.size = FULL;
    stage.frame(Vec::new());
    stage.guide(TutorialAction::Start);
    stage.guide(TutorialAction::Go(step));
    stage
}

fn bare() -> Scratch {
    let scratch = Scratch::new();
    write(&scratch.0.join("bare.awp"), &spaced(BARE));
    scratch
}

impl Stage {
    fn card(&self) -> Rect {
        let card = self
            .ctx
            .memory(|memory| memory.area_rect(tutorial_card_id()));
        card.unwrap()
    }

    fn press_row(&mut self, title: &str, nth: usize) {
        let texts = self.painted(Vec::new());
        let row = texts.iter().filter(|(text, _)| text == title).nth(nth);
        self.click(row.unwrap().1.center());
    }
}

fn hint(ctx: &egui::Context) -> String {
    let add = crate::commands::Command::Add.shortcuts()[0];
    format!(tr_delivery!(view_keys_fmt), add = ctx.format_shortcut(&add))
}

#[test]
fn the_card_and_its_controls_stay_on_the_screen_at_every_zoom() {
    let (_scratch, mut stage) = Stage::at_step(TutorialStep::Places, NARROW);
    for percent in [100.0, 125.0, 150.0, 200.0, 300.0] {
        stage.size = zoomed(percent);
        let screen = Rect::from_min_size(Pos2::ZERO, stage.size).expand(0.5);
        for (index, &step) in TOUR.iter().enumerate() {
            stage.guide(TutorialAction::Go(step));
            for is_shown in [false, true] {
                if is_shown {
                    stage.guide(TutorialAction::Show);
                    stage.keys(&[Key::Escape]);
                }
                if !stage.tour().is_open {
                    stage.guide(TutorialAction::Go(step));
                }
                let card = stage.card();
                let room = stage.app.studio.anchors.room;
                assert!(screen.contains_rect(room), "{percent}{step:?}{room:?}");
                assert!(room.contains_rect(card), "{percent}{step:?}{card:?}");
                let last = match TOUR.get(index + 1).copied() {
                    Some(_) => tr_tutorial!(next),
                    None => tr_tutorial!(finish),
                };
                let texts = stage.painted(Vec::new());
                for label in [tr_tutorial!(back), tr_tutorial!(show), last] {
                    let found = texts.iter().rfind(|(text, _)| text == label);
                    let place = found.unwrap_or_else(|| panic!("{percent}{step:?}{label}"));
                    assert!(card.contains_rect(place.1), "{percent}{step:?}{label}");
                }
            }
            if let Some(next) = TOUR.get(index + 1).copied() {
                stage.press_text(tr_tutorial!(next));
                assert_eq!(stage.tour().step, next, "{percent}");
            }
        }
    }
}

#[test]
fn a_neighbour_of_the_current_row_is_clickable_in_a_zoomed_window() {
    let (delivery, surfaces) = (TutorialStep::Delivery, TutorialStep::Surfaces);
    for (percent, step, sides) in [
        (100.0, delivery, &[true, false][..]),
        (100.0, surfaces, &[true, false]),
        (125.0, delivery, &[true, false]),
        (125.0, surfaces, &[true, false]),
        (150.0, delivery, &[false]),
        (150.0, surfaces, &[true]),
    ] {
        let (_scratch, mut stage) = Stage::at_step(step, zoomed(percent));
        stage.guide(TutorialAction::Show);
        for &is_below in sides {
            stage.guide(TutorialAction::Go(step));
            let rows = stage.app.studio.anchors.get(Anchor::Rows).unwrap();
            let card = stage.card();
            assert!(!rows.intersects(card), "{percent}{step:?}{rows:?}{card:?}");
            let place = match is_below {
                true => rows.center_bottom() - Vec2::new(0.0, 8.0),
                false => rows.center_top() + Vec2::new(0.0, 8.0),
            };
            stage.app.studio.tutorial.done = Default::default();
            stage.click(place);
            stage.frame(Vec::new());
            assert!(stage.is_done(), "{percent}{step:?}{is_below}{rows:?}");
        }
    }
}

#[test]
fn the_details_step_leaves_the_table_live_in_a_narrow_window() {
    for is_shown in [false, true] {
        let (_scratch, mut stage) = copied_example();
        stage.size = NARROW;
        stage.open_everyday();
        stage.guide(TutorialAction::Start);
        stage.guide(TutorialAction::Go(TutorialStep::Details));
        if is_shown {
            stage.guide(TutorialAction::Show);
        }
        let layout = &stage.app.studio.layout;
        assert_eq!(layout.showing(Pane::Inspector), Showing::Hidden);
        assert_eq!(stage.app.studio.pane, Pane::Workbench);
        let before = stage.row();
        let rows = stage.app.studio.anchors.get(Anchor::Rows).unwrap();
        stage.click(rows.center_bottom() - Vec2::new(0.0, 8.0));
        assert_ne!(stage.row(), before);
        assert!(!stage.is_done());
        stage.keys(&[Key::Space]);
        assert!(stage.app.studio.peek && stage.is_done());
    }
}

#[test]
fn closing_a_details_drawer_is_not_the_exercise_but_opening_one_is() {
    let (_scratch, mut stage) = copied_example();
    stage.size = NARROW;
    stage.open_everyday();
    stage.guide(TutorialAction::Start);
    stage.guide(TutorialAction::Go(TutorialStep::Tabs));
    stage.chord(Modifiers::COMMAND, Key::I);
    stage.guide(TutorialAction::Go(TutorialStep::Details));
    let showing = |stage: &Stage| stage.app.studio.layout.showing(Pane::Inspector);
    assert_eq!(showing(&stage), Showing::Drawer);
    stage.click(Pos2::new(60.0, 60.0));
    assert_eq!(showing(&stage), Showing::Hidden);
    assert!(!stage.is_done());
    stage.chord(Modifiers::COMMAND, Key::I);
    assert!(stage.is_done());
}

#[test]
fn a_workspace_without_records_explains_the_gap_and_still_completes_every_step() {
    let bare = bare();
    for (root, is_bare) in [(starter_path(), false), (bare.0.clone(), true)] {
        let mut stage = opened_at(root, TutorialStep::Places);
        for &step in TOUR {
            stage.guide(TutorialAction::Go(step));
            stage.guide(TutorialAction::Show);
            assert!(!stage.is_done(), "{is_bare}{step:?}");
            let note = match step {
                TutorialStep::Delivery if is_bare => Some(tr_tutorial!(delivery_without)),
                TutorialStep::Surfaces if is_bare => Some(tr_tutorial!(surfaces_without)),
                TutorialStep::Policies => Some(tr_tutorial!(policies_without)),
                TutorialStep::Projects => Some(tr_tutorial!(projects_without)),
                _ => None,
            };
            assert_eq!(stage.tour().is_scarce, note.is_some(), "{is_bare}{step:?}");
            assert!(note.is_none_or(|note| stage.shows(note)), "{step:?}");
            match step {
                TutorialStep::Places => stage.chord(Modifiers::COMMAND, Key::Num5),
                TutorialStep::Delivery if is_bare => stage.press_text(Section::Harnesses.title()),
                TutorialStep::Delivery => stage.keys(&[Key::ArrowDown]),
                TutorialStep::Details => stage.chord(Modifiers::COMMAND, Key::I),
                TutorialStep::ViewAs => stage.keys(&[Key::ArrowDown, Key::Enter]),
                TutorialStep::Surfaces if is_bare => stage.press_text(CenterTab::Group.title()),
                TutorialStep::Surfaces => stage.keys(&[Key::ArrowDown]),
                TutorialStep::Patches => stage.press_text(tr_delivery!(external_skills)),
                TutorialStep::Policies => stage.press_row(Section::Policies.title(), 0),
                TutorialStep::Reasons => stage.press_text(Section::Glossary.title()),
                TutorialStep::Projects if is_bare => stage.press_text(CenterTab::Visual.title()),
                TutorialStep::Projects => {
                    stage.chord(Modifiers::COMMAND, Key::P);
                    stage.frame(vec![Event::Text("Writing".to_owned())]);
                    stage.keys(&[Key::Enter]);
                }
                TutorialStep::Tabs => stage.chord(Modifiers::CTRL, Key::Tab),
                TutorialStep::Search => stage.chord(Modifiers::COMMAND, Key::P),
                TutorialStep::Workspace => stage.chord(Modifiers::COMMAND, Key::Num6),
            }
            stage.frame(Vec::new());
            assert!(stage.is_done(), "{is_bare}{step:?}");
            if stage.app.studio.filter != Filter::default() {
                stage.act(Action::Filter(Filter::default()));
            }
            if step == TutorialStep::Search {
                stage.keys(&[Key::Escape]);
            }
        }
    }
}

#[test]
fn choosing_the_page_that_is_already_open_completes_its_step() {
    let bare = bare();
    let (example, _stage) = copied_example();
    for (root, step, section, nth) in [
        (&example.0, TutorialStep::Policies, Section::Policies, 0),
        (&bare.0, TutorialStep::Policies, Section::Policies, 0),
        (&bare.0, TutorialStep::Surfaces, Section::Surfaces, 0),
        (&bare.0, TutorialStep::Projects, Section::Projects, 0),
        (&bare.0, TutorialStep::Projects, Section::Projects, 1),
    ] {
        let mut stage = opened_at(root.clone(), TutorialStep::Places);
        stage.act(Action::Section(section));
        stage.guide(TutorialAction::Go(step));
        let before = stage.app.studio.here();
        assert!(!stage.is_done(), "{step:?}");
        stage.press_row(section.title(), nth);
        stage.frame(Vec::new());
        assert_eq!(stage.app.studio.here(), before, "{step:?}");
        assert!(stage.is_done(), "{step:?}");
    }
}

#[test]
fn a_submitted_search_and_an_opened_match_both_complete_the_search_step() {
    for (query, opens) in [("Everyday", true), ("zzzz", false)] {
        let (_scratch, mut stage) = Stage::at_step(TutorialStep::Search, FULL);
        stage.guide(TutorialAction::Show);
        stage.frame(vec![Event::Text(query.to_owned())]);
        stage.wait("search", |studio| {
            let session = studio.session.as_ref().unwrap();
            let key = crate::state::search_key(session, &session.panes.search);
            studio.background.search.exact(&key).is_some()
        });
        assert!(!stage.is_done(), "{query}");
        stage.keys(&[Key::Enter]);
        assert_eq!(stage.app.studio.section != Section::Search, opens);
        assert!(stage.is_done(), "{query}");
    }
}

#[test]
fn the_arrows_and_enter_act_where_show_me_puts_the_keyboard() {
    for size in [FULL, NARROW] {
        for step in [TutorialStep::Patches, TutorialStep::Policies] {
            let (_scratch, mut stage) = Stage::at_step(step, size);
            stage.guide(TutorialAction::Show);
            assert_eq!(stage.app.studio.pane, Pane::Sidebar);
            assert!(!stage.is_done());
            stage.keys(&[Key::ArrowDown, Key::Enter]);
            let kind = session(&mut stage.app.studio)
                .selected()
                .map(AnyEntityId::kind);
            let wanted = match step {
                TutorialStep::Patches => SymbolKind::SoftwarePatch,
                _ => SymbolKind::Policy,
            };
            assert_eq!(kind, Some(wanted));
            assert!(stage.is_done(), "{step:?}");
        }
    }
}

#[test]
fn the_card_stays_off_the_open_view_as_list_and_names_the_keys_of_the_system() {
    use egui::os::OperatingSystem;
    for (size, os, key) in [
        (FULL, OperatingSystem::Mac, "Cmd+Enter"),
        (NARROW, OperatingSystem::Nix, "Ctrl+Enter"),
    ] {
        let (_scratch, mut stage) = Stage::at_step(TutorialStep::ViewAs, size);
        stage.ctx.set_os(os);
        stage.guide(TutorialAction::Show);
        let list = stage
            .ctx
            .memory(|memory| memory.area_rect(views::view_popup()));
        let (list, card) = (list.unwrap(), stage.card());
        assert!(!list.intersects(card), "{list:?}{card:?}");
        let hint = hint(&stage.ctx);
        assert!(hint.contains(key) && stage.shows(&hint), "{hint}");
    }
}
