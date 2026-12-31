use crate::app::StudioApp;
use crate::loading::{Problem, load};
use crate::scope::{Filter, Subject};
use crate::session::Session;
use crate::settings::Settings;
use crate::state::{Action, CenterTab, Leave, Notice, Pane, Section, Studio, Tone};
use crate::views;
use awp_core::*;
use awp_ui::{ThemeKind, UiEvent, avoid_hits, tr};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2};
use std::{
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

#[cfg(unix)]
mod federated;
mod guidance;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let name = [
                "awp-app",
                &std::process::id().to_string(),
                &NEXT.fetch_add(1, Ordering::Relaxed).to_string(),
            ]
            .join("-");
            let path = std::env::temp_dir().join(name);
            match fs::create_dir(&path) {
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                created => {
                    created.unwrap();
                    return Self(path);
                }
            }
        }
    }

    fn starter() -> Self {
        let scratch = Self::new();
        copy(&starter_path(), &scratch.0);
        scratch
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn starter_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/starter")
}

fn studio(root: &Path) -> Studio {
    let mut studio = Studio::default();
    studio.finish_opening(load(root)).unwrap();
    studio
}

fn session(studio: &mut Studio) -> &mut Session {
    studio.session.as_mut().unwrap()
}

fn base() -> FileId {
    FileId::new("base.awp")
}

fn module() -> ModuleId {
    ModuleId::new("base")
}

fn rewrite(session: &mut Session, from: &str, to: &str) {
    let content = &session.snapshot.file(&base()).unwrap().content;
    assert!(content.contains(from));
    let content = content.replace(from, to);
    session.edit(&base(), content);
}

fn select(studio: &mut Studio, id: impl Into<AnyEntityId>) {
    studio.apply(UiEvent::Select(id.into()));
}

fn closed(folders: &BTreeMap<String, bool>) -> views::Expansion<'_> {
    views::Expansion {
        open: None,
        folders,
        active: None,
    }
}

#[test]
fn the_starter_opens_clean_and_the_explorer_reaches_every_symbol() {
    let mut studio = studio(&starter_path());
    let snapshot = &session(&mut studio).snapshot;
    assert_eq!(snapshot.stats.error_count, 0);
    assert_eq!(snapshot.stats.warning_count, 0);
    let filter = Filter::default();
    let folders = BTreeMap::new();
    let mut listed: Vec<_> = Section::all()
        .flat_map(|section| views::groups(snapshot, (section, &filter), closed(&folders)))
        .flat_map(|(_, members)| members)
        .filter_map(|item| match item {
            views::Item::Symbol(symbol) | views::Item::Member(symbol, _) => Some(symbol.id.clone()),
            _ => None,
        })
        .collect();
    listed.sort();
    let mut declared: Vec<_> = snapshot
        .symbols
        .iter()
        .filter(|symbol| symbol.kind != SymbolKind::Module)
        .map(|symbol| symbol.id.clone())
        .collect();
    declared.sort();
    assert_eq!(listed, declared);
}

#[test]
fn a_live_edit_reports_a_hit_and_its_fix_clears_it() {
    let mut studio = studio(&starter_path());
    let reviewer = TermId::canonical(&ModuleId::new("glossary"), "Reviewer");
    let hits = |session: &Session| {
        let hits = avoid_hits(&session.snapshot);
        hits.get(&reviewer).map_or(0, Vec::len)
    };
    let session_ref = session(&mut studio);
    assert_eq!(hits(session_ref), 0);
    rewrite(session_ref, "Maintainers", "x");
    assert_eq!(session_ref.dirty().len(), 1);
    rewrite(session_ref, "\"x\"", "\"Maintainers\"");
    assert!(session_ref.dirty().is_empty());

    rewrite(session_ref, "request", "proofreader");
    assert_eq!(hits(session_ref), 1);
    let fix = session_ref.snapshot.diagnostics[0]
        .quick_fix
        .clone()
        .unwrap();
    studio.apply(UiEvent::ApplyQuickFix(fix.clone()));
    let session = session(&mut studio);
    assert_eq!(hits(session), 0);
    assert_eq!(session.snapshot.stats.warning_count, 0);
    let source = &session.snapshot.file(&base()).unwrap().content;
    assert!(source.contains("Reviewer") && !source.contains("proofreader"));
    assert_eq!(session.dirty().len(), 1);
    assert!(!session.apply_fix(&fix));
}

#[test]
fn a_selection_follows_its_symbol_through_a_rename_and_a_broken_draft() {
    let mut studio = studio(&starter_path());
    let premise = PremiseId::canonical(&module(), "LimitedAttention");
    select(&mut studio, premise.clone());
    assert_eq!(studio.section, Section::Tenets);
    let session = session(&mut studio);
    assert_eq!(session.active_source().unwrap().id, base());
    let references = session.references(&premise.clone().into());
    assert_eq!(references.len(), 2);
    let declared = session.selected_symbol().unwrap().span.clone();
    assert!(!references.contains(&declared.unwrap()));
    let original = session.active_source().unwrap().content.clone();
    session.edit(&base(), String::new());
    assert_eq!(session.selected(), Some(&premise.clone().into()));
    assert!(session.selected_symbol().is_none());
    session.edit(&base(), original);
    rewrite(session, "LimitedAttention", "LimitedFocus");
    let renamed = PremiseId::canonical(&module(), "LimitedFocus");
    assert_eq!(session.selected(), Some(&renamed.into()));
}

#[test]
fn falsification_stays_while_the_rest_of_the_workspace_changes() {
    let root = Scratch::starter();
    let mut studio = studio(&root.0);
    let premise = PremiseId::canonical(&module(), "StaleInstructions");
    studio.apply(UiEvent::Falsify(Some(premise.clone())));
    let session_ref = session(&mut studio);
    let report = session_ref.snapshot.falsification_for(&premise).unwrap();
    assert!(report.falls_count > 0);
    let falls = report.falls_count;
    rewrite(
        session_ref,
        &["all", "StaleInstructions"].join(" "),
        &["all", "LimitedAttention"].join(" "),
    );
    let report = session_ref.snapshot.falsification_for(&premise).unwrap();
    assert_ne!(report.falls_count, falls);
    assert_eq!(session_ref.falsified.as_ref(), Some(&premise));
    studio.finish_opening(load(&root.0)).unwrap();
    assert_eq!(session(&mut studio).falsified, Some(premise));
    studio.apply(UiEvent::Falsify(None));
    assert_eq!(session(&mut studio).falsified, None);
}

#[test]
fn a_bad_root_has_a_typed_problem_and_keeps_open_work() {
    let root = Scratch::starter();
    let missing = root.0.join("absent");
    let file = root.0.join("base.awp");
    let mut studio = Studio::default();
    assert_eq!(studio.finish_opening(load(&missing)), None);
    assert_eq!(studio.problem, Some(Problem::Missing(missing.clone())));
    for path in [file.clone(), file.join("nested")] {
        studio.finish_opening(load(&path));
        assert_eq!(studio.problem, Some(Problem::NotDirectory(path)));
    }
    fs::write(root.0.join("binary.awp"), [0xff, 0xfe]).unwrap();
    assert!(matches!(load(&root.0), Err(Problem::Failed(_))));
    fs::remove_file(root.0.join("binary.awp")).unwrap();

    studio.finish_opening(load(&root.0)).unwrap();
    assert_eq!(studio.problem, None);
    rewrite(session(&mut studio), "Maintainers", "Editors");
    studio.finish_opening(load(&missing));
    assert_eq!(
        studio.notice,
        Some(Notice::OpenFailed(Problem::Missing(missing)))
    );
    assert_eq!(session(&mut studio).dirty().len(), 1);
}

#[test]
fn unsaved_and_outside_changes_need_a_confirmation() {
    let root = Scratch::starter();
    let ctx = egui::Context::default();
    let mut studio = studio(&root.0);
    rewrite(session(&mut studio), "Maintainers", "Editors");
    studio.request_open(root.0.clone(), &ctx);
    assert!(studio.opening().is_none());
    assert!(!studio.request_close());
    assert_eq!(
        studio.notice,
        Some(Notice::Unsaved(Leave::Close, vec![base()]))
    );

    let outside = root.read("base.awp").replace("Maintainers", "Owners");
    fs::write(root.0.join("base.awp"), &outside).unwrap();
    studio.save_all(&egui::Context::default());
    assert_eq!(studio.notice, Some(Notice::Conflict(vec![base()])));
    assert_eq!(root.read("base.awp"), outside);
    studio.confirm(&ctx);
    assert_eq!(studio.notice, Some(Notice::Saved(vec![base()])));
    assert!(root.read("base.awp").contains("Editors"));
    assert!(studio.request_close());
}

#[test]
fn a_file_missing_or_replaced_on_disk_needs_a_confirmation() {
    let root = Scratch::starter();
    let path = root.0.join("base.awp");
    let mut studio = studio(&root.0);
    rewrite(session(&mut studio), "Maintainers", "Editors");
    let conflict = Some(Notice::Conflict(vec![base()]));
    fs::remove_file(&path).unwrap();
    studio.save_all(&egui::Context::default());
    assert_eq!(studio.notice, conflict);
    assert!(!path.exists());
    fs::create_dir(&path).unwrap();
    studio.save_all(&egui::Context::default());
    assert_eq!(studio.notice, conflict);
    fs::remove_dir(&path).unwrap();
    studio.confirm(&egui::Context::default());
    assert!(root.read("base.awp").contains("Editors"));

    let added = FileId::new("added.awp");
    session(&mut studio).edit(&added, ["module", "added"].join(" "));
    studio.save_all(&egui::Context::default());
    assert_eq!(studio.notice, Some(Notice::Saved(vec![added])));
}

#[test]
fn compiling_writes_beside_the_source_only_without_errors() {
    let root = Scratch::starter();
    let mut studio = studio(&root.0);
    rewrite(session(&mut studio), "bundle", "bundel");
    studio.compile();
    assert!(matches!(studio.notice, Some(Notice::CompileBlocked(1..))));
    assert_eq!(studio.section, Section::Findings);
    assert!(!root.0.join("dist").exists());
    rewrite(session(&mut studio), "bundel", "bundle");
    studio.compile();
    let Some(Notice::Compiled(compiled)) = &studio.notice else {
        panic!("{:?}", studio.notice);
    };
    assert_eq!(compiled.skills, 7);
    assert!(compiled.unsaved.is_empty());
    assert!(root.0.join("dist/review-draft/SKILL.md").is_file());
    assert_eq!(studio.notice.as_ref().unwrap().tone(), Tone::Done);
    rewrite(session(&mut studio), "Maintainers", "Editors");
    studio.compile();
    assert!(studio.notice.unwrap().text().contains(base().as_str()));
}

#[test]
fn settings_survive_a_restart_and_a_damaged_file() {
    let root = Scratch::new();
    let path = root.0.join("nested").join("settings.conf");
    assert_eq!(Settings::load(&path), Settings::default());
    for theme in ThemeKind::ALL {
        let settings = Settings {
            preferences: crate::settings::UserPreferences {
                theme,
                ..Default::default()
            },
            workspace: Some(root.0.join("a=b")),
        };
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
    }
    for name in ["midnight_neon", "MidnightNeon"] {
        fs::write(&path, ["theme", name].join("=")).unwrap();
        assert_eq!(
            Settings::load(&path).preferences.theme,
            ThemeKind::MidnightNeon
        );
    }
    fs::write(&path, [0xff, 0xfe]).unwrap();
    assert_eq!(Settings::load(&path), Settings::default());
}

fn collect(shape: &Shape, texts: &mut Vec<(String, Rect)>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, texts)),
        Shape::Text(text) => {
            let place = text.galley.rect.translate(text.pos.to_vec2());
            texts.push((text.galley.job.text.clone(), place));
        }
        _ => {}
    }
}

struct Stage {
    ctx: egui::Context,
    app: StudioApp,
    time: f64,
    size: Vec2,
}

impl Stage {
    fn new() -> Self {
        Self::open(starter_path(), None)
    }

    fn open(root: PathBuf, settings: Option<PathBuf>) -> Self {
        let ctx = egui::Context::default();
        let app = StudioApp::new(&ctx, root, Settings::default(), settings);
        let mut stage = Self {
            ctx,
            app,
            time: 0.0,
            size: Vec2::new(920.0, 620.0),
        };
        while stage.app.studio.session.is_none() {
            assert!(stage.app.studio.problem.is_none());
            stage.frame(Vec::new());
        }
        stage
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.painted(events);
    }

    fn painted(&mut self, events: Vec<Event>) -> Vec<(String, Rect)> {
        self.time += 0.05;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let output = self.ctx.run_ui(input, |ui| self.app.show(ui));
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut texts);
        }
        output.drop_without_applying_deltas();
        texts
    }

    fn analyze(&mut self) {
        for _ in 0..500 {
            if session(&mut self.app.studio).is_analyzed() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            self.frame(Vec::new());
        }
        panic!("unanalyzed");
    }

    fn click(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
    }

    fn act(&mut self, action: Action) {
        let ctx = self.ctx.clone();
        self.app.run(action, &ctx);
    }

    fn press_text(&mut self, text: &str) {
        self.frame(Vec::new());
        let texts = self.painted(Vec::new());
        let found = texts.iter().rfind(|(shown, _)| shown == text);
        let place = found.unwrap_or_else(|| panic!("{text}{texts:?}")).1;
        self.click(place.center());
    }

    fn shows(&mut self, text: &str) -> bool {
        self.frame(Vec::new());
        self.painted(Vec::new())
            .iter()
            .any(|(shown, _)| shown.contains(text))
    }

    fn press(&mut self, key: Key, modifiers: Modifiers) {
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]);
    }
}

#[test]
fn every_symbol_renders_in_every_tab_and_theme() {
    let mut stage = Stage::new();
    let mut ids: Vec<_> = session(&mut stage.app.studio)
        .snapshot
        .symbols
        .iter()
        .map(|symbol| Some(symbol.id.clone()))
        .collect();
    ids.push(None);
    for (index, id) in ids.into_iter().enumerate() {
        let action = match id {
            Some(id) => Action::Ui(UiEvent::Select(id)),
            None => Action::Section(Section::Tenets),
        };
        let ctx = stage.ctx.clone();
        stage.app.run(action, &ctx);
        let theme = ThemeKind::ALL[index % ThemeKind::ALL.len()];
        stage.app.run(Action::Theme(theme), &ctx);
        for tab in CenterTab::ALL {
            stage.app.studio.tab = tab;
            stage.app.studio.split_compiled = !stage.app.studio.split_compiled;
            stage.frame(Vec::new());
            stage.frame(Vec::new());
        }
    }
}

#[test]
fn the_palette_opens_a_symbol_and_the_next_keystroke_edits_its_source() {
    let mut stage = Stage::new();
    stage.app.studio.tab = CenterTab::Source;
    stage.press(Key::K, Modifiers::COMMAND);
    stage.frame(Vec::new());
    stage.frame(vec![Event::Text("HiddenContext".into())]);
    stage.press(Key::Enter, Modifiers::NONE);
    stage.frame(Vec::new());
    let id = PremiseId::canonical(&module(), "HiddenContext").into();
    assert_eq!(session(&mut stage.app.studio).selected(), Some(&id));
    stage.frame(Vec::new());
    stage.frame(vec![Event::Text("z".into())]);
    stage.app.studio.tab = CenterTab::Split;
    stage.frame(vec![Event::Text("y".into())]);
    assert!(!session(&mut stage.app.studio).is_analyzed());
    stage.analyze();
    let session = session(&mut stage.app.studio);
    let source = session.active_source().unwrap();
    assert!(source.content.contains("zypremise"), "{}", source.content);
    assert!(session.snapshot.stats.error_count > 0);
    assert!(session.dirty().contains(&base()));
}

#[test]
fn undo_crosses_the_source_and_split_tabs_but_never_workspaces() {
    let other = Scratch::starter();
    let text = other.read("base.awp").replace("Maintainers", "Owners");
    fs::write(other.0.join("base.awp"), &text).unwrap();
    let mut stage = Stage::new();
    let id = PremiseId::canonical(&module(), "HiddenContext");
    let ctx = stage.ctx.clone();
    stage.act(Action::Focus(Pane::Workbench));
    stage.app.studio.tab = CenterTab::Source;
    select(&mut stage.app.studio, id.clone());
    stage.frame(Vec::new());
    stage.frame(vec![Event::Text("z".into())]);
    assert_eq!(session(&mut stage.app.studio).dirty().len(), 1);
    stage.app.studio.tab = CenterTab::Split;
    stage.press(Key::Z, Modifiers::COMMAND);
    assert!(session(&mut stage.app.studio).dirty().is_empty());

    stage.app.run(Action::Open(other.0.clone()), &ctx);
    while stage.app.studio.opening().is_some() {
        stage.frame(Vec::new());
    }
    select(&mut stage.app.studio, id);
    stage.act(Action::Focus(Pane::Workbench));
    stage.frame(Vec::new());
    stage.press(Key::Z, Modifiers::COMMAND);
    let source = session(&mut stage.app.studio).active_source().unwrap();
    assert_eq!(source.content, text);
}

#[test]
fn the_compiled_tab_switches_between_the_variants_of_a_skill() {
    let mut stage = Stage::new();
    let skill = SkillId::canonical(&ModuleId::new("skills"), "ReviewDraft");
    select(&mut stage.app.studio, skill);
    stage.app.studio.tab = CenterTab::Compiled;
    let writing = LoadoutId::canonical(&ModuleId::new("workflows"), "Writing");
    for (name, expected) in [("Writing", Some(writing)), (tr!(standalone), None)] {
        stage.press_text(name);
        assert_eq!(session(&mut stage.app.studio).compiled_loadout, expected);
    }
}

#[test]
fn opening_the_split_tab_puts_the_cursor_on_the_selected_symbol() {
    let mut stage = Stage::new();
    let id = PremiseId::canonical(&module(), "HiddenContext");
    select(&mut stage.app.studio, id);
    stage.press_text(tr!(mode_split));
    assert_eq!(stage.app.studio.tab, CenterTab::Split);
    stage.frame(Vec::new());
    stage.frame(vec![Event::Text("z".into())]);
    let session = session(&mut stage.app.studio);
    let source = session.active_source().unwrap();
    assert!(source.content.contains("zpremise"), "{}", source.content);
}

#[test]
fn the_discard_button_is_reachable_from_the_window() {
    let mut stage = Stage::new();
    let ctx = stage.ctx.clone();
    rewrite(session(&mut stage.app.studio), "Maintainers", "Editors");
    stage.app.run(Action::Open(starter_path()), &ctx);
    stage.frame(Vec::new());
    stage.frame(Vec::new());
    assert!(matches!(stage.app.studio.notice, Some(Notice::Unsaved(..))));
    let confirmation = stage.app.studio.notice.as_ref().unwrap().confirmation();
    stage.press_text(confirmation.unwrap());
    while stage.app.studio.opening().is_some() {
        stage.frame(Vec::new());
    }
    assert!(session(&mut stage.app.studio).dirty().is_empty());
}

#[test]
fn the_editor_highlights_every_keyword_of_the_language() {
    let ctx = egui::Context::default();
    let theme = awp_ui::apply_theme(&ctx, ThemeKind::Obsidian);
    let mut text = String::from("{\n");
    for keyword in awp_lang::keywords() {
        text.push_str(keyword);
        text.push('\n');
    }
    text.push('}');
    let expected = text.clone();
    let output = ctx.run_ui(RawInput::default(), |ui| {
        awp_ui::awp_editor(ui, "keywords", &mut text, &[], None, &theme);
    });
    let job = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(shape) if shape.galley.job.text == expected => {
                Some(shape.galley.job.clone())
            }
            _ => None,
        })
        .unwrap();
    output.drop_without_applying_deltas();
    let mut missed = Vec::new();
    for section in &job.sections {
        let range = section.byte_range.start.0..section.byte_range.end.0;
        let word = &job.text[range];
        let known = [theme.syntax.keyword, theme.syntax.kind].contains(&section.format.color);
        if awp_lang::keywords().contains(&word) && !known {
            missed.push(word.to_owned());
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}
