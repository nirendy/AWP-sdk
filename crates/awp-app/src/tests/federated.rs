use super::*;
use awp_ui::{PublishAction, tr_remote};
use std::{os::unix::fs::PermissionsExt, process::Command};

const TENETS: &str = "library/projects/alpha/tenets.yaml";
const ROUTE: &str = "library/projects/alpha/workflows/main.md";
const TONE: &str = "library/standing/tone.md";
const SOUL: &str = "library/advisers/planner/SOUL.md";
const SKIM: &str = "catalog/catalog/loadouts/reading/skills/skim/SKILL.md";
const LOCKED: &str = "catalog/catalog/loadouts/writing/skills/draft/SKILL.md";
const LOCAL: &str = "notes/own/rules.awp";
const FROZEN: &str = "notes/own/frozen/kept.awp";

const SPACE: [(&str, &str); 6] = [
    (
        "shared/tenets.yaml",
        "tenets:\n··premise:1-fade:\n····text:·Fade\n",
    ),
    ("standing/tone.md", "#·Tone\n\nPlain\n"),
    ("projects/alpha/workflows/main.md", "#·Route\n"),
    (
        "projects/alpha/tenets.yaml",
        "tenets:\n··principle:1-sow:\n····text:·Sow\n",
    ),
    ("advisers/planner/profile.yaml", "name:·Planner\n"),
    ("advisers/planner/SOUL.md", "#·Calm\n"),
];

const FAKE_SPACE: [&str; 36] = [
    "#!/usr/bin/env·python3",
    "import·hashlib",
    "import·json",
    "import·pathlib",
    "import·sys",
    "here=pathlib.Path(sys.argv[0]).parent",
    "space=here/'space'",
    "if·(here/'offline').exists():",
    "·sys.exit('offline')",
    "def·revision(path):",
    "·file=space/path",
    "·return·'r'+hashlib.sha256(file.read_bytes()).hexdigest()·if·file.exists()·else·'absent'",
    "action=sys.argv[1]",
    "if·action=='begin':",
    "·print(json.dumps({'id':'t1','before':{path:revision(path)·for·path·in·sys.argv[3:]}}))",
    "·sys.exit()",
    "if·action=='submit':",
    "·for·after·in·sys.argv[6::2]:",
    "··saved=after.split('=')",
    "··assert·revision(saved[0])==saved[1]",
    "·print(json.dumps({'id':'t1','state':'committed','commit':'c0ffee','after':dict(a.split('=')·for·a·in·sys.argv[6::2])}))",
    "·sys.exit()",
    "action=sys.argv[4]",
    "path=sys.argv[5]",
    "if·action=='ls':",
    "·found=[file·for·file·in·(space/path).rglob('*')·if·file.is_file()]",
    "·entries=[{'path':str(file.relative_to(space)),'type':'file','size':file.stat().st_size,",
    "··'lastModified':file.stat().st_mtime_ns}·for·file·in·found]",
    "·print(json.dumps({'truncated':False,'entries':entries}))",
    "elif·action=='read':",
    "·print(json.dumps({'content':(space/path).read_text(),'revision':revision(path)}))",
    "elif·action=='write':",
    "·if·'--revision'·in·sys.argv:",
    "··assert·sys.argv[7]==revision(path)",
    "·(space/path).write_bytes(sys.stdin.buffer.read())",
    "·print(json.dumps({'revision':revision(path),'lastModified':1}))",
];

fn spaced(text: &str) -> String {
    text.replace('·', " ")
}

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn program(path: &Path, lines: &[&str]) {
    write(path, &spaced(&lines.join("\n")));
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn git(directory: &Path, args: &[&str]) {
    let result = Command::new("git")
        .args(args)
        .current_dir(directory)
        .output();
    let result = result.unwrap();
    assert!(result.status.success(), "{args:?}{result:?}");
}

fn identify(repository: &Path) {
    for (key, value) in [
        ("user.name", "Example"),
        ("user.email", "author@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.hooksPath", "/dev/null"),
    ] {
        git(repository, &["config", key, value]);
    }
}

fn skill(name: &str) -> String {
    spaced("---\nname:·NAME\ndescription:·NAME·pages.\n---\nHeadings\n").replace("NAME", name)
}

fn push(root: &Path, content: &str) {
    let checkout = root.join("checkout");
    write(&checkout.join(within(SKIM)), content);
    git(&checkout, &["add", "."]);
    git(&checkout, &["commit", "-m", "Change"]);
    git(&checkout, &["push", "origin", "main"]);
}

fn within(id: &str) -> &str {
    id.split_once('/').unwrap().1
}

fn federation() -> (Scratch, PathBuf) {
    let scratch = Scratch::new();
    let root = &scratch.0;
    for (path, content) in SPACE {
        write(&root.join("space").join(path), &spaced(content));
    }
    program(&root.join("sb"), &FAKE_SPACE);
    program(
        &root.join("pr"),
        &["#!/bin/sh", "echo·https://example.invalid/pulls/7"],
    );
    write(&root.join("notes/own/rules.awp"), &scratch.starter_file());
    write(&root.join(FROZEN), &spaced("module·kept\n"));
    git(root, &["init", "--bare", "-b", "main", "remote.git"]);
    git(root, &["init", "-b", "main", "checkout"]);
    let checkout = root.join("checkout");
    identify(&checkout);
    git(&checkout, &["remote", "add", "origin", "../remote.git"]);
    write(&checkout.join(within(LOCKED)), &skill("draft"));
    push(root, &skill("skim"));
    let manifest = r#"{"version":1,"name":"Test","cache_dir":"cache","sources":[
        {"kind":"silverbullet","id":"library","label":"Library","space":"Docs",
         "layout":{"global_tenets_dirs":["shared"],"standing_dirs":["standing"],
                   "projects_dir":"projects","advisers_dir":"advisers"}},
        {"kind":"git_repo","id":"catalog","label":"Catalog","repo_url":"ROOT/remote.git",
         "pr_tool":"github","read_only":["**/writing/**"],
         "layout":{"marketplace_root":"."}},
        {"kind":"local","id":"notes","label":"Notes","path":"notes","read_only":["own/frozen/**"],
         "layout":{"awp_roots":["own"]}}]}"#;
    let path = root.join("sources.yaml");
    write(&path, &manifest.replace("ROOT", root.to_str().unwrap()));
    (scratch, path)
}

impl Scratch {
    fn starter_file(&self) -> String {
        fs::read_to_string(starter_path().join("base.awp")).unwrap()
    }

    fn remote(&self, id: &str) -> PathBuf {
        self.0.join("space").join(within(id))
    }
}

impl Stage {
    fn settle(&mut self) -> Vec<(String, Rect)> {
        for _ in 0..1000 {
            let texts = self.painted(Vec::new());
            let studio = &self.app.studio;
            let is_idle = studio.opening().is_none() && !studio.is_syncing();
            if is_idle && !studio.publish.publishing && !studio.publish.preparing {
                self.frame(Vec::new());
                return texts;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("unsettled");
    }

    fn act(&mut self, action: Action) {
        let ctx = self.ctx.clone();
        self.app.run(action, &ctx);
    }

    fn prepare(&mut self, action: Action) {
        self.act(action);
        for _ in 0..500 {
            if !self.app.studio.publish.preparing {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            self.frame(Vec::new());
        }
        panic!("unprepared");
    }

    fn previews(&self) -> &[PublishPreview] {
        &self.app.studio.publish.previews
    }

    fn press_text(&mut self, text: &str) {
        self.frame(Vec::new());
        let texts = self.painted(Vec::new());
        let (_, place) = texts.iter().rfind(|(shown, _)| shown == text).unwrap();
        self.click(place.center());
    }

    fn shows(&mut self, text: &str) -> bool {
        self.frame(Vec::new());
        self.painted(Vec::new())
            .iter()
            .any(|(shown, _)| shown.contains(text))
    }

    fn show(&mut self, id: &str) {
        let file = FileId::new(id);
        let start = Span {
            file: file.clone(),
            start_byte: 0,
            end_byte: 0,
            start_line: 1,
            start_col: 1,
            end_line: 1,
            end_col: 1,
        };
        self.act(Action::Ui(UiEvent::OpenDocument(file)));
        self.act(Action::Ui(UiEvent::Reveal(start)));
        self.frame(Vec::new());
    }

    fn content(&self, id: &str) -> &str {
        let session = self.app.studio.session.as_ref().unwrap();
        &session.snapshot.file(&FileId::new(id)).unwrap().content
    }

    fn append(&mut self, id: &str, text: &str) -> String {
        let content = [self.content(id), text, "\n"].concat();
        session(&mut self.app.studio).edit(&FileId::new(id), content.clone());
        content
    }

    fn confirm_publish(&mut self) {
        self.act(Action::Publish(PublishAction::Confirm {
            source_id: self.app.studio.publish.previews[0].source_id.clone(),
            message: "Change".to_owned(),
        }));
        assert!(self.app.studio.publish.publishing);
    }

    fn settle_publish(&mut self) {
        for _ in 0..1000 {
            self.frame(Vec::new());
            if !self.app.studio.publish.publishing {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("unpublished");
    }

    fn dirty(&self) -> Vec<FileId> {
        self.app.studio.unsaved()
    }
}

fn opened() -> (Scratch, Stage) {
    let (scratch, path) = federation();
    let mut stage = Stage::open(path, None);
    stage.settle();
    identify(&scratch.0.join("cache/repos/catalog"));
    (scratch, stage)
}

fn ids(files: &[&str]) -> Vec<FileId> {
    files.iter().copied().map(FileId::new).collect()
}

fn states(studio: &Studio) -> Vec<bool> {
    let statuses = &studio.session.as_ref().unwrap().snapshot.remote_sources;
    let is_connected = |status: &RemoteSourceStatus| status.state == SyncState::Connected;
    statuses.iter().map(is_connected).collect()
}

#[test]
fn a_manifest_syncs_behind_the_window_and_later_opens_from_its_cache() {
    let (scratch, path) = federation();
    let settings = scratch.0.join("settings.conf");
    let mut stage = Stage::open(path.clone(), Some(settings.clone()));
    assert!(stage.app.studio.is_syncing());
    let snapshot = &session(&mut stage.app.studio).snapshot;
    assert!(snapshot.projects.is_empty() && snapshot.file(&FileId::new(LOCAL)).is_some());
    stage.settle();
    assert_eq!(stage.app.studio.notice, None);
    assert_eq!(states(&stage.app.studio), [true; 3]);
    assert_eq!(stage.app.studio.section, Section::Projects);
    let snapshot = &session(&mut stage.app.studio).snapshot;
    assert_eq!((snapshot.projects.len(), snapshot.advisers.len()), (1, 1));
    assert_eq!(
        snapshot
            .loadouts
            .iter()
            .filter(
                |item| snapshot.symbol(&item.id.clone().into()).unwrap().scope != Scope::Workspace
            )
            .count(),
        2
    );
    assert_eq!(Settings::load(&settings).workspace, Some(path.clone()));

    fs::write(scratch.0.join("offline"), "").unwrap();
    fs::rename(scratch.0.join("remote.git"), scratch.0.join("gone")).unwrap();
    let mut studio = studio(&path);
    assert_eq!(session(&mut studio).snapshot.projects.len(), 1);
    stage.act(Action::Refresh);
    stage.settle();
    assert_eq!(states(&stage.app.studio), [false, false, true]);
    assert_eq!(session(&mut stage.app.studio).snapshot.projects.len(), 1);
    assert!(stage.content(SKIM).contains("Headings"));
}

#[test]
fn a_sync_keeps_unsaved_text_and_reports_each_change_under_it_once() {
    let (scratch, mut stage) = opened();
    let kept = stage.append(TENETS, &spaced("··principle:2-reap:\n····text:·Reap"));
    let grown = spaced("#·Tone\n\nWarm\n");
    fs::write(scratch.remote(TENETS), "{\"tenets\":{}}\n").unwrap();
    fs::write(scratch.remote(TONE), &grown).unwrap();
    stage.act(Action::Refresh);
    stage.settle();
    assert_eq!(stage.content(TENETS), kept);
    assert_eq!(stage.content(TONE), grown);
    assert_eq!(stage.dirty(), ids(&[TENETS]));
    assert_eq!(
        stage.app.studio.notice,
        Some(Notice::Diverged(ids(&[TENETS])))
    );
    let principles = &session(&mut stage.app.studio).snapshot.principles;
    assert_eq!(
        principles
            .iter()
            .filter(|item| item.span.file.as_str() == TENETS)
            .count(),
        2
    );

    stage.act(Action::Dismiss);
    fs::remove_file(scratch.remote(TENETS)).unwrap();
    stage.act(Action::Refresh);
    stage.settle();
    assert_eq!(stage.content(TENETS), kept);
    assert_eq!(stage.app.studio.notice, None);
    assert!(session(&mut stage.app.studio).is_diverged(&FileId::new(TENETS)));
    stage.prepare(Action::SaveAll);
    let file = FileId::new(TENETS);
    assert_eq!(
        stage.previews()[0].warnings,
        [PublishWarning::DetachedDraft { file }]
    );
}

#[test]
fn each_scope_lists_only_its_own_items_and_an_open_owner_shows_its_files() {
    let (_scratch, mut stage) = opened();
    let snapshot = &session(&mut stage.app.studio).snapshot;
    let listed = |section, filter, open: Option<&Scope>| -> Vec<String> {
        views::groups(snapshot, (section, filter), open)
            .into_iter()
            .flat_map(|(_, items)| items)
            .map(|item| match item {
                views::Item::Symbol(symbol) => format!("{:?}", symbol.scope),
                views::Item::Member(symbol) => symbol.symbol.clone(),
                views::Item::Document(document) => document.id.to_string(),
            })
            .collect()
    };
    let project = snapshot.projects[0].id.clone();
    let adviser = snapshot.advisers[0].id.clone();
    for (filter, count) in [
        (ScopeFilter::All, 2),
        (ScopeFilter::Loadouts, 2),
        (ScopeFilter::Projects, 0),
        (ScopeFilter::Global, 0),
    ] {
        let skills = listed(Section::Skills, filter, None);
        let imported = skills.iter().filter(|scope| scope.starts_with("Loadout"));
        assert_eq!(imported.count(), count, "{filter:?}");
    }
    let tenets = |filter| listed(Section::Tenets, filter, None);
    assert_eq!(
        tenets(ScopeFilter::Projects),
        [format!("{:?}", Scope::Project(project.clone()))]
    );
    assert_eq!(tenets(ScopeFilter::Global), ["Global"]);
    assert!(tenets(ScopeFilter::Advisers).is_empty());
    assert!(tenets(ScopeFilter::All).len() > 2);
    let global = listed(Section::Global, ScopeFilter::All, None);
    assert_eq!(global, ["Global", TONE]);

    let open = Scope::Project(project);
    let project = listed(Section::Projects, ScopeFilter::All, Some(&open));
    assert_eq!(
        project.len(),
        3 + usize::from(project.contains(&TENETS.to_owned()))
    );
    assert!(
        project
            .iter()
            .any(|item| item.ends_with("workflows/main.md"))
    );
    let open = Scope::Adviser(adviser);
    let adviser = listed(Section::Advisers, ScopeFilter::All, Some(&open));
    assert!(adviser.contains(&SOUL.to_owned()));
    assert!(!adviser.iter().any(|item| item.contains("alpha")));
}

#[test]
fn the_scope_switcher_and_the_palette_reach_a_document() {
    let (_scratch, mut stage) = opened();
    stage.press_text(tr_remote!(scope_advisers));
    assert_eq!(stage.app.studio.filter, ScopeFilter::Advisers);
    assert_eq!(stage.app.studio.section, Section::Advisers);
    assert!(stage.shows("Planner"));
    stage.press(Key::K, Modifiers::COMMAND);
    stage.frame(Vec::new());
    stage.frame(vec![Event::Text("Route".into())]);
    stage.press(Key::Enter, Modifiers::NONE);
    stage.frame(Vec::new());
    let studio = &mut stage.app.studio;
    assert_eq!(studio.filter, ScopeFilter::All);
    assert_eq!(studio.section, Section::Projects);
    assert_eq!(session(studio).document().unwrap().id.as_str(), ROUTE);
    assert!(stage.shows("workflows/main.md"));
}

#[test]
fn typing_changes_an_open_document_but_never_a_locked_one() {
    let (_scratch, mut stage) = opened();
    stage.app.studio.tab = CenterTab::Source;
    for (id, is_locked) in [(LOCKED, true), (FROZEN, true), (TONE, false)] {
        let before = stage.content(id).to_owned();
        stage.show(id);
        stage.click(Pos2::new(600.0, 200.0));
        stage.frame(vec![Event::Text("zebra".into())]);
        assert_eq!(stage.content(id) == before, is_locked);
        assert_eq!(stage.content(id).contains("zebra"), !is_locked);
        assert_eq!(stage.dirty().is_empty(), is_locked);
        assert_eq!(stage.shows(tr_remote!(read_only)), is_locked);
    }
}

#[test]
fn a_pull_request_waits_for_a_confirmation_and_keeps_the_text_in_review() {
    let (scratch, mut stage) = opened();
    let upstream = stage.content(SKIM).to_owned();
    stage.append(SKIM, "Details");
    let text = stage.append(SKIM, "Notes");
    stage.act(Action::Ui(UiEvent::OpenDocument(FileId::new(SKIM))));
    stage.prepare(Action::Save);
    let publish = &stage.app.studio.publish;
    assert!(publish.open && publish.result.is_none());
    assert_eq!(publish.previews[0].changes[0].added, 2);
    assert!(stage.shows(&["Details"].concat()));

    program(&scratch.0.join("pr"), &["#!/bin/sh", "exit·1"]);
    stage.confirm_publish();
    assert!(!stage.app.studio.request_close());
    stage.settle();
    assert!(matches!(stage.app.studio.publish.result, Some(Err(_))));
    assert_eq!(stage.dirty(), ids(&[SKIM]));

    let url = "https://example.invalid/pulls/7";
    program(
        &scratch.0.join("pr"),
        &["#!/bin/sh", &["echo", url].join("·")],
    );
    stage.confirm_publish();
    stage.settle();
    let Some(Ok(result)) = stage.app.studio.publish.result.clone() else {
        panic!("{:?}", stage.app.studio.publish.result);
    };
    assert!(stage.previews().is_empty());
    assert_eq!(result.pr_url.as_deref(), Some(url));
    assert!(stage.shows(&result.commit.unwrap()));
    stage.act(Action::Publish(PublishAction::Close));
    stage.act(Action::Refresh);
    stage.settle();
    assert!(stage.dirty().is_empty());
    assert_eq!(stage.content(SKIM), text);
    let proposals = session(&mut stage.app.studio).proposals();
    assert_eq!(proposals.len(), 1);
    assert_eq!(proposals[0].submitted_content, text);
    assert_eq!(proposals[0].pr_url.as_deref(), Some(url));
    assert!(proposals[0].base_revision.is_some() && proposals[0].branch.is_some());
    assert_ne!(text, upstream);

    push(&scratch.0, &text);
    stage.act(Action::Refresh);
    stage.settle();
    assert!(session(&mut stage.app.studio).proposals().is_empty());
    assert_eq!(stage.content(SKIM), text);
}

#[test]
fn a_change_at_the_source_during_a_review_blocks_the_publish() {
    let (scratch, mut stage) = opened();
    let edited = stage.append(TONE, "Edited");
    stage.prepare(Action::SaveAll);
    assert!(stage.app.studio.publish.open);
    fs::write(scratch.remote(TONE), "Other").unwrap();
    stage.act(Action::Refresh);
    for _ in 0..40 {
        stage.frame(Vec::new());
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    stage.confirm_publish();
    stage.settle_publish();
    assert!(matches!(stage.app.studio.publish.result, Some(Err(_))));
    assert_eq!(fs::read_to_string(scratch.remote(TONE)).unwrap(), "Other");
    stage.act(Action::Publish(PublishAction::Close));
    stage.settle();
    assert_eq!(
        stage.app.studio.notice,
        Some(Notice::Diverged(ids(&[TONE])))
    );

    stage.prepare(Action::SaveAll);
    assert_eq!(stage.previews()[0].warnings.len(), 1);
    stage.confirm_publish();
    stage.settle();
    assert!(matches!(&stage.app.studio.publish.result, Some(Ok(done)) if done.commit.is_some()));
    assert_eq!(fs::read_to_string(scratch.remote(TONE)).unwrap(), edited);
    assert!(stage.dirty().is_empty());
}

#[test]
fn saving_all_writes_local_files_and_asks_before_remote_ones() {
    let (scratch, mut stage) = opened();
    let local = stage.append(LOCAL, "");
    stage.append(TONE, "Edited");
    stage.prepare(Action::SaveAll);
    assert_eq!(scratch.read(LOCAL), local);
    assert_eq!(stage.app.studio.notice, Some(Notice::Saved(ids(&[LOCAL]))));
    assert_eq!(stage.dirty(), ids(&[TONE]));
    assert_eq!(stage.app.studio.publish.previews.len(), 1);
    assert_ne!(
        fs::read_to_string(scratch.remote(TONE)).unwrap(),
        stage.content(TONE)
    );
}

#[test]
fn a_locked_local_file_refuses_edits_and_saves() {
    let (scratch, mut stage) = opened();
    let frozen = FileId::new(FROZEN);
    let before = scratch.read(FROZEN);
    let open = session(&mut stage.app.studio);
    open.edit(&frozen, spaced("module·other\n"));
    assert!(open.dirty().is_empty());
    let beside = FileId::new("notes/own/frozen/more.awp");
    open.edit(&beside, spaced("module·more\n"));
    assert!(open.snapshot.file(&beside).is_none());
    let report = open.save(std::slice::from_ref(&frozen), true);
    assert!(report.saved.is_empty());
    assert!(report.failure.unwrap().contains("read-only"));
    assert_eq!(scratch.read(FROZEN), before);
}

#[test]
fn a_draft_of_a_removed_file_cannot_replace_a_recreated_one() {
    let (scratch, mut stage) = opened();
    let origin = |stage: &mut Stage| {
        let open = session(&mut stage.app.studio);
        open.snapshot
            .file(&FileId::new(TONE))
            .unwrap()
            .origin
            .clone()
    };
    let loaded = origin(&mut stage);
    assert!(matches!(
        &loaded,
        SourceOrigin::SilverBullet {
            revision: Some(_),
            ..
        }
    ));
    let draft = stage.append(TONE, "Draft");
    fs::remove_file(scratch.remote(TONE)).unwrap();
    stage.act(Action::Refresh);
    stage.settle();
    assert_eq!(origin(&mut stage), loaded);
    assert_eq!(
        stage.app.studio.notice,
        Some(Notice::Diverged(ids(&[TONE])))
    );

    fs::write(scratch.remote(TONE), "Recreated").unwrap();
    stage.prepare(Action::SaveAll);
    stage.confirm_publish();
    stage.settle_publish();
    assert!(matches!(stage.app.studio.publish.result, Some(Err(_))));
    assert_eq!(
        fs::read_to_string(scratch.remote(TONE)).unwrap(),
        "Recreated"
    );
    assert_eq!(stage.content(TONE), draft);
}

#[test]
fn a_draft_never_moves_to_the_source_that_replaced_its_own() {
    for (from, to, id) in [
        ("\"space\":\"Docs\"", "\"space\":\"Other\"", TONE),
        ("\"path\":\"notes\"", "\"path\":\"copy\"", LOCAL),
        ("\"id\":\"library\"", "\"id\":\"archive\"", TONE),
    ] {
        let (scratch, mut stage) = opened();
        let copy_file = scratch.0.join("copy/own/rules.awp");
        let copy = spaced("module·copy\n");
        write(&copy_file, &copy);
        let on_disk = scratch.read("notes/own/rules.awp");
        let on_space = fs::read_to_string(scratch.remote(TONE)).unwrap();
        let draft = stage.append(id, "");
        let file = FileId::new(id);
        let loaded = session(&mut stage.app.studio).snapshot.file(&file).cloned();
        let path = scratch.0.join("sources.yaml");
        let manifest = scratch.read("sources.yaml");
        assert!(manifest.contains(from));
        let manifest = manifest.replace("\"cache_dir\":\"cache\"", "\"cache_dir\":\"fresh\"");
        fs::write(&path, manifest.replace(from, to)).unwrap();
        for _ in 0..2 {
            stage.act(Action::Refresh);
            stage.settle();
            assert_eq!(stage.content(id), draft);
            let open = session(&mut stage.app.studio);
            assert_eq!(open.snapshot.file(&file).cloned(), loaded, "{to}");
            assert!(open.is_detached(&file), "{to}");
            assert!(open.dirty().contains(&file), "{to}");
        }
        assert_eq!(stage.app.studio.notice, Some(Notice::Detached(ids(&[id]))));
        stage.prepare(Action::SaveAll);
        if id == TONE {
            let preview = &stage.previews()[0];
            let file = file.clone();
            assert_eq!(
                preview.warnings,
                [PublishWarning::DetachedDraft { file: file.clone() }]
            );
            assert_eq!(
                preview.blocked_reason,
                Some(PublishBlockReason::DetachedDraft { file })
            );
            assert!(stage.shows(tr_remote!(cancel)));
            stage.act(Action::Publish(PublishAction::Confirm {
                source_id: stage.previews()[0].source_id.clone(),
                message: "Change".into(),
            }));
            assert!(!stage.app.studio.publish.publishing);
            stage.act(Action::Publish(PublishAction::Close));
        } else {
            assert!(matches!(
                stage.app.studio.notice,
                Some(Notice::SaveFailed(_))
            ));
        }
        assert_eq!(scratch.read("notes/own/rules.awp"), on_disk);
        assert_eq!(fs::read_to_string(&copy_file).unwrap(), copy);
        assert_eq!(fs::read_to_string(scratch.remote(TONE)).unwrap(), on_space);

        stage.act(Action::AskDiscard(file.clone()));
        assert!(stage.dirty().contains(&file));
        stage.act(Action::Confirm);
        stage.settle();
        assert!(stage.dirty().is_empty());
        assert!(!session(&mut stage.app.studio).is_detached(&file));
    }
}

#[test]
fn a_partial_save_survives_an_older_refresh() {
    let (scratch, mut stage) = opened();
    stage.act(Action::Refresh);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let added = "notes/own/added.awp";
    session(&mut stage.app.studio).edit(&FileId::new(added), spaced("module·added\n"));
    let draft = stage.append(LOCAL, "");
    fs::write(scratch.0.join(LOCAL), spaced("module·outside\n")).unwrap();
    stage.act(Action::SaveAll);
    assert_eq!(
        stage.app.studio.notice,
        Some(Notice::Conflict(ids(&[LOCAL])))
    );
    assert_eq!(scratch.read(added), spaced("module·added\n"));
    stage.settle();
    assert_eq!(stage.content(added), spaced("module·added\n"));
    assert_eq!(stage.content(LOCAL), draft);
    assert_eq!(stage.dirty(), ids(&[LOCAL]));
}

#[test]
fn a_proposal_outlives_other_changes_until_it_is_dismissed() {
    let (scratch, mut stage) = opened();
    let text = stage.append(SKIM, "Notes");
    stage.prepare(Action::SaveAll);
    stage.confirm_publish();
    stage.settle_publish();
    stage.act(Action::Publish(PublishAction::Close));
    stage.settle();
    assert_eq!(stage.content(SKIM), text);

    let changed = [skill("skim").as_str(), "Elsewhere\n"].concat();
    push(&scratch.0, &changed);
    stage.act(Action::Refresh);
    stage.settle();
    assert_eq!(stage.content(SKIM), changed);
    let proposals = session(&mut stage.app.studio).proposals();
    assert_eq!(proposals.len(), 1);
    assert_eq!(proposals[0].submitted_content, text);
    assert!(stage.dirty().is_empty());

    stage.app.studio.tab = CenterTab::Source;
    stage.show(SKIM);
    stage.press_text(tr_remote!(dismiss_proposal));
    assert!(session(&mut stage.app.studio).proposals().is_empty());
    assert_eq!(stage.content(SKIM), changed);
}

#[test]
fn a_dismissed_proposal_shows_the_source_again() {
    let (_scratch, mut stage) = opened();
    let upstream = stage.content(SKIM).to_owned();
    stage.append(SKIM, "Notes");
    stage.prepare(Action::SaveAll);
    stage.confirm_publish();
    stage.settle_publish();
    stage.act(Action::Publish(PublishAction::Close));
    stage.settle();
    let proposal = session(&mut stage.app.studio).proposals()[0].clone();
    stage.act(Action::DropProposal(proposal));
    assert_eq!(stage.content(SKIM), upstream);
    assert!(stage.dirty().is_empty());
}

#[test]
fn a_closed_preview_never_reopens_the_window() {
    let (_scratch, mut stage) = opened();
    stage.append(TONE, "Edited");
    stage.act(Action::SaveAll);
    assert!(stage.app.studio.publish.preparing);
    stage.act(Action::Publish(PublishAction::Close));
    for _ in 0..20 {
        stage.frame(Vec::new());
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!stage.app.studio.publish.open);
    assert!(stage.previews().is_empty());
}

#[test]
fn equal_terms_of_two_projects_count_only_their_own_hits() {
    let (scratch, _) = federation();
    let glossary = spaced("terms:\n-·term:·Bed\n··definition:·Box\n··avoid:·[planter]\n");
    for (project, text) in [("alpha", "planter·planter"), ("beta", "nothing")] {
        let root = scratch.0.join("space/projects").join(project);
        write(&root.join("glossary.yaml"), &glossary);
        let tenets = spaced("tenets:\n··principle:1-sow:\n····text:·TEXT\n");
        write(
            &root.join("tenets.yaml"),
            &tenets.replace("TEXT", &spaced(text)),
        );
    }
    let mut stage = Stage::open(scratch.0.join("sources.yaml"), None);
    stage.settle();
    let snapshot = &session(&mut stage.app.studio).snapshot;
    let mut hits: Vec<_> = snapshot
        .terms
        .iter()
        .filter(|term| term.label == "Bed")
        .map(|term| avoid_hits(snapshot, term).count())
        .collect();
    hits.sort_unstable();
    assert_eq!(hits, [0, 2]);
}

#[test]
fn every_federated_item_renders_in_every_tab_and_scope() {
    let (_scratch, mut stage) = opened();
    let snapshot = &session(&mut stage.app.studio).snapshot;
    let symbols = snapshot.symbols.iter();
    let symbols = symbols.map(|symbol| UiEvent::Select(symbol.id.clone()));
    let documents = snapshot.documents.iter();
    let documents = documents.map(|document| UiEvent::OpenDocument(document.id.clone()));
    let mut actions: Vec<_> = symbols.chain(documents).map(Action::Ui).collect();
    for filter in ScopeFilter::ALL {
        for section in Section::ALL {
            stage.app.studio.section = section;
            stage.act(Action::Scope(filter));
            stage.act(Action::ClearSelection);
            stage.frame(Vec::new());
        }
    }
    actions.push(Action::ClearSelection);
    for action in actions {
        stage.act(action);
        for tab in CenterTab::ALL {
            stage.app.studio.tab = tab;
            stage.frame(Vec::new());
        }
    }
}
