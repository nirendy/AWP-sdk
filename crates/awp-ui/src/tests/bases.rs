use super::views::patched;
use super::*;
use crate::base_view::{is_under, pinned};
use crate::diff_rows::{Row, rows, wrapped};

const URL: &str = "https://example.org/tools/press.git";
const PIN: &str = "0123456789abcdef";
const TARGET: &str = "sort/SKILL.md";

fn numbered(change: impl Fn(usize) -> Option<&'static str>) -> String {
    let lines = (1..=40).map(|line| {
        let changed = change(line);
        changed.map_or_else(|| ["line", &line.to_string()].concat(), str::to_owned)
    });
    lines.map(|line| line + "\n").collect()
}

fn patch(line: usize, before: &str, after: &str) -> String {
    let near = |line: usize| ["line", &line.to_string()].concat();
    let head = ["@@ -", &(line - 1).to_string(), ",3 +"].concat();
    let head = [&head, &(line - 1).to_string(), ",3 @@"].concat();
    let first = [" ", &near(line - 1)].concat();
    let last = [" ", &near(line + 1)].concat();
    let lines = [
        ["--- a/", TARGET].concat(),
        ["+++ b/", TARGET].concat(),
        head,
        first,
        ["-", before].concat(),
        ["+", after].concat(),
        last,
    ];
    lines.join("\n") + "\n"
}

fn series() -> WorkspaceSnapshot {
    let mut snapshot = patched();
    let series = &mut snapshot.patch_series[0];
    series.upstream_url = Some(URL.into());
    series.upstream_pin = Some(PIN.into());
    let texts = [patch(20, "line20", "thread"), patch(20, "thread", "needle")];
    snapshot.files.clear();
    for (entry, text) in series.patches.iter_mut().zip(texts) {
        let file = FileId::new(["patches", &entry.id, "change.patch"].join("/"));
        let source = SourceFile::local(file.clone(), "change.patch", text.as_str(), 1);
        snapshot.files.push(source);
        entry.patch_files = vec![file];
    }
    snapshot
}

fn loaded() -> UpstreamBases {
    let key = (URL.to_owned(), PIN.to_owned());
    let mut bases = UpstreamBases::default();
    let found = [(TARGET.to_owned(), numbered(|_| None))].into();
    bases.arrive(&key, &[TARGET.to_owned()], found);
    bases
}

struct Page {
    snapshot: WorkspaceSnapshot,
    file: FileId,
    state: OverlayState,
    bases: UpstreamBases,
}

impl Page {
    fn new(patch: &str, bases: UpstreamBases) -> Self {
        Self {
            snapshot: series(),
            file: FileId::new(["patches", patch, "change.patch"].join("/")),
            state: OverlayState::default(),
            bases,
        }
    }

    fn show(&mut self, ui: &mut Ui, theme: &Theme) -> Option<UiEvent> {
        let state = (&mut self.state, &mut self.bases);
        patch_series_view(ui, &self.snapshot, &self.file, state, theme)
    }

    fn texts(&mut self) -> Vec<String> {
        Stage::new().texts(|ui, theme| self.show(ui, theme))
    }

    fn press(&mut self, text: &str) {
        Stage::new().press((text, 1), |ui, theme| self.show(ui, theme));
    }
}

fn has(texts: &[String], wanted: &str) -> bool {
    texts.iter().any(|text| text == wanted)
}

#[test]
fn a_patch_opens_inside_its_whole_base_file_and_folds_the_rest() {
    let mut page = Page::new("polish", loaded());
    let texts = page.texts();
    assert_eq!(page.state.patch.as_deref(), Some("polish"));
    for wanted in ["thread", "needle", "line19", "line21"] {
        assert!(has(&texts, wanted), "{wanted}{texts:?}");
    }
    assert!(!has(&texts, "line20") && !has(&texts, "line3"));
    assert!(page.bases.wanted.is_empty());
    let gap = format!(tr_views!(gap_fmt), count = 16);
    page.press(&gap);
    assert!(has(&page.texts(), "line3"));
    page.press(tr_views!(all_context));
    let texts = page.texts();
    assert!(has(&texts, "line3") && has(&texts, "line40"));
}

#[test]
fn each_view_mode_shows_its_own_stage_of_the_file() {
    let mut page = Page::new("polish", loaded());
    page.press(tr_views!(cumulative));
    let texts = page.texts();
    assert!(has(&texts, "line20") && has(&texts, "needle") && !has(&texts, "thread"));
    page.press(tr_views!(raw_diff));
    assert!(has(&page.texts(), "-thread"));
    page.press(tr_views!(patched_preview));
    let texts = page.texts().concat();
    assert!(texts.contains("needle") && !texts.contains("thread"));

    let mut first = Page::new("fix", loaded());
    assert!(!has(&first.texts(), tr_views!(cumulative)));
    first.press(tr_views!(next_change));
    let place = format!(tr_views!(change_of_fmt), place = 1, count = 1);
    assert!(has(&first.texts(), &place));
}

#[test]
fn a_missing_base_is_asked_for_and_a_failure_offers_a_retry() {
    let key = (URL.to_owned(), PIN.to_owned());
    let mut page = Page::new("fix", UpstreamBases::default());
    let texts = page.texts();
    assert!(has(&texts, tr_views!(base_loading)) && has(&texts, "+thread"));
    assert!(page.bases.wanted[&key].contains(TARGET));

    page.bases.wanted.clear();
    let errors = &mut page.bases.upstream_errors;
    errors.insert(key.clone(), "offline".into());
    let texts = page.texts();
    let failure = format!(tr_views!(base_failed_fmt), detail = "offline");
    assert!(has(&texts, &failure) && has(&texts, "+thread"));
    assert!(page.bases.wanted.is_empty());
    page.press(tr_views!(retry));
    assert!(page.bases.upstream_errors.is_empty());
    assert!(has(&page.texts(), tr_views!(base_loading)) && !page.bases.wanted.is_empty());
}

#[test]
fn a_file_that_the_upstream_lacks_is_either_new_or_reported() {
    let key = (URL.to_owned(), PIN.to_owned());
    let mut absent = UpstreamBases::default();
    absent.arrive(&key, &[TARGET.to_owned()], Default::default());
    let mut page = Page::new("fix", absent.clone());
    assert!(has(&page.texts(), tr_views!(base_absent)));

    let new = [
        "--- /dev/null",
        "+++ b/sort/SKILL.md",
        "@@ -0,0 +1 @@",
        "+fresh",
    ];
    let mut page = Page::new("fix", absent);
    page.snapshot.files[0].content = new.join("\n") + "\n";
    let texts = page.texts();
    assert!(
        has(&texts, "fresh") && has(&texts, tr_views!(new_file)),
        "{texts:?}"
    );
}

#[test]
fn a_series_without_an_upstream_says_so_and_keeps_the_diff() {
    let mut page = Page::new("fix", UpstreamBases::default());
    page.snapshot.patch_series[0].upstream_url = None;
    let texts = page.texts();
    assert!(has(&texts, tr_views!(no_upstream)) && has(&texts, "+thread"));
    assert!(page.bases.wanted.is_empty());
}

#[test]
fn an_external_page_shows_its_patches_or_its_upstream_file() {
    let mut snapshot = series();
    let overlay = snapshot.overlays[0].id.clone();
    let mut state = OverlayState::default();
    let mut bases = loaded();
    let mut show = |snapshot: &WorkspaceSnapshot, bases: &mut UpstreamBases| {
        Stage::new()
            .texts(|ui, theme| overlay_view(ui, snapshot, &overlay, (&mut state, bases), theme))
    };
    assert!(has(&show(&snapshot, &mut bases), "thread"));

    snapshot.catalog_add_ons[0].patch_series = None;
    snapshot.overlays[0].mode = OverlayMode::AsIs;
    snapshot.overlays[0].upstream = URL.into();
    snapshot.overlays[0].pin = PIN.into();
    let texts = show(&snapshot, &mut bases);
    assert!(
        texts.iter().any(|text| text.contains("line40")),
        "{texts:?}"
    );
    assert!(!has(&texts, "thread"));
}

#[test]
fn an_overlay_folder_owns_only_paths_below_it() {
    for (path, folder, expected) in [
        ("skills/a/SKILL.md", "skills/a", true),
        ("skills/ab/SKILL.md", "skills/a", false),
        ("skills/a/notes.md", "./skills/a/SKILL.md", true),
        ("any.md", ".", true),
    ] {
        assert_eq!(is_under(path, folder), expected, "{path}{folder}");
    }
    assert_eq!(pinned(Some("tool"), Some("v1")), None);
    assert_eq!(pinned(Some(URL), Some("")), None);
}

#[test]
fn long_lines_wrap_and_far_lines_fold() {
    let text = "one·two·three".replace('·', " ");
    let parts: Vec<_> = wrapped(&text, 8)
        .into_iter()
        .map(|part| &text[part])
        .collect();
    assert_eq!(parts.concat(), text);
    assert!(parts.len() == 2 && parts[1] == "three", "{parts:?}");
    let wide = "é".repeat(20);
    assert_eq!(wrapped(&wide, 8).len(), 3);

    let base = numbered(|_| None);
    let after = numbered(|line| (line == 20).then_some("x"));
    let lines = compare_lines(&base, &after);
    let folded = rows(&lines, 80, &|_| false);
    let gaps: Vec<_> = folded
        .iter()
        .filter_map(|row| match row {
            Row::Gap { count, .. } => Some(*count),
            Row::Line { .. } => None,
        })
        .collect();
    assert_eq!(gaps, [16, 17]);
    assert_eq!(rows(&lines, 80, &|_| true).len(), lines.len());
}

fn added(path: &str, text: &str) -> String {
    let lines = ["--- /dev/null", &["+++ b/", path].concat(), "@@ -0,0 +1 @@"];
    lines.join("\n") + "\n+" + text + "\n"
}

#[test]
fn a_preview_marks_a_result_with_parts_that_did_not_fit() {
    let mut page = Page::new("polish", loaded());
    page.press(tr_views!(patched_preview));
    assert!(!has(&page.texts(), tr_views!(incomplete_preview)));
    page.snapshot.files[1].content = patch(20, "wool", "needle");
    let texts = page.texts();
    let detail = format!(tr_views!(failed_hunks_fmt), count = 1);
    assert!(has(&texts, tr_views!(incomplete_preview)) && has(&texts, &detail));
}

#[test]
fn cumulative_mode_keeps_the_files_of_earlier_patches() {
    let mut page = Page::new("polish", loaded());
    page.snapshot.files[0].content += &added("sort/extra.md", "early");
    page.snapshot.files[0].content += &added("other/far.md", "distant");
    let key = (URL.to_owned(), PIN.to_owned());
    assert!(!has(&page.texts(), "early") && page.bases.wanted.is_empty());
    page.press(tr_views!(cumulative));
    page.texts();
    let asked = ["other/far.md", "sort/extra.md"].map(str::to_owned);
    assert_eq!(page.bases.wanted[&key], asked.clone().into());
    page.bases.arrive(&key, &asked, Default::default());
    let texts = page.texts();
    for wanted in ["early", "distant", "needle"] {
        assert!(has(&texts, wanted), "{wanted}{texts:?}");
    }
    let overlay = page.snapshot.overlays[0].id.clone();
    let texts = Stage::new().texts(|ui, theme| {
        let state = (&mut page.state, &mut page.bases);
        overlay_view(ui, &page.snapshot, &overlay, state, theme)
    });
    assert!(has(&texts, "early") && !has(&texts, "distant"), "{texts:?}");
}

#[test]
fn an_external_asks_only_for_the_files_it_shows() {
    let mut page = Page::new("fix", UpstreamBases::default());
    page.snapshot.files[0].content += &added("other/far.md", "distant");
    page.snapshot.files[1].content += &added("sort/later.md", "late");
    let overlay = page.snapshot.overlays[0].id.clone();
    Stage::new().texts(|ui, theme| {
        let state = (&mut page.state, &mut page.bases);
        overlay_view(ui, &page.snapshot, &overlay, state, theme)
    });
    let key = (URL.to_owned(), PIN.to_owned());
    assert_eq!(page.bases.wanted[&key], [TARGET.to_owned()].into());
}

#[test]
fn a_huge_cumulative_change_says_that_it_is_approximate() {
    let mut page = Page::new("polish", UpstreamBases::default());
    let lines = |mark: &str| -> Vec<String> {
        let names = (0..1001).map(|line: usize| [mark, &line.to_string()].concat());
        names.collect()
    };
    let head = ["@@ -1,1001 ", "+1,1001 @@"].concat();
    let head = ["--- a/sort/SKILL.md", "+++ b/sort/SKILL.md", &head].join("\n");
    let change = [lines("-a"), lines("+b")].concat().join("\n");
    page.snapshot.files[0].content = [head, change].join("\n") + "\n";
    page.snapshot.files[1].content = String::from("--- a/sort/SKILL.md\n+++ b/sort/SKILL.md\n");
    let key = (URL.to_owned(), PIN.to_owned());
    let found = [(TARGET.to_owned(), lines("a").join("\n") + "\n")].into();
    page.bases.arrive(&key, &[TARGET.to_owned()], found);
    assert!(!has(&page.texts(), tr_views!(approximate_comparison)));
    page.press(tr_views!(cumulative));
    assert!(has(&page.texts(), tr_views!(approximate_comparison)));
}

#[test]
fn a_runtime_patch_opens_as_a_document_and_never_joins_the_skill_patches() {
    let mut page = Page::new("polish", loaded());
    let file = page.file.clone();
    page.snapshot.documents.push(RuleDocument {
        id: file.clone(),
        title: "Polish".into(),
        scope: Scope::Global,
        kind: DocumentKind::PatchDiff,
        relative_path: file.to_string(),
        token_count: 0,
    });
    let listed = |snapshot: &WorkspaceSnapshot, count: usize| {
        let label = [tr_views!(patch_series), &count.to_string()].join(" · ");
        let texts = Stage::new().texts(|ui, theme| {
            let state = (&mut OverlayState::default(), &mut UpstreamBases::default());
            overlay_overview(ui, snapshot, ViewFilter::everything(), state, theme)
        });
        assert!(has(&texts, &label), "{label}{texts:?}");
    };
    listed(&page.snapshot, 1);
    assert!(has(&page.texts(), tr_views!(cumulative)));

    page.snapshot.patch_series[0].artifact = "runtime".into();
    listed(&page.snapshot, 0);
    let texts = page.texts();
    assert!(has(&texts, "Polish"), "{texts:?}");
    assert!(!has(&texts, tr_views!(cumulative)));
}
