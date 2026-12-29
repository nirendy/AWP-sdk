use awp_core::*;
use awp_workspace::*;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

fn starter_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/starter")
}

fn starter() -> WorkspaceSnapshot {
    load_workspace(&LoadOptions {
        root: starter_root(),
        vault: None,
    })
    .unwrap()
}

fn place(snapshot: &WorkspaceSnapshot, file: &FileId, needle: &str) -> (usize, usize) {
    let content = &snapshot.file(file).unwrap().content;
    let before = &content[..content.find(needle).unwrap() + needle.len()];
    let line = before.rsplit('\n').next().unwrap();
    (before.matches('\n').count() + 1, line.chars().count() + 1)
}

fn suggested(snapshot: &WorkspaceSnapshot, text: &str) -> Vec<String> {
    let file = FileId::new("trial.awp");
    let snapshot = apply_in_memory_edit(snapshot, &file, text.into());
    let (line, col) = place(&snapshot, &file, text);
    completions(&snapshot, &file, line, col)
        .into_iter()
        .map(|item| item.insert_text)
        .collect()
}

#[test]
fn the_starter_is_clean_and_shows_every_skill_kind() {
    let snapshot = starter();
    assert!(
        snapshot.diagnostics.is_empty(),
        "{:#?}",
        snapshot.diagnostics
    );
    let kinds: BTreeSet<_> = snapshot.skills.iter().map(|skill| skill.kind).collect();
    assert_eq!(kinds.len(), 6);
    let ids: Vec<_> = snapshot.files.iter().map(|file| file.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "base.awp",
            "glossary.awp",
            "guards.awp",
            "overlays.awp",
            "skills.awp",
            "workflows.awp"
        ]
    );
    let report = measure(&snapshot);
    assert_eq!(report.skills.len(), snapshot.skills.len());
    let profile = &report.profiles[0];
    assert!(profile.always_on_tokens > 0);
    assert!(profile.always_on_tokens <= profile.limit_tokens.unwrap());
}

fn states(snapshot: &WorkspaceSnapshot, out: &Path) -> Vec<(String, DriftState)> {
    let drift = check_drift(snapshot, out).unwrap();
    drift
        .entries
        .into_iter()
        .map(|entry| (entry.relative_path, entry.state))
        .collect()
}

#[test]
fn compiled_output_carries_every_linked_companion() {
    let snapshot = starter();
    let out = tempfile::tempdir().unwrap();
    let report = compile_to_dir(&snapshot, out.path()).unwrap();
    let mut links = BTreeSet::new();
    for skill in &snapshot.compiled_skills {
        let path = out.path().join(&skill.relative_path);
        let markdown = fs::read_to_string(&path).unwrap();
        assert_eq!(markdown, skill.markdown);
        for link in markdown.split("](").skip(1) {
            let link = link.split(')').next().unwrap();
            links.insert(path.parent().unwrap().join(link));
        }
    }
    assert_eq!(snapshot.compiled_skills.len(), 13);
    assert_eq!(links.len(), 9);
    for link in &links {
        let name = link.file_name().unwrap();
        let source = ["docs", "data"]
            .map(|folder| starter_root().join(folder).join(name))
            .into_iter()
            .find(|path| path.is_file())
            .unwrap();
        assert_eq!(fs::read(link).unwrap(), fs::read(source).unwrap());
    }
    let written: BTreeSet<_> = report.written.iter().cloned().collect();
    assert_eq!(written.len(), 13 + 9 + 1);
    assert!(links.is_subset(&written));
    assert!(written.contains(&report.graph));
    assert!(written.iter().all(|path| path.is_absolute()));
    let listed: Vec<String> = serde_json::from_slice(&fs::read(&report.manifest).unwrap()).unwrap();
    let listed: BTreeSet<_> = listed.iter().map(|path| out.path().join(path)).collect();
    assert_eq!(listed, written);
}

#[test]
fn compiled_output_is_clean_until_a_file_changes_disappears_or_is_left_behind() {
    let snapshot = starter();
    let out = tempfile::tempdir().unwrap();
    let absent = states(&snapshot, &out.path().join("absent"));
    assert_eq!(absent.len(), 13 + 9 + 2);
    assert!(
        absent
            .iter()
            .all(|(_, state)| *state == DriftState::Missing)
    );
    let report = compile_to_dir(&snapshot, out.path()).unwrap();
    assert_eq!(states(&snapshot, out.path()), []);

    fs::write(out.path().join("review-draft/SKILL.md"), "edited").unwrap();
    fs::write(out.path().join("severity-matrix/data/matrix.md"), "edited").unwrap();
    fs::remove_file(out.path().join("review-draft/docs/review-guide.md")).unwrap();
    fs::remove_file(&report.graph).unwrap();
    fs::create_dir(out.path().join("retired")).unwrap();
    fs::write(out.path().join("retired/SKILL.md"), "old").unwrap();
    fs::write(out.path().join("review-draft/docs/README.md"), "mine").unwrap();
    assert_eq!(
        states(&snapshot, out.path()),
        [
            ("graph.json".into(), DriftState::Missing),
            ("retired/SKILL.md".into(), DriftState::Orphaned),
            ("review-draft/SKILL.md".into(), DriftState::Changed),
            (
                "review-draft/docs/review-guide.md".into(),
                DriftState::Missing
            ),
            ("severity-matrix/data/matrix.md".into(), DriftState::Changed),
        ]
    );
}

#[test]
fn a_retired_companion_stays_reported_until_it_is_deleted() {
    let snapshot = starter();
    let out = tempfile::tempdir().unwrap();
    compile_to_dir(&snapshot, out.path()).unwrap();
    let skills = FileId::new("skills.awp");
    let content = &snapshot.file(&skills).unwrap().content;
    let content = content.replace("  attach \"data/matrix.md\"\n", "");
    let trimmed = apply_in_memory_edit(&snapshot, &skills, content);
    let retired = [
        "reference/severity-matrix/data/matrix.md",
        "severity-matrix/data/matrix.md",
    ];
    let orphans = retired.map(|path| (path.to_owned(), DriftState::Orphaned));
    let before = states(&trimmed, out.path());
    assert!(orphans.iter().all(|orphan| before.contains(orphan)));
    for _ in 0..2 {
        compile_to_dir(&trimmed, out.path()).unwrap();
        assert_eq!(states(&trimmed, out.path()), orphans);
    }
    for path in retired {
        fs::remove_file(out.path().join(path)).unwrap();
    }
    assert_eq!(states(&trimmed, out.path()), []);
}

#[test]
fn broken_or_colliding_skills_are_never_written() {
    let out = tempfile::tempdir().unwrap();
    let twin = FileId::new("twin.awp");
    let colliding = apply_in_memory_edit(
        &starter(),
        &twin,
        "module twin skill ReviewDraft : prompt { trigger \"Again\" body \"Again.\" }".into(),
    );
    assert!(colliding.diagnostics.iter().any(|item| matches!(
        &item.code,
        DiagnosticCode::DuplicateSymbol { symbol } if symbol == "review-draft/SKILL.md"
    )));
    assert!(compile_to_dir(&colliding, out.path()).is_err());
    let broken = apply_in_memory_edit(&starter(), &twin, "module twin skill".into());
    assert!(compile_to_dir(&broken, out.path()).is_err());
    assert_eq!(fs::read_dir(out.path()).unwrap().count(), 0);
}

#[test]
fn a_rename_refuses_a_name_that_another_module_already_compiles_to() {
    let snapshot = starter();
    let id = SkillId::new("overlays#skill:commit-message").into();
    let error = plan_rename(&snapshot, &id, "SeverityMatrix").unwrap_err();
    assert!(
        error.to_string().contains("severity-matrix/SKILL.md"),
        "{error}"
    );
    let edits = plan_rename(&snapshot, &id, "CommitText").unwrap();
    assert_eq!(apply_edits(&snapshot, &edits).unwrap().stats.error_count, 0);
}

#[test]
fn completions_follow_the_cursor_context() {
    let snapshot = starter();
    let offered = |text: &str| suggested(&snapshot, text);
    assert_eq!(offered("mod"), ["module"]);
    assert_eq!(
        offered("module trial pr"),
        ["premise", "principle", "profile"]
    );
    assert_eq!(offered("module trial skill A : ro"), ["router"]);
    assert_eq!(
        offered("module trial principle A from Limited"),
        ["base.LimitedAttention"]
    );
    assert_eq!(
        offered("module trial skill A : rule { use base.Ch"),
        ["base.CheckedWork"]
    );
    assert_eq!(
        offered("module trial skill A : rule { drop base.C"),
        Vec::<String>::new()
    );
    assert_eq!(
        offered("module trial guard A { mode "),
        ["block", "warn", "audit"]
    );
    assert_eq!(
        offered("module trial skill A : router { route \"x\" -> "),
        ["invoke", "consult", "tell_user"]
    );
    assert_eq!(
        offered("module trial skill A : router { route \"x\" -> invoke Sum"),
        ["skills.SummarizeChange"]
    );
    assert_eq!(
        offered("module trial workflow A { step 1 B { title \"B\" skill skills.Pub"),
        ["skills.PublishRelease"]
    );
    assert_eq!(
        offered("module trial bundle Mine { } skill A : rule { use M"),
        ["Mine"]
    );
    assert!(offered("module trial skill A : rule { trigger \"use ").is_empty());
    assert!(offered("module trial skill A : prompt { body \"\"\"\nuse ").is_empty());
}

#[test]
fn navigation_connects_a_qualified_reference_to_its_declaration() {
    let snapshot = starter();
    let skills = FileId::new("skills.awp");
    let (line, col) = place(&snapshot, &skills, "use base.ClearWr");
    let id = symbol_at(&snapshot, &skills, line, col).unwrap();
    assert_eq!(id.as_str(), "base#bundle:clear-writing");
    let target = goto_definition(&snapshot, &skills, line, col).unwrap();
    assert_eq!(target.file.as_str(), "base.awp");
    let card = hover(&snapshot, &skills, line, col).unwrap();
    assert!(
        card.details
            .contains(&("prove".into(), "base#outcome:reader-can-act".into()))
    );
    assert_eq!(card.span.file, skills);
    let uses = find_references(&snapshot, &id, false);
    assert_eq!(uses.len(), 2);
    assert!(!uses.contains(&target));
    assert_eq!(find_references(&snapshot, &id, true)[0], target);

    for query in [
        "base#bundle:clear-writing",
        "base.ClearWriting",
        "ClearWriting",
        "clear-writing",
    ] {
        let found = resolve_symbol(&snapshot, query);
        assert_eq!(found.len(), 1, "{query}");
        assert_eq!(found[0].id, id);
    }
    assert!(resolve_symbol(&snapshot, "Absent").is_empty());
    assert!(Path::new(snapshot.file_path(&skills).unwrap()).is_absolute());
}
