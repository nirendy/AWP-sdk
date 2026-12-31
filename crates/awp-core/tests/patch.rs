use awp_core::{DiffLineKind::*, *};

const FIRST: &str = "diff --git a/doc b/doc\n--- a/doc\n+++ b/doc\n@@ -1 +1,2 @@\n-a\n+A\n+extra\n@@ -3 +4 @@\n-c\n+C\n";
const SECOND: &str = "--- a/doc\n+++ b/doc\n@@ -1,3 +1,2 @@\n A\n-extra\n-b\n+B\n--- /dev/null\n+++ b/new\n@@ -0,0 +1 @@\n+ok\n";

#[test]
fn selection_preserves_hunk_positions_and_compares_to_original() {
    assert_eq!(
        patch_target_paths("diff --git a/a/doc b/a/doc\ndiff --git a/b/doc b/b/doc\n"),
        ["a/doc", "b/doc"]
    );
    let patch = format!("{FIRST}{SECOND}--- a/gone\n+++ /dev/null\n@@ -1 +0,0 @@\n-old\n");
    assert_eq!(patch_target_paths(&patch), ["doc", "new", "gone"]);
    assert_eq!(patch_target_files(&patch)[0].hunks, 3);
    let view = apply_patch_series("doc", "a\nb\nc\n", &[FIRST, SECOND], 1);
    assert_eq!(view.failed_hunks, 0);
    assert_eq!(view.before_selected, "A\nextra\nb\nC\n");
    assert_eq!(view.after_selected, "A\nB\nC\n");
    let rows: Vec<_> = view
        .selected_lines
        .iter()
        .map(|l| (l.kind, l.old_line, l.new_line))
        .collect();
    assert_eq!(
        rows,
        [
            (Context, Some(1), Some(1)),
            (Removed, Some(2), None),
            (Removed, Some(3), None),
            (Added, None, Some(2)),
            (Context, Some(4), Some(3))
        ]
    );
    assert_eq!(
        view.cumulative_lines
            .iter()
            .filter(|l| l.kind == Removed)
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>(),
        ["a", "b", "c"]
    );
    assert_eq!(
        apply_patch_series("new", "", &[SECOND], 0).after_selected,
        "ok\n"
    );
    assert_eq!(
        apply_patch_series("gone", "old\n", &[&patch], 0).after_selected,
        ""
    );
}

#[test]
fn shifted_hunks_recover_but_mismatches_leave_input_intact() {
    let patch = "diff --git a/doc b/doc\n@@ -1 +1 @@\n-old\n+new\n@@ -2 +2 @@\n-wrong\n+bad\n@@ -3 +3 @@\n-end\n\\ No newline at end of file\n+done\n\\ No newline at end of file\n";
    let view = apply_patch_series("doc", "header\nold\nother\nend", &[patch], 0);
    assert_eq!(view.after_selected, "header\nnew\nother\ndone");
    assert_eq!(view.failed_hunks, 1);
    assert_eq!(view.cumulative_lines[3].kind, Context);
}

#[test]
fn labels_support_network_and_scp_urls() {
    for prefix in ["https://host/", "http://host/", "ssh://host/", "git@host:"] {
        assert_eq!(
            upstream_repo_label(&format!("{prefix}team/project.git/")),
            "team/project"
        );
    }
    assert_eq!(upstream_repo_label("local"), "local");
}

#[test]
fn repository_keys_ignore_the_transport_but_never_the_host() {
    let same = [
        "https://Host.example/team/app.git",
        "git@host.example:team/app",
        "ssh://git@host.example/team/app/",
    ];
    for url in same {
        assert_eq!(upstream_repo_key(url), "host.example/team/app");
    }
    let urls = [
        same[0],
        same[1],
        "https://other.example/team/app",
        "https://other.example/deep/team/app",
        "https://other.example/team/tool",
        "local",
    ];
    let titles = upstream_repo_titles(urls.into_iter());
    let titles: Vec<_> = titles.values().map(String::as_str).collect();
    assert_eq!(
        titles,
        [
            "team/app · host.example",
            "local",
            "team/app · other.example/deep",
            "team/app · other.example",
            "team/tool",
        ]
    );
}

#[test]
fn a_comparison_over_the_limit_reports_itself_as_approximate() {
    let numbered =
        |mark: &str| -> String { (0..1001).map(|line| format!("{mark}{line}\n")).collect() };
    let (base, after) = (numbered("a"), numbered("b"));
    let signed = |sign: &str, text: &str| -> String {
        text.lines().map(|line| format!("{sign}{line}\n")).collect()
    };
    let patch = [
        "--- a/doc\n+++ b/doc\n@@ -1,1001 +1,1001 @@\n",
        &signed("-", &base),
        &signed("+", &after),
    ]
    .concat();
    let view = apply_patch_series("doc", &base, &[&patch], 0);
    assert_eq!((view.failed_hunks, &view.after_selected), (0, &after));
    assert!(view.cumulative_approximate);
    let view = apply_patch_series("doc", "a\nb\nc\n", &[FIRST], 0);
    assert!(!view.cumulative_approximate);
}

#[test]
fn editing_a_later_patch_keeps_earlier_changes_and_sibling_files_out_of_its_diff() {
    let apply = |text: &str| apply_patch_series("doc", "a\nb\nc\n", &[FIRST, text], 1);
    let edit = PatchEdit::new(SECOND, SECOND, apply(SECOND)).unwrap();
    let edited = "A\nchanged\nC";
    let patch = edit.derive(edited);
    assert!(patch.ends_with(SECOND.split_at(SECOND.find("--- /dev/null").unwrap()).1));
    assert_eq!(apply(&patch).failed_hunks, 0);
    assert_eq!(apply(&patch).after_selected, edited);
    let reverted = edit.derive(&edit.file.before_selected);
    assert_eq!(patch_target_paths(&reverted), ["new"]);
    let restored = PatchEdit::new(&reverted, SECOND, apply(&reverted)).unwrap();
    assert_eq!(apply(&restored.derive(edited)).after_selected, edited);
}
