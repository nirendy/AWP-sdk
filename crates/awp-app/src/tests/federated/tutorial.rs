use super::journey::copied_example;
use super::*;
use crate::commands::Command;
use crate::guidance::{HelpAction, TOUR};
use crate::layout::Showing;
use crate::tabs::Page;
use awp_ui::{
    Anchor, Setting, SettingsAction, TutorialAction, TutorialStep, tr_delivery, tr_relations,
    tr_tutorial, tutorial_card_id,
};
use egui::StrokeKind;

pub(super) const NARROW: Vec2 = Vec2::new(760.0, 620.0);
pub(super) const FULL: Vec2 = Vec2::new(1440.0, 900.0);

fn rings(shape: &Shape, found: &mut Vec<Rect>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|shape| rings(shape, found)),
        Shape::Rect(shape) => {
            let is_ring = shape.stroke.width == 4.0 && shape.stroke_kind == StrokeKind::Outside;
            found.extend(is_ring.then_some(shape.rect));
        }
        _ => {}
    }
}

impl Stage {
    pub(super) fn tour(&self) -> &crate::tutorial::Tutorial {
        &self.app.studio.tutorial
    }

    pub(super) fn guide(&mut self, action: TutorialAction) {
        self.act(Action::Tutorial(action));
        for _ in 0..3 {
            self.frame(Vec::new());
        }
    }

    pub(super) fn at_step(step: TutorialStep, size: Vec2) -> (Scratch, Self) {
        let (scratch, mut stage) = copied_example();
        stage.size = size;
        stage.frame(Vec::new());
        stage.guide(TutorialAction::Start);
        stage.guide(TutorialAction::Go(step));
        (scratch, stage)
    }

    pub(super) fn is_done(&self) -> bool {
        let tour = self.tour();
        tour.done.contains(&tour.step)
    }

    pub(super) fn spotlights(&mut self) -> Vec<Rect> {
        self.time += 0.05;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            ..Default::default()
        };
        let output = self.ctx.run_ui(input, |ui| self.app.show(ui));
        let mut found = Vec::new();
        for clipped in &output.shapes {
            rings(&clipped.shape, &mut found);
        }
        output.drop_without_applying_deltas();
        found
    }

    pub(super) fn check_card(&mut self) {
        let step = self.tour().step;
        let lit = self.spotlights();
        let card = self
            .ctx
            .memory(|memory| memory.area_rect(tutorial_card_id()));
        let card = card.unwrap();
        let screen = Rect::from_min_size(Pos2::ZERO, self.size);
        let room = self.app.studio.anchors.room;
        assert!(room.contains_rect(card), "{step:?}{card:?}{room:?}");
        assert!(!lit.is_empty(), "{step:?}");
        for hole in lit {
            assert!(screen.contains_rect(hole), "{step:?}{hole:?}");
            let shared = hole.intersect(card);
            assert!(!shared.is_positive(), "{step:?}{hole:?}{card:?}");
            assert!(hole.height() > 20.0 && hole.width() > 20.0, "{step:?}");
        }
    }

    pub(super) fn sort_by_priority(&mut self) {
        let texts = self.painted(Vec::new());
        let title = tr_relations!(sort_priority);
        let button = texts.iter().find(|(shown, _)| shown == title);
        self.click(button.unwrap().1.center());
    }
}

fn listed_section(step: TutorialStep) -> Option<Section> {
    Some(match step {
        TutorialStep::Surfaces => Section::Surfaces,
        TutorialStep::Patches => Section::SoftwarePatches,
        TutorialStep::Policies => Section::Policies,
        TutorialStep::Reasons => Section::Tenets,
        TutorialStep::Projects => Section::Projects,
        _ => return None,
    })
}

#[test]
fn every_entry_point_opens_the_tour_and_none_opens_it_unasked() {
    let (_scratch, mut stage) = copied_example();
    stage.size = FULL;
    stage.frame(Vec::new());
    assert!(!stage.tour().is_open);
    stage.keys(&[Key::F1]);
    assert!(stage.tour().is_open);
    stage.keys(&[Key::F1]);
    assert!(!stage.tour().is_open);

    let anchors = stage.app.studio.anchors;
    let [search, more] = [Anchor::SearchButton, Anchor::MoreMenu].map(|item| anchors.get(item));
    let gap = Rect::from_two_pos(search.unwrap().right_center(), more.unwrap().left_center());
    stage.click(gap.center());
    assert!(stage.tour().is_open);
    stage.click(gap.center());
    assert!(!stage.tour().is_open);

    stage.click(more.unwrap().center());
    stage.press_text(tr_tutorial!(menu));
    assert!(stage.tour().is_open);
    stage.guide(TutorialAction::Go(TutorialStep::Tabs));
    stage.guide(TutorialAction::Close);
    for (name, step) in [
        (tr_tutorial!(start), TutorialStep::Tabs),
        (tr_tutorial!(restart), TutorialStep::Places),
    ] {
        stage.chord(Modifiers::COMMAND, Key::P);
        stage.frame(vec![Event::Text(name.to_owned())]);
        stage.keys(&[Key::Enter]);
        assert!(stage.tour().is_open);
        assert_eq!(stage.tour().step, step);
        stage.guide(TutorialAction::Close);
    }
    stage.chord(Modifiers::COMMAND, Key::Comma);
    stage.press_text(tr_tutorial!(setting_start));
    assert!(stage.tour().is_open);
}

#[test]
fn the_card_never_covers_its_target_in_any_step_or_window() {
    for size in [FULL, Vec2::new(1000.0, 700.0), NARROW] {
        let (_scratch, mut stage) = Stage::at_step(TutorialStep::Places, size);
        for &step in TOUR {
            stage.guide(TutorialAction::Go(step));
            stage.check_card();
            stage.guide(TutorialAction::Show);
            stage.check_card();
            stage.guide(TutorialAction::Go(step));
        }
    }
    let (_scratch, mut stage) = Stage::at_step(TutorialStep::Surfaces, FULL);
    stage.act(Action::Toggle(Pane::Inspector));
    stage.guide(TutorialAction::Show);
    stage.check_card();
    let sidebar = stage.app.studio.anchors.get(Anchor::SidebarTree).unwrap();
    let card = stage
        .ctx
        .memory(|memory| memory.area_rect(tutorial_card_id()));
    let card = card.unwrap();
    assert!(!card.intersects(sidebar));
    let texts = stage.painted(Vec::new());
    let tab = texts
        .iter()
        .rfind(|(text, _)| text == CenterTab::Visual.title());
    assert!(!card.intersects(tab.unwrap().1));
}

#[test]
fn next_back_and_the_numbers_move_through_the_steps() {
    let (_scratch, mut stage) = Stage::at_step(TutorialStep::Places, FULL);
    for step in &TOUR[1..] {
        stage.press_text(tr_tutorial!(next));
        assert_eq!(stage.tour().step, *step);
        assert!(stage.shows(&step.title()));
    }
    stage.press_text(tr_tutorial!(back));
    assert_eq!(stage.tour().step, TutorialStep::Search);
    stage.press_text("4");
    assert_eq!(stage.tour().step, TutorialStep::ViewAs);
}

#[test]
fn a_real_action_completes_each_step_and_a_demonstration_does_not() {
    for &step in TOUR {
        let (_scratch, mut stage) = Stage::at_step(step, FULL);
        stage.guide(TutorialAction::Show);
        stage.frame(Vec::new());
        assert!(!stage.is_done(), "{step:?}");
        match step {
            TutorialStep::Places => stage.chord(Modifiers::COMMAND, Key::Num5),
            TutorialStep::Delivery => stage.keys(&[Key::ArrowDown]),
            TutorialStep::Details => stage.keys(&[Key::Space]),
            TutorialStep::ViewAs => {
                stage.frame(vec![Event::Text("everyday".to_owned())]);
                stage.keys(&[Key::Enter]);
            }
            TutorialStep::Surfaces => stage.keys(&[Key::ArrowDown]),
            TutorialStep::Patches => stage.press_text(tr_delivery!(external_skills)),
            TutorialStep::Policies => {
                stage.act(Action::Section(Section::Skills));
                stage.frame(Vec::new());
                assert!(!stage.is_done());
                stage.press_text(tr_relations!(policies));
            }
            TutorialStep::Reasons => stage.sort_by_priority(),
            TutorialStep::Projects => stage.keys(&[Key::ArrowDown, Key::Enter]),
            TutorialStep::Tabs => stage.chord(Modifiers::CTRL, Key::Tab),
            TutorialStep::Search => {
                stage.chord(Modifiers::COMMAND, Key::P);
                assert!(!stage.shows(tr_tutorial!(try_now)));
                stage.keys(&[Key::Escape]);
                assert!(stage.tour().is_open);
            }
            TutorialStep::Workspace => stage.chord(Modifiers::COMMAND, Key::Comma),
        }
        stage.frame(Vec::new());
        assert!(stage.is_done(), "{step:?}");
        assert!(stage.shows(tr_tutorial!(done)));
        assert_eq!(stage.tour().step, step);
    }
}

#[test]
fn show_me_clears_a_filter_only_when_it_hides_the_page() {
    for size in [FULL, NARROW] {
        let (_scratch, mut stage) = Stage::at_step(TutorialStep::Places, size);
        let first = stage.app.studio.section.place();
        stage.press_text(tr_tutorial!(show));
        assert_ne!(stage.app.studio.section.place(), first);
        let mut cleared = Vec::new();
        for step in &TOUR[1..] {
            let snapshot = session(&mut stage.app.studio).snapshot.clone();
            let archive = snapshot
                .projects
                .iter()
                .find(|item| item.id.as_str().ends_with("archive"));
            let archive = Subject::Scope(Scope::Project(archive.unwrap().id.clone()));
            let filter = Filter::new([archive], Default::default(), &snapshot);
            stage.act(Action::Filter(filter.clone()));
            stage.guide(TutorialAction::Go(*step));
            stage.press_text(tr_tutorial!(show));
            stage.frame(Vec::new());
            let studio = &stage.app.studio;
            assert!(studio.tutorial.is_on_page(studio), "{step:?}");
            if *step == TutorialStep::ViewAs {
                assert!(egui::Popup::is_id_open(&stage.ctx, views::view_popup()));
                assert_eq!(studio.filter, filter);
                stage.keys(&[Key::Escape]);
                assert!(stage.tour().is_open);
                continue;
            }
            assert!(studio.filter.is_open() || studio.filter == filter);
            if studio.filter.is_open() {
                cleared.push(*step);
            }
            if let Some(section) = listed_section(*step) {
                let session = studio.session.as_ref().unwrap();
                let hidden = views::listed_count(session, section, &filter).0 == 0;
                assert_eq!(studio.filter.is_open(), hidden, "{step:?}");
            }
            match step {
                TutorialStep::Details => {
                    assert!(studio.shows_delivery());
                    let is_docked = studio.layout.showing(Pane::Inspector) == Showing::Docked;
                    assert_eq!(is_docked, size == FULL);
                }
                TutorialStep::Tabs => assert!(studio.tabs.beside.is_some()),
                TutorialStep::Workspace => assert_eq!(studio.section, Section::Sources),
                _ => {}
            }
        }
        assert!(!cleared.is_empty() && cleared.len() < 6, "{cleared:?}");
    }
}

#[test]
fn controls_stay_live_inside_and_outside_the_spotlight() {
    let (_scratch, mut stage) = Stage::at_step(TutorialStep::Places, FULL);
    let list = stage.app.studio.anchors.get(Anchor::PlacesList).unwrap();
    let rows = stage.painted(Vec::new());
    let row = rows
        .iter()
        .find(|(label, rect)| label == Place::Reasons.title() && list.contains(rect.center()));
    stage.click(row.unwrap().1.center());
    assert_eq!(stage.app.studio.section.place(), Place::Reasons);
    assert!(stage.is_done());
    let button = stage.app.studio.anchors.get(Anchor::WorkspaceButton);
    stage.click(button.unwrap().left_center() + Vec2::new(12.0, 0.0));
    assert_eq!(stage.app.studio.section, Section::Sources);
    assert!(stage.tour().is_open);
}

#[test]
fn escape_unwinds_one_layer_at_a_time_and_keeps_edits_and_tabs() {
    let (_scratch, mut stage) = copied_example();
    stage.size = FULL;
    stage.open_everyday();
    stage.act(Action::Keep);
    stage.append("global.md", "Edited");
    stage.keys(&[Key::F1]);
    let tabs: Vec<Page> = stage
        .app
        .studio
        .tabs
        .all
        .iter()
        .map(|tab| tab.page.clone())
        .collect();
    let here = stage.app.studio.here();
    stage.keys(&[Key::Space]);
    assert!(stage.app.studio.peek);
    stage.keys(&[Key::Escape]);
    assert!(!stage.app.studio.peek && stage.tour().is_open);
    stage.keys(&[Key::Escape]);
    assert!(!stage.tour().is_open);
    let studio = &stage.app.studio;
    let after: Vec<Page> = studio.tabs.all.iter().map(|tab| tab.page.clone()).collect();
    assert_eq!((after, studio.here()), (tabs, here));
    assert_eq!(stage.dirty(), ids(&["global.md"]));
}

#[test]
fn an_editor_keeps_f1_and_its_first_escape() {
    let (_scratch, mut stage) = copied_example();
    stage.size = FULL;
    stage.guide(TutorialAction::Start);
    stage.act(Action::Tab(CenterTab::Source));
    stage.show("global.md");
    stage.act(Action::Focus(Pane::Workbench));
    stage.keys(&[Key::Enter]);
    stage.frame(Vec::new());
    assert!(stage.ctx.text_edit_focused());
    stage.keys(&[Key::F1]);
    assert!(stage.tour().is_open);
    stage.keys(&[Key::Escape]);
    assert!(stage.tour().is_open && !stage.ctx.text_edit_focused());
    stage.keys(&[Key::Escape]);
    assert!(!stage.tour().is_open);
}

#[test]
fn a_narrow_window_opens_the_drawer_of_a_step_and_puts_it_away() {
    let (_scratch, mut stage) = Stage::at_step(TutorialStep::Places, NARROW);
    let showing = |stage: &Stage, pane| stage.app.studio.layout.showing(pane);
    assert_eq!(showing(&stage, Pane::Sidebar), Showing::Drawer);
    stage.guide(TutorialAction::Go(TutorialStep::Tabs));
    assert_eq!(showing(&stage, Pane::Sidebar), Showing::Hidden);
    stage.guide(TutorialAction::Go(TutorialStep::Policies));
    stage.guide(TutorialAction::Show);
    assert_eq!(showing(&stage, Pane::Sidebar), Showing::Drawer);
    stage.guide(TutorialAction::Close);
    assert_eq!(showing(&stage, Pane::Sidebar), Showing::Hidden);
    assert_eq!(stage.app.studio.pane, Pane::Workbench);

    stage.size = FULL;
    stage.frame(Vec::new());
    stage.act(Action::Toggle(Pane::Sidebar));
    stage.guide(TutorialAction::Restart);
    assert_eq!(showing(&stage, Pane::Sidebar), Showing::Docked);
    stage.guide(TutorialAction::Go(TutorialStep::Tabs));
    assert_eq!(showing(&stage, Pane::Sidebar), Showing::Hidden);
}

#[test]
fn only_finish_records_completion_and_an_older_file_still_loads() {
    let (scratch, _) = copied_example();
    let path = scratch.0.join("config/settings.conf");
    write(
        &path,
        "theme=nord\ntext_scale_pct=110\nkeymap_preset=vim\nrestore_session=false\n",
    );
    let old = Settings::load(&path).preferences;
    assert_eq!((old.theme, old.text_scale_pct), (ThemeKind::Nord, 110));
    assert!(!old.restore_session && !old.tutorial_completed);

    let mut stage = Stage::open(scratch.0.join("delivery.yaml"), Some(path.clone()));
    stage.settle();
    assert!(!stage.tour().is_open);
    let is_completed = || Settings::load(&path).preferences.tutorial_completed;
    stage.guide(TutorialAction::Start);
    stage.guide(TutorialAction::Go(TutorialStep::Workspace));
    stage.guide(TutorialAction::Close);
    assert!(!is_completed());
    stage.guide(TutorialAction::Start);
    assert_eq!(stage.tour().step, TutorialStep::Workspace);
    stage.press_text(tr_tutorial!(finish));
    assert!(!stage.tour().is_open && is_completed());
    stage.act(Action::Section(Section::Settings));
    assert!(stage.shows(tr_tutorial!(completed)));
    stage.act(Action::Settings(SettingsAction::Reset(Setting::Tutorial)));
    assert!(!is_completed());
    stage.guide(TutorialAction::Start);
    assert_eq!(stage.tour().step, TutorialStep::Places);
}

#[test]
fn tab_reaches_a_glossary_word_and_escape_returns_focus_to_it() {
    let (step, line, term) = TOUR
        .iter()
        .find_map(|&step| {
            let lesson = step.lesson();
            let (_, term) = awp_ui::Concept::mentions(&lesson.what).next()?;
            Some((step, lesson.what, term))
        })
        .unwrap();
    let (_scratch, mut stage) = Stage::at_step(step, FULL);
    let paragraph = stage
        .painted(Vec::new())
        .into_iter()
        .find(|(text, _)| *text == line)
        .unwrap()
        .1;
    let mut seen = std::collections::HashSet::new();
    let word = loop {
        stage.keys(&[Key::Tab]);
        let id = stage.ctx.memory(|memory| memory.focused()).unwrap();
        assert!(seen.insert(id), "Tab cycled before reaching {term:?}");
        let widget = stage.ctx.read_response(id).unwrap();
        if widget.layer_id.id == tutorial_card_id() && paragraph.contains(widget.rect.center()) {
            break id;
        }
    };
    stage.keys(&[Key::Enter]);
    assert!(stage.shows(term.text().1));
    stage.keys(&[Key::Escape]);
    assert!(!stage.shows(term.text().1));
    assert_eq!(stage.ctx.memory(|memory| memory.focused()), Some(word));
}

impl Stage {
    fn turn_page(&mut self, modifiers: Modifiers) -> TutorialStep {
        let key = |pressed| Event::Key {
            key: Key::F7,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        self.frame(vec![key(true)]);
        self.frame(vec![key(false)]);
        self.tour().step
    }
}

#[test]
fn page_keys_follow_history_with_a_drawer_open_and_return_from_a_lookup_jump() {
    const BACK: Modifiers = Modifiers::SHIFT;
    const NEXT: Modifiers = Modifiers::NONE;
    let (_scratch, mut stage) = Stage::at_step(TutorialStep::Places, NARROW);
    let sidebar = stage.app.studio.layout.showing(Pane::Sidebar);
    assert_eq!(sidebar, Showing::Drawer);
    assert_eq!(stage.turn_page(NEXT), TutorialStep::Delivery);
    assert_eq!(stage.turn_page(BACK), TutorialStep::Places);

    stage.guide(TutorialAction::Go(TutorialStep::Tabs));
    stage.guide(TutorialAction::Find);
    let movement = HelpAction::Command(Command::Move);
    stage.guide(TutorialAction::ChooseHelp(movement.key()));
    assert_eq!(stage.tour().step, TutorialStep::Delivery);
    assert_eq!(stage.turn_page(BACK), TutorialStep::Tabs);
    assert_eq!(stage.turn_page(NEXT), TutorialStep::Delivery);
}

#[test]
fn escape_closes_a_definition_before_the_drawer_and_the_drawer_before_the_tour() {
    let (_scratch, mut stage) = Stage::at_step(TutorialStep::Places, NARROW);
    let sidebar = |stage: &Stage| stage.app.studio.layout.showing(Pane::Sidebar);
    let lesson = TutorialStep::Places.lesson();
    let definition = lesson.concepts()[0].text().1;
    let texts = stage.painted(Vec::new());
    let line = texts.iter().find(|(text, _)| *text == lesson.what);
    let paragraph = line.unwrap().1;
    let is_on_word = |stage: &Stage| {
        let id = stage.ctx.memory(|memory| memory.focused());
        let widget = id.and_then(|id| stage.ctx.read_response(id));
        widget.is_some_and(|widget| paragraph.contains(widget.rect.center()))
    };
    for _ in 0..100 {
        if is_on_word(&stage) {
            break;
        }
        stage.keys(&[Key::Tab]);
    }
    stage.keys(&[Key::Enter]);
    assert!(stage.shows(definition));
    stage.keys(&[Key::Escape]);
    assert!(!stage.shows(definition) && is_on_word(&stage));
    assert_eq!(sidebar(&stage), Showing::Drawer);
    for _ in 0..2 {
        assert!(stage.tour().is_open);
        stage.keys(&[Key::Escape]);
    }
    assert_eq!(sidebar(&stage), Showing::Hidden);
    assert!(stage.tour().is_open);
    stage.keys(&[Key::Escape]);
    assert!(!stage.tour().is_open);
}
