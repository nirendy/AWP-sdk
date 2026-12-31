use super::journey::copied_example;
use super::tutorial::{FULL, NARROW};
use super::*;
use crate::commands::Command;
use crate::guidance::{HelpAction, TOUR};
use crate::layout::Showing;
use awp_ui::{
    Anchor, SettingsAction, TutorialAction, TutorialStep, tr_delivery, tr_tutorial,
    tutorial_card_id,
};
use egui::{LayerId, Order};

const SMALLEST: Vec2 = Vec2::new(480.0, 420.0);

impl Stage {
    fn search_for(&mut self, query: &str) {
        self.app.studio.tutorial.search.reset();
        self.guide(TutorialAction::Find);
        self.frame(vec![Event::Text(query.to_owned())]);
        self.frame(Vec::new());
        self.frame(Vec::new());
        assert_eq!(self.tour().search.query, query);
    }

    fn place_of(&mut self, text: &str) -> Rect {
        self.frame(Vec::new());
        let texts = self.painted(Vec::new());
        let found = texts.iter().rfind(|(shown, _)| shown == text);
        found.unwrap_or_else(|| panic!("{text}{texts:?}")).1
    }

    fn unclipped(&mut self, text: &str) -> Option<Rect> {
        self.time += 0.05;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            ..Default::default()
        };
        let output = self.ctx.run_ui(input, |ui| self.app.show(ui));
        let mut found = None;
        for clipped in &output.shapes {
            let mut texts = Vec::new();
            collect(&clipped.shape, &mut texts);
            let area = clipped.clip_rect.expand(0.5);
            let whole = texts
                .into_iter()
                .rfind(|(shown, place)| shown == text && area.contains_rect(*place));
            found = whole.map(|(_, place)| place).or(found);
        }
        output.drop_without_applying_deltas();
        found
    }

    fn card_area(&self) -> Rect {
        let id = tutorial_card_id();
        self.ctx.memory(|memory| memory.area_rect(id)).unwrap()
    }

    fn card_controls(&self) -> Vec<(egui::Id, Rect)> {
        let card = LayerId::new(Order::Foreground, tutorial_card_id());
        self.ctx.viewport(|viewport| {
            let widgets = viewport.prev_pass.widgets.get_layer(card);
            let controls = widgets.filter(|widget| widget.enabled && widget.sense.is_focusable());
            controls
                .map(|widget| (widget.id, widget.interact_rect))
                .collect()
        })
    }

    fn shows_palette(&mut self) -> bool {
        self.shows(tr!(command_palette_keys))
    }

    fn wants_repaint(&mut self) -> bool {
        self.time += 0.05;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            ..Default::default()
        };
        let output = self.ctx.run_ui(input, |ui| self.app.show(ui));
        let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        output.drop_without_applying_deltas();
        delay.is_zero()
    }

    fn choose_help(&mut self, target: HelpAction) {
        self.guide(TutorialAction::Find);
        self.guide(TutorialAction::ChooseHelp(target.key()));
        self.keys(&[Key::F24]);
    }
}

#[test]
fn lookup_keeps_a_complete_result_visible_at_supported_zoom() {
    for size in [NARROW / 2.0, NARROW / 3.0, SMALLEST] {
        let (_scratch, mut stage) = Stage::at_step(TutorialStep::Places, size);
        stage.search_for("f12");
        let result = stage.unclipped(Command::Source.label());
        let result = result.unwrap_or_else(|| panic!("{size:?}"));
        let field = stage.place_of("f12");
        let card = stage.card_area();
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        assert!(screen.contains_rect(card), "{size:?}{card:?}");
        assert!(card.contains_rect(result), "{size:?}{result:?}{card:?}");
        assert!(
            result.top() >= field.bottom(),
            "{size:?}{result:?}{field:?}"
        );
        stage.click(result.center());
        assert!(!stage.tour().lookup, "{size:?}");
    }
}

#[test]
fn unchanged_card_measurements_stop_requesting_repaints() {
    for size in [SMALLEST, NARROW / 2.0] {
        let (_scratch, mut stage) = Stage::at_step(TutorialStep::Places, size);
        for &step in TOUR {
            stage.guide(TutorialAction::Go(step));
            for _ in 0..20 {
                stage.frame(Vec::new());
            }
            assert!(!stage.wants_repaint(), "{size:?}{step:?}");
        }
        stage.search_for("profile");
        for _ in 0..20 {
            stage.frame(Vec::new());
        }
        assert!(!stage.wants_repaint(), "{size:?}");
    }
}

#[test]
fn view_picker_and_card_remain_accessible_at_minimum_size() {
    for size in [SMALLEST, NARROW * 0.8, NARROW] {
        let (_scratch, mut stage) = Stage::at_step(TutorialStep::ViewAs, size);
        stage.press_text(tr_tutorial!(show));
        for _ in 0..3 {
            stage.frame(Vec::new());
        }
        let list = stage
            .ctx
            .memory(|memory| memory.area_rect(views::view_popup()));
        let (list, card) = (list.unwrap(), stage.card_area());
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        assert!(screen.contains_rect(list), "{size:?}{list:?}");
        assert!(screen.contains_rect(card), "{size:?}{card:?}");
        assert!(!list.intersects(card), "{size:?}{list:?}{card:?}");
        let next = stage.place_of(tr_tutorial!(next));
        assert!(card.contains_rect(next), "{size:?}{next:?}{card:?}");
        stage.keys(&[Key::ArrowDown, Key::Enter]);
        assert!(stage.is_done(), "{size:?}");
    }
}

#[test]
fn lookup_auto_focuses_blocks_page_keys_and_supports_arrow_enter() {
    let (_scratch, mut stage) = copied_example();
    stage.size = FULL;
    stage.act(Action::Settings(SettingsAction::Vim(true)));
    stage.frame(Vec::new());
    stage.open_everyday();
    stage.act(Action::Keep);
    stage.guide(TutorialAction::Start);
    stage.guide(TutorialAction::Lookup);
    let state = |stage: &mut Stage| {
        let studio = &stage.app.studio;
        let here = (studio.here(), studio.tabs.all.len(), studio.peek);
        (here, studio.pane, stage.row())
    };
    let before = state(&mut stage);
    assert!(stage.ctx.text_edit_focused());
    for query in ["what if", "skill patch"] {
        for letter in query.chars() {
            let key = match letter {
                ' ' => Key::Space,
                _ => Key::from_name(&letter.to_uppercase().to_string()).unwrap(),
            };
            let key = Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            stage.frame(vec![key, Event::Text(letter.to_string())]);
        }
        assert_eq!(stage.tour().search.query, query);
        assert_eq!(state(&mut stage), before);
        stage.chord(Modifiers::COMMAND, Key::W);
        assert_eq!(state(&mut stage), before);
        stage.guide(TutorialAction::Lookup);
        stage.guide(TutorialAction::Lookup);
        assert!(stage.tour().lookup && stage.ctx.text_edit_focused());
    }

    stage.frame(vec![Event::Text("pane".to_owned())]);
    stage.keys(&[Key::Escape]);
    assert!(stage.tour().lookup && !stage.ctx.text_edit_focused());
    let keys = [Key::Space, Key::J, Key::K, Key::H, Key::L, Key::ArrowDown];
    stage.keys(&keys);
    assert_eq!(stage.tour().search.selected, 1);
    stage.keys(&[Key::ArrowUp]);
    assert_eq!(state(&mut stage), before);
    stage.keys(&[Key::Escape]);
    assert!(stage.tour().is_open && !stage.tour().lookup);
    stage.keys(&[Key::Escape]);
    assert!(!stage.tour().is_open);

    stage.search_for(Section::Guards.title());
    let hits = |stage: &mut Stage| {
        let texts = stage.painted(Vec::new());
        let card = stage.card_area();
        let headings = [
            tr_tutorial!(lessons),
            tr_tutorial!(product_terms),
            tr_tutorial!(commands),
        ];
        let shown = texts.into_iter().filter(|(_, rect)| card.intersects(*rect));
        shown
            .filter(|(text, _)| headings.contains(&text.as_str()))
            .count()
    };
    assert_eq!(hits(&mut stage), 0);
    stage.keys(&[Key::Enter]);
    assert_eq!(stage.app.studio.section, Section::Guards);
    assert!(stage.tour().is_open && !stage.tour().lookup);

    stage.search_for("pane");
    assert_eq!(stage.tour().search.selected, 0);
    stage.keys(&[Key::ArrowDown, Key::ArrowDown]);
    assert_eq!(stage.tour().search.selected, 2);
    stage.guide(TutorialAction::Restart);
    assert!(!stage.tour().lookup);
    stage.guide(TutorialAction::Lookup);
    let search = &stage.tour().search;
    assert_eq!((search.query.as_str(), search.selected), ("", 0));
    stage.keys(&[Key::ArrowDown, Key::Enter]);
    assert_eq!(stage.tour().step, TutorialStep::Delivery);
    assert!(!stage.tour().lookup);
}

#[test]
fn lookup_keeps_f12_results_while_typing_and_escape_unwinds_focus() {
    let (_scratch, mut stage) = Stage::at_step(TutorialStep::Places, FULL);
    let here = stage.app.studio.here();
    stage.search_for("f12");
    assert!(stage.ctx.text_edit_focused());
    for command in [Command::Source, Command::Uses, Command::PeekUses] {
        assert!(stage.shows(command.label()), "{command:?}");
    }
    stage.keys(&[Key::F12]);
    assert_eq!(stage.app.studio.here(), here);
    stage.keys(&[Key::Escape]);
    assert!(stage.tour().lookup && !stage.ctx.text_edit_focused());
    assert!(stage.shows(Command::Source.label()));
    stage.keys(&[Key::Escape]);
    assert!(stage.tour().is_open && !stage.tour().lookup);
    stage.guide(TutorialAction::Lookup);
    assert!(stage.ctx.text_edit_focused());
    stage.frame(vec![Event::Text("save".to_owned())]);
    assert_eq!(stage.tour().search.query, "save");
    stage.keys(&[Key::F1]);
    assert!(!stage.tour().is_open);
}

#[test]
fn lookup_links_preserve_progress_and_do_not_complete_exercises() {
    for (step, target) in [
        (
            TutorialStep::Policies,
            HelpAction::Section(Section::Policies),
        ),
        (
            TutorialStep::Projects,
            HelpAction::Section(Section::Projects),
        ),
        (TutorialStep::Places, HelpAction::Command(Command::Reasons)),
        (TutorialStep::Search, HelpAction::Command(Command::Palette)),
        (TutorialStep::Details, HelpAction::Command(Command::Details)),
    ] {
        let (_scratch, mut stage) = Stage::at_step(step, FULL);
        let earlier = TutorialStep::Tabs;
        stage.app.studio.tutorial.done.insert(earlier);
        stage.choose_help(target);
        assert!(!stage.is_done(), "{step:?}");
        assert!(stage.tour().done.contains(&earlier));
        assert_eq!(stage.tour().step, step);
        assert!(stage.tour().is_open && !stage.tour().lookup);
        match target {
            HelpAction::Section(section) => assert_eq!(stage.app.studio.section, section),
            HelpAction::Command(Command::Reasons) => {
                assert_eq!(stage.app.studio.section.place(), Place::Reasons);
            }
            HelpAction::Command(Command::Palette) => assert!(stage.shows_palette()),
            HelpAction::Command(_) => {
                let details = stage.app.studio.layout.showing(Pane::Inspector);
                assert_eq!(details, Showing::Hidden);
            }
        }
    }
    let (_scratch, mut stage) = Stage::at_step(TutorialStep::Tabs, FULL);
    stage.choose_help(HelpAction::Command(Command::Move));
    assert_eq!(stage.tour().step, TutorialStep::Delivery);
    assert!(!stage.tour().lookup && stage.tour().done.is_empty());

    stage.search_for("zzzz");
    stage.press_text(tr_tutorial!(open_palette));
    assert!(stage.shows_palette() && !stage.tour().lookup);
    stage.frame(vec![Event::Text(tr_tutorial!(lookup).to_owned())]);
    stage.keys(&[Key::Enter]);
    assert!(stage.tour().lookup && !stage.shows_palette());
    assert!(stage.ctx.text_edit_focused());
    stage.frame(vec![Event::Text("guard".to_owned())]);
    assert_eq!(stage.tour().search.query, "guard");
}

#[test]
fn view_as_requires_a_changed_receiver() {
    let (_scratch, mut stage) = Stage::at_step(TutorialStep::ViewAs, FULL);
    let choose = |stage: &mut Stage, name: &str| {
        stage.chord(Modifiers::COMMAND | Modifiers::SHIFT, Key::L);
        stage.frame(vec![Event::Text(name.to_owned())]);
        stage.keys(&[Key::Enter]);
    };
    choose(&mut stage, tr_delivery!(view_whole));
    assert!(!stage.is_done());
    choose(&mut stage, "everyday");
    assert!(stage.is_done());
    stage.app.studio.tutorial.done.clear();
    choose(&mut stage, "everyday");
    assert!(!stage.is_done());
    stage.press_text(tr_delivery!(owns));
    assert!(!stage.is_done());
}

#[test]
fn narrow_window_highlights_navigation_not_unrelated_page() {
    let steps = [
        TutorialStep::Surfaces,
        TutorialStep::Patches,
        TutorialStep::Policies,
        TutorialStep::Reasons,
        TutorialStep::Projects,
    ];
    let (_scratch, mut stage) = copied_example();
    stage.size = NARROW;
    stage.open_everyday();
    stage.guide(TutorialAction::Start);
    for step in steps {
        stage.guide(TutorialAction::Go(step));
        let toggle = stage.app.studio.anchors.get(Anchor::SidebarToggle);
        let page = stage.app.studio.anchors.get(Anchor::WorkbenchMain);
        let lit = stage.spotlights();
        assert_eq!(lit.len(), 1, "{step:?}{lit:?}");
        assert!(lit[0].contains_rect(toggle.unwrap()), "{step:?}{lit:?}");
        assert!(!lit[0].intersects(page.unwrap()), "{step:?}{lit:?}");
        stage.click(toggle.unwrap().center());
        stage.frame(Vec::new());
        assert_eq!(
            stage.app.studio.layout.showing(Pane::Sidebar),
            Showing::Drawer
        );
        let places = stage.app.studio.anchors.get(Anchor::PlacesList).unwrap();
        let lit = stage.spotlights();
        assert!(
            lit.iter().any(|hole| hole.contains_rect(places)),
            "{step:?}"
        );
        stage.keys(&[Key::Escape]);
        assert!(stage.tour().is_open);
    }
}

#[test]
fn escape_closes_narrow_details_drawer_before_tour() {
    let (_scratch, mut stage) = copied_example();
    stage.size = NARROW;
    stage.open_everyday();
    stage.guide(TutorialAction::Start);
    for (step, key, pane) in [
        (TutorialStep::Details, Key::I, Pane::Inspector),
        (TutorialStep::Tabs, Key::B, Pane::Sidebar),
    ] {
        stage.guide(TutorialAction::Go(step));
        stage.chord(Modifiers::COMMAND, key);
        let showing = |stage: &Stage| stage.app.studio.layout.showing(pane);
        assert_eq!(showing(&stage), Showing::Drawer);
        stage.keys(&[Key::Escape]);
        assert_eq!(showing(&stage), Showing::Hidden);
        assert!(stage.tour().is_open, "{step:?}");
    }
    stage.keys(&[Key::Escape]);
    assert!(!stage.tour().is_open);
}

#[test]
fn lookup_forgets_its_query_in_another_workspace() {
    let other = Scratch::starter();
    let mut studio = studio(&starter_path());
    let ask = |studio: &mut Studio| {
        let search = &mut studio.tutorial.search;
        search.query = "draft".to_owned();
        search.selected = 3;
    };
    ask(&mut studio);
    studio.finish_opening(load(&starter_path())).unwrap();
    assert_eq!(studio.tutorial.search.query, "draft");
    studio.finish_opening(load(&other.0)).unwrap();
    let search = &studio.tutorial.search;
    assert_eq!((search.query.as_str(), search.selected), ("", 0));
}

#[test]
fn a_shortcut_in_the_same_frame_never_changes_the_chosen_result() {
    let press = |(modifiers, key)| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    let (_scratch, mut stage) = Stage::at_step(TutorialStep::Places, FULL);
    for (query, section, step) in [
        ("open enter", Section::Settings, TutorialStep::Projects),
        ("guards", Section::Guards, TutorialStep::Places),
    ] {
        stage.guide(TutorialAction::Go(TutorialStep::Places));
        stage.act(Action::Section(Section::Skills));
        stage.search_for(query);
        let both = [
            (Modifiers::COMMAND, Key::Comma),
            (Modifiers::NONE, Key::Enter),
        ];
        stage.frame(both.map(press).to_vec());
        assert_eq!(stage.app.studio.section, section, "{query}");
        assert_eq!(stage.tour().step, step, "{query}");
        assert!(!stage.tour().lookup, "{query}");
    }
}

#[test]
fn an_open_view_picker_never_covers_the_card_in_a_zoomed_window() {
    for size in [NARROW / 2.0, NARROW / 3.0] {
        let (_scratch, mut stage) = Stage::at_step(TutorialStep::ViewAs, size);
        stage.guide(TutorialAction::Show);
        let list = stage
            .ctx
            .memory(|memory| memory.area_rect(views::view_popup()));
        let (list, card) = (list.unwrap(), stage.card_area());
        let screen = Rect::from_min_size(Pos2::ZERO, size).expand(0.5);
        assert!(screen.contains_rect(list), "{size:?}{list:?}");
        assert!(screen.contains_rect(card), "{size:?}{card:?}");
        assert!(!list.intersects(card), "{size:?}{list:?}{card:?}");
        let controls = stage.card_controls();
        for (index, (_, place)) in controls.iter().enumerate() {
            let mut before = controls[..index].iter();
            assert!(
                before.all(|(_, other)| !other.intersects(*place)),
                "{size:?}"
            );
            assert!(card.contains_rect(*place), "{size:?}{place:?}{card:?}");
            let hit = stage.ctx.layer_id_at(place.center());
            assert_eq!(hit.map(|layer| layer.id), Some(tutorial_card_id()));
        }
        stage.click(controls.last().unwrap().1.center());
        assert_eq!(stage.tour().step, TutorialStep::Surfaces, "{size:?}");
        stage.guide(TutorialAction::Go(TutorialStep::ViewAs));
        stage.guide(TutorialAction::Show);
        stage.keys(&[Key::ArrowDown, Key::Enter]);
        assert!(stage.is_done(), "{size:?}");
    }
}

#[test]
fn escape_unwinds_lookup_then_peek_then_the_tour() {
    for (modifiers, key) in [(Modifiers::NONE, Key::Space), (Modifiers::ALT, Key::F12)] {
        let (_scratch, mut stage) = copied_example();
        stage.size = FULL;
        stage.open_everyday();
        stage.guide(TutorialAction::Start);
        stage.chord(modifiers, key);
        let peeks = |stage: &Stage| stage.app.studio.peek || stage.app.studio.peeks_uses;
        assert!(peeks(&stage), "{key:?}");
        stage.chord(Modifiers::COMMAND, Key::P);
        stage.frame(vec![Event::Text(tr_tutorial!(lookup).to_owned())]);
        stage.keys(&[Key::Enter]);
        stage.frame(Vec::new());
        assert!(stage.tour().lookup && stage.ctx.text_edit_focused());
        for (lookup, peek, is_open) in [
            (true, true, true),
            (false, true, true),
            (false, false, true),
            (false, false, false),
        ] {
            stage.keys(&[Key::Escape]);
            let tour = stage.tour();
            let now = (tour.lookup, peeks(&stage), tour.is_open);
            assert_eq!(now, (lookup, peek, is_open), "{key:?}");
            assert!(!stage.ctx.text_edit_focused());
        }
    }
}

#[test]
fn undo_never_restores_a_query_that_lookup_forgot() {
    let other = Scratch::starter();
    let forgets: [fn(&mut Stage, &Path); 3] = [
        |stage, _| stage.guide(TutorialAction::Restart),
        |stage, _| {
            stage.guide(TutorialAction::Finish);
            stage.guide(TutorialAction::Restart);
        },
        |stage, other| {
            stage.act(Action::Open(other.to_owned()));
            stage.wait("workspace", |studio| studio.opening().is_none());
        },
    ];
    for forget in forgets {
        let (_scratch, mut stage) = Stage::at_step(TutorialStep::Places, FULL);
        stage.guide(TutorialAction::Find);
        stage.frame(vec![Event::Text("draft".to_owned())]);
        for _ in 0..40 {
            stage.frame(Vec::new());
        }
        assert_eq!(stage.tour().search.query, "draft");
        forget(&mut stage, &other.0);
        stage.guide(TutorialAction::Find);
        assert!(stage.ctx.text_edit_focused());
        assert_eq!(stage.tour().search.query, "");
        stage.chord(Modifiers::COMMAND, Key::Z);
        assert_eq!(stage.tour().search.query, "");
    }
}

#[test]
fn tab_stays_inside_lookup() {
    let (_scratch, mut stage) = Stage::at_step(TutorialStep::Places, FULL);
    stage.search_for("guards");
    let count = stage.card_controls().len();
    let focused = |stage: &Stage| stage.ctx.memory(|memory| memory.focused()).unwrap();
    let field = focused(&stage);
    for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
        let mut seen = std::collections::HashSet::new();
        for _ in 0..count {
            stage.chord(modifiers, Key::Tab);
            let here = focused(&stage);
            let inside = stage.card_controls().iter().any(|(id, _)| *id == here);
            assert!(inside, "{modifiers:?}{seen:?}");
            seen.insert(here);
        }
        assert_eq!((focused(&stage), seen.len()), (field, count));
    }
    let before = stage.app.studio.here();
    for _ in 0..7 {
        stage.chord(Modifiers::NONE, Key::Tab);
    }
    stage.keys(&[Key::Enter]);
    assert_ne!(stage.app.studio.section, Section::Sources);
    assert_eq!(stage.app.studio.here(), before);
}
