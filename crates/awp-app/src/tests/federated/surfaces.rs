use super::journey::{copied_example, copied_example_with};
use super::*;
use crate::scope::Relation;
use awp_ui::tr_relations;

const MORE: [&str; 5] = [
    "software_patches:·#·kept",
    "··-·id:·writing#software_patch/quiet-log",
    "····name:·Quiet",
    "····target_software:·Logger",
    "····why:·Noise",
];
const NOTED: [&str; 6] = [
    "overlap_rulings:·#·first",
    "··-·left:·global.md",
    "····right:·project.md",
    "····ruling:·later",
    "",
    "",
];

const COMMENTED: [&str; 10] = [
    "overlap_rulings:",
    "··-·left:·global.md",
    "····right:·project.md",
    "····ruling:·later",
    "··#·second",
    "··-·left:·publication-guide",
    "····right:·draft-guide",
    "····ruling:·later",
    "",
    "",
];
const LATE_PATCH: [&str; 7] = [
    "software_patches:",
    "··-·id:·writing#software_patch/quiet-log",
    "····name:·Quiet",
    "····target_software:·Logger",
    "····why:·Noise·in·the·log",
    "····review_by:·2026-01-01",
    "····status:·accepted",
];

fn overlaps(stage: &mut Stage) -> usize {
    let findings = &session(&mut stage.app.studio).surfaces().findings;
    let kind = SurfaceFindingKind::OverlapCandidate;
    findings.iter().filter(|item| item.kind == kind).count()
}

fn on_disk(scratch: &Scratch) -> String {
    scratch.read("delivery.yaml")
}

impl Stage {
    fn list_surfaces(&mut self) {
        self.size = Vec2::new(1440.0, 900.0);
        self.act(Action::Section(Section::Surfaces));
        self.act(Action::Tab(CenterTab::Visual));
        self.act(Action::Focus(Pane::Workbench));
        self.frame(Vec::new());
    }

    fn on(&mut self, today: &str) -> usize {
        self.app.studio.today = Some(today.to_owned());
        views::finding_count(&self.app.studio)
    }

    fn learn(&mut self) {
        self.wait("insights", |studio| {
            !studio.session.as_ref().unwrap().is_catching_up()
        });
    }
}

#[test]
fn a_ruling_changes_only_its_own_lines_and_settles_the_overlap_at_once() {
    let (scratch, mut stage) = copied_example_with(&MORE);
    let before = on_disk(&scratch);
    stage.list_surfaces();
    assert_eq!(overlaps(&mut stage), 1);
    stage.press_text(tr_relations!(intended_copy));
    assert_eq!(overlaps(&mut stage), 0);
    let ruled_session = session(&mut stage.app.studio);
    let analyzed = awp_workspace::analyze_surfaces(&ruled_session.snapshot);
    assert_eq!(*ruled_session.surfaces(), analyzed);
    let ruled = on_disk(&scratch);
    assert!(ruled.starts_with(&before) && ruled.contains("intended_copy"));
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 3);
    stage.learn();
    assert_eq!(overlaps(&mut stage), 0);
    let mut again = Stage::open(scratch.0.join("delivery.yaml"), None);
    again.settle();
    assert_eq!(overlaps(&mut again), 0);

    stage.press_text(tr_relations!(reopen));
    stage.learn();
    assert_eq!(overlaps(&mut stage), 1);
    let reopened = on_disk(&scratch);
    assert_eq!(reopened.matches(&spaced("-·left:")).count(), 1);
    assert_eq!(ruled.replace("intended_copy", "later"), reopened);
}

#[test]
fn a_ruling_that_would_lose_part_of_the_file_is_refused() {
    let (scratch, mut stage) = copied_example_with(&NOTED);
    let before = on_disk(&scratch);
    stage.list_surfaces();
    stage.press_text(tr_relations!(not_same));
    assert_eq!(on_disk(&scratch), before);
    assert_eq!(overlaps(&mut stage), 1);
    let notice = stage.app.studio.notice.clone().unwrap();
    assert_eq!(notice.tone(), Tone::Failure);
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 3);

    let path = scratch.0.join("delivery.yaml");
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();
    assert!(stage.shows(tr_relations!(rule_read_only)));
}

#[test]
fn the_usage_keys_follow_the_row_and_leave_a_text_editor_alone() {
    let (_scratch, mut stage) = copied_example();
    stage.size = Vec2::new(1440.0, 900.0);
    let snapshot = &session(&mut stage.app.studio).snapshot;
    let mut terms = snapshot.terms.iter();
    let term = terms.find(|item| item.symbol == "Draft").unwrap();
    let term = AnyEntityId::from(term.id.clone());
    select(&mut stage.app.studio, term.clone());
    stage.app.studio.pane = Pane::Workbench;
    stage.chord(Modifiers::SHIFT, Key::F12);
    assert_eq!(stage.app.studio.pane, Pane::Inspector);
    for title in [
        tr_relations!(explicit_links),
        tr_relations!(preferred_mentions),
        tr_relations!(avoided_words),
        tr_relations!(unclear_matches),
    ] {
        assert!(stage.shows(title), "{title}");
    }
    assert_eq!(
        stage.app.studio.pointed().id.unwrap().kind(),
        SymbolKind::Premise
    );
    stage.chord(Modifiers::ALT, Key::F12);
    assert!(stage.shows(&format!(
        tr_relations!(peek_uses_keys_fmt),
        source = stage.cap(crate::commands::Command::Source),
        uses = stage.cap(crate::commands::Command::Uses)
    )));
    stage.keys(&[Key::Escape]);
    assert!(!stage.app.studio.peeks_uses);
    stage.keys(&[Key::End, Key::F12]);
    let studio = &stage.app.studio;
    assert_eq!(studio.shown_tab(), CenterTab::Source);
    assert_eq!(studio.pane, Pane::Workbench);

    stage.keys(&[Key::Enter]);
    stage.frame(Vec::new());
    assert!(stage.ctx.text_edit_focused());
    let here = stage.app.studio.here();
    for modifiers in [Modifiers::NONE, Modifiers::SHIFT, Modifiers::ALT] {
        stage.chord(modifiers, Key::F12);
    }
    assert_eq!(stage.app.studio.here(), here);
    assert!(!stage.app.studio.peeks_uses && stage.ctx.text_edit_focused());
}

#[test]
fn a_late_review_and_a_doubted_bug_join_the_findings_of_the_view_they_concern() {
    let (_scratch, mut stage) = copied_example();
    let early = stage.on("2027-03-01");
    assert_eq!(stage.on("2027-03-02"), early + 2);
    stage.act(Action::Place(Place::Findings));
    for title in [
        tr_relations!(findings_surfaces),
        tr_relations!(findings_software),
        tr_relations!(findings_reviews),
    ] {
        assert!(stage.shows(title), "{title}");
    }
    let snapshot = &session(&mut stage.app.studio).snapshot;
    let harness = Subject::Harness("a".to_owned());
    let owned = Filter::new([harness], Relation::Owns, snapshot);
    stage.act(Action::Filter(owned));
    assert!(!stage.shows(tr_relations!(findings_software)));
    assert!(!stage.shows(tr_relations!(findings_reviews)));
    stage.act(Action::Filter(Filter::default()));

    stage.on("2027-01-01");
    assert!(!stage.shows(tr_relations!(findings_software)));
    let snapshot = &session(&mut stage.app.studio).snapshot;
    let bug = snapshot.premises[0].id.clone();
    stage.act(Action::Ui(UiEvent::Falsify(Some(bug))));
    assert_eq!(stage.on("2027-01-01"), early + 1);
    stage.act(Action::Section(Section::SoftwarePatches));
    stage.act(Action::Tab(CenterTab::Visual));
    assert!(stage.shows(tr_relations!(ready_to_retire)));
    assert!(stage.shows(tr_relations!(retire_what_if)));
}

#[test]
fn a_ruling_never_replaces_a_change_made_on_disk_after_the_file_was_opened() {
    let (scratch, mut stage) = copied_example();
    stage.list_surfaces();
    let path = scratch.0.join("delivery.yaml");
    let other = [
        "",
        "overlap_rulings:",
        "··-·left:·'publication-guide'",
        "····right:·'draft-guide'",
        "····ruling:·later",
        "····topic:·'publication-approval'",
        "····reason:·'Another·editor'",
        "",
    ];
    let changed = on_disk(&scratch) + &spaced(&other.join("\n")).replace('\'', "\"");
    write(&path, &changed);
    for _ in 0..2 {
        stage.press_text(tr_relations!(intended_copy));
        assert_eq!(on_disk(&scratch), changed);
        assert_eq!(overlaps(&mut stage), 1);
        let conflict = Notice::RuleFailed(tr_relations!(rule_conflict).to_owned());
        assert_eq!(stage.app.studio.notice, Some(conflict));
    }
    stage.act(Action::Refresh);
    stage.wait("refresh", |studio| !studio.is_syncing());
    stage.learn();
    stage.press_text(tr_relations!(intended_copy));
    assert_eq!(on_disk(&scratch), changed.replace("later", "intended_copy"));
    assert_eq!(overlaps(&mut stage), 0);
}

#[test]
fn a_comment_between_rulings_stays_beside_its_own_ruling() {
    let (scratch, mut stage) = copied_example_with(&COMMENTED);
    let before = on_disk(&scratch);
    stage.list_surfaces();
    stage.press_text(tr_relations!(not_same));
    assert_eq!(on_disk(&scratch), before);
    let refused = Notice::RuleFailed(tr_relations!(rule_unsupported).to_owned());
    assert_eq!(stage.app.studio.notice, Some(refused));
}

#[test]
fn a_patch_declared_in_the_workspace_file_opens_its_details_from_every_list() {
    let (_scratch, mut stage) = copied_example_with(&LATE_PATCH);
    stage.size = Vec2::new(1440.0, 900.0);
    stage.on("2026-06-01");
    let snapshot = &session(&mut stage.app.studio).snapshot;
    let mut patches = snapshot.software_patches.iter();
    let patch = patches.find(|item| item.span.is_none()).unwrap();
    let id = AnyEntityId::from(patch.id.clone());
    let why = patch.why.clone();
    let opens_details = |stage: &mut Stage| {
        assert_eq!(session(&mut stage.app.studio).selected(), Some(&id));
        assert_eq!(stage.app.studio.section, Section::SoftwarePatches);
        assert_eq!(stage.app.studio.shown_tab(), CenterTab::Visual);
        assert!(stage.shows(&why));
        assert!(!stage.shows(awp_ui::tr!(missing_scope)));
    };
    stage.act(Action::Place(Place::Findings));
    stage.app.studio.tab = CenterTab::Source;
    stage.frame(Vec::new());
    stage
        .app
        .studio
        .list
        .put(["software", id.as_str()].join("|"));
    stage.keys(&[Key::Enter]);
    opens_details(&mut stage);

    stage.act(Action::Section(Section::SoftwarePatches));
    stage.act(Action::Tab(CenterTab::Visual));
    stage.press_text("Quiet");
    opens_details(&mut stage);
}

#[test]
fn a_loadout_shows_only_the_skills_it_receives_from_a_shared_file() {
    let (_scratch, mut stage) = copied_example();
    let open = session(&mut stage.app.studio);
    let snapshot = &open.snapshot;
    let mut loadouts = snapshot.loadouts.iter();
    let review = loadouts.find(|item| item.symbol == "Review").unwrap();
    let review = Subject::Scope(Scope::Loadout(review.id.clone()));
    let received = Filter::new([review], Relation::Receives, snapshot);
    let shown = views::SurfaceFilter::new(snapshot, &received);
    let surfaces = open.surfaces().surfaces.iter();
    let skills = surfaces.filter(|item| item.id.contains("#skill:"));
    let skills = skills.filter(|item| shown.holds(item));
    let names: Vec<_> = skills.map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["ReviewDraft"]);
}

#[test]
fn a_skill_synced_beside_a_draft_stays_hidden_from_a_view_that_does_not_own_it() {
    let (scratch, mut stage) = copied_example();
    let harness = Subject::Harness("a".to_owned());
    let snapshot = &session(&mut stage.app.studio).snapshot;
    let owned = Filter::new([harness], Relation::Owns, snapshot);
    stage.act(Action::Filter(owned));
    stage.act(Action::Section(Section::Surfaces));
    stage.append("global.md", "Draft");
    stage.learn();
    let hides = |studio: &Studio, count| {
        let session = studio.session.as_ref().unwrap();
        let group = session.group(&GroupTarget::AllSurfaces);
        group.is_some_and(|group| group.hidden == count)
    };
    stage.wait("skills of others", |studio| hides(studio, 2));

    let stray = "\nskill·Stray·:·prompt·{\n··trigger·\"Stray\"\n··body·\"Stray\"\n}\n";
    let grown = scratch.read("delivery/writing.awp") + &spaced(stray);
    write(&scratch.0.join("delivery/writing.awp"), &grown);
    stage.act(Action::Refresh);
    stage.wait("sync", |studio| !studio.is_syncing());
    assert_eq!(stage.dirty(), ids(&["global.md"]));
    stage.learn();
    stage.wait("stray skill", |studio| hides(studio, 3));
}

#[test]
fn a_search_is_asked_again_for_new_text_but_not_for_new_insights() {
    let (_scratch, mut stage) = copied_example();
    let asked = |stage: &mut Stage| {
        let session = session(&mut stage.app.studio);
        let key = crate::state::search_key(session, &session.panes.search);
        (key, session.stamp())
    };
    stage.append("global.md", "Draft");
    let (drafted, before) = asked(&mut stage);
    stage.learn();
    let (learned, after) = asked(&mut stage);
    assert_eq!(before.text, after.text);
    assert_ne!(before.insights, after.insights);
    assert_eq!(drafted, learned);
    stage.append("global.md", "Again");
    assert_ne!(asked(&mut stage).0, learned);
}
