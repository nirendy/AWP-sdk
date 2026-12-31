use super::journey::copied_example;
use super::*;
use crate::session_store::{SessionStore, WorkspaceSession};
use awp_ui::Organize;
use eframe::App;

fn session_file(root: &Path, workspace: &Path) -> PathBuf {
    SessionStore::new(&root.join("config"), workspace)
        .unwrap()
        .path
}

fn stored(path: &Path) -> WorkspaceSession {
    WorkspaceSession::decode(&fs::read(path).unwrap()).unwrap()
}

fn opened_with_settings() -> (Scratch, PathBuf, Stage) {
    let (scratch, _) = copied_example();
    let workspace = scratch.0.join("delivery.yaml");
    let settings = scratch.0.join("config/settings.conf");
    let mut stage = Stage::open(workspace.clone(), Some(settings));
    stage.settle();
    (scratch, workspace, stage)
}

impl Stage {
    fn pin_first_project(&mut self) -> ProjectId {
        let project = &session(&mut self.app.studio).snapshot.projects[0];
        let project = project.id.clone();
        let pin = Organize::Pin(project.clone(), true);
        self.act(Action::Ui(UiEvent::Organize(pin)));
        self.frame(Vec::new());
        project
    }
}

#[test]
fn a_switch_of_workspace_first_saves_the_changes_of_the_previous_one() {
    let (scratch, workspace, mut stage) = opened_with_settings();
    let other = scratch.0.join("starter");
    copy(&starter_path(), &other);
    let project = stage.pin_first_project();
    stage.act(Action::Open(other));
    stage.settle();
    assert!(stage.app.studio.personal.pinned.is_empty());
    let saved = stored(&session_file(&scratch.0, &workspace));
    assert_eq!(saved.pinned_projects, std::slice::from_ref(&project));

    let alias = scratch.0.join("alias.yaml");
    std::os::unix::fs::symlink(&workspace, &alias).unwrap();
    for path in [workspace, alias] {
        stage.act(Action::Open(path));
        stage.settle();
        assert!(stage.app.studio.personal.pinned.contains(&project));
    }
}

#[test]
fn a_session_file_that_changed_since_it_was_read_is_never_replaced() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new();
    let open = || SessionStore::new(&scratch.0, &scratch.0).unwrap();
    let (mut ours, mut theirs) = (open(), open());
    let session = |ratio| WorkspaceSession {
        split_ratio: ratio,
        ..WorkspaceSession::default()
    };
    ours.load().unwrap();
    theirs.load().unwrap();
    ours.save(&session(0.2)).unwrap();
    assert!(theirs.save(&session(0.3)).is_err());
    ours.save(&session(0.4)).unwrap();
    assert_eq!(stored(&ours.path), session(0.4));
    let mode = fs::metadata(&ours.path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    theirs.load().unwrap();
    theirs.save(&session(0.5)).unwrap();
    assert!(ours.save(&session(0.6)).is_err());

    fs::write(&ours.path, "{").unwrap();
    assert!(theirs.save(&session(0.7)).is_err());
    assert!(theirs.load().is_err());
    assert!(theirs.save(&session(0.7)).is_err());
    assert_eq!(fs::read_to_string(&ours.path).unwrap(), "{");
}

#[test]
fn a_session_file_damaged_while_the_window_is_open_stays_and_is_reported() {
    let (scratch, workspace, mut stage) = opened_with_settings();
    let file = session_file(&scratch.0, &workspace);
    stage.pin_first_project();
    stage.app.on_exit();
    assert!(!stored(&file).pinned_projects.is_empty());
    fs::write(&file, "{").unwrap();
    stage.open_everyday();
    stage.app.on_exit();
    assert_eq!(fs::read_to_string(&file).unwrap(), "{");
    let notice = &stage.app.studio.notice;
    assert!(matches!(notice, Some(Notice::SessionFailed(_))));
}

#[test]
fn a_saved_session_always_finds_its_section_by_the_same_name() {
    use Section::*;
    let saved = [
        (Global, "global"),
        (Projects, "projects"),
        (Advisers, "advisers"),
        (Skills, "skills"),
        (Workflows, "workflows"),
        (Tenets, "tenets"),
        (Decisions, "decisions"),
        (Glossary, "glossary"),
        (Guards, "guards"),
        (Loadouts, "loadouts"),
        (Profiles, "profiles"),
        (Harnesses, "harnesses"),
        (Overlays, "overlays"),
        (Surfaces, "surfaces"),
        (SoftwarePatches, "software_patches"),
        (Documents, "documents"),
        (WhatIf, "what_if"),
        (Findings, "findings"),
        (Changes, "changes"),
        (Policies, "policies"),
        (Search, "search"),
        (Sources, "sources"),
        (Settings, "settings"),
    ];
    let tools = Place::Tools.sections().iter().copied();
    assert_eq!(Section::all().chain(tools).count(), saved.len());
    for (section, slug) in saved {
        assert_eq!(section.slug(), slug);
    }
}

#[test]
fn section_tabs_and_the_preview_state_survive_a_restart() {
    assert!(Section::all().all(|section| Section::named(section.slug()) == Some(section)));
    let (_scratch, workspace, mut stage) = opened_with_settings();
    stage.act(Action::Section(Section::Findings));
    stage.act(Action::Keep);
    stage.act(Action::Section(Section::Glossary));
    stage.frame(Vec::new());
    let shown = |stage: &Stage| {
        let labels = stage.app.studio.tab_labels().into_iter();
        let labels = labels.map(|label| (label.title, label.is_kept));
        (labels.collect::<Vec<_>>(), stage.app.studio.section)
    };
    let before = shown(&stage);
    let expected = [
        (Section::Findings.title().to_owned(), true),
        (Section::Glossary.title().to_owned(), false),
    ];
    assert_eq!(before, (expected.to_vec(), Section::Glossary));
    stage.app.on_exit();
    drop(stage);

    let settings = workspace.with_file_name("config").join("settings.conf");
    let mut stage = Stage::open(workspace, Some(settings));
    stage.settle();
    assert_eq!(shown(&stage), before);
    stage.act(Action::Section(Section::Tenets));
    stage.frame(Vec::new());
    assert_eq!(shown(&stage).0.len(), 2);
}

#[test]
fn an_older_session_file_still_opens_its_tabs_as_kept() {
    let text = r#"{"open_tabs":["settings",{"document":"a.md"}],"active_tab":1}"#;
    let session = WorkspaceSession::decode(text.as_bytes()).unwrap();
    assert_eq!((session.open_tabs.len(), session.active_tab), (2, Some(1)));
    assert!(session.preview_tabs.is_empty());
}

#[test]
fn a_second_view_with_the_same_title_gets_its_own_name() {
    let (_scratch, mut stage) = copied_example();
    let targets = ["one/main.md", "two/main.md", "one/main.md"];
    for target in targets {
        let target = NavigationTarget::Document(FileId::new(target));
        let save = Organize::SaveView("Route".to_owned(), target);
        stage.act(Action::Ui(UiEvent::Organize(save)));
    }
    let views = &stage.app.studio.personal.views;
    let named = |name: &str| match &views[name] {
        NavigationTarget::Document(id) => id.as_str().to_owned(),
        other => panic!("{other:?}"),
    };
    assert_eq!(views.len(), 2);
    assert_eq!(
        (named("Route"), named("Route (2)")),
        (targets[0].into(), targets[1].into())
    );
}
