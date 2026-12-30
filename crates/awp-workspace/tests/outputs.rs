use awp_core::WorkspaceSnapshot;
use awp_workspace::*;
use std::fs;
use tempfile::TempDir;

const SKILLS: &str = r#"module skills
skill Review : reference { trigger "Review." body "Read it." attach "notes.md" }
skill Writing : reference { trigger "Write." body "Read it." attach "review/notes.md" }
loadout Writing { include Review }
"#;

fn workspace(skills: &str, notes: [&str; 2]) -> (TempDir, WorkspaceSnapshot) {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("skills.awp"), skills).unwrap();
    fs::write(root.path().join("notes.md"), notes[0]).unwrap();
    fs::create_dir(root.path().join("review")).unwrap();
    fs::write(root.path().join("review/notes.md"), notes[1]).unwrap();
    let options = LoadOptions {
        root: root.path().into(),
        vault: None,
    };
    let snapshot = load_workspace(&options).unwrap();
    assert_eq!(snapshot.stats.error_count, 0, "{:#?}", snapshot.diagnostics);
    (root, snapshot)
}

fn refusal(snapshot: &WorkspaceSnapshot) -> String {
    let out = tempfile::tempdir().unwrap();
    let error = compile_to_dir(snapshot, out.path()).unwrap_err();
    assert_eq!(fs::read_dir(out.path()).unwrap().count(), 0);
    format!("{error:#}")
}

#[test]
fn a_companion_that_changed_after_analysis_stops_the_compile() {
    let (root, snapshot) = workspace(SKILLS, ["same", "same"]);
    let notes = root.path().join("notes.md");
    fs::write(&notes, "other").unwrap();
    let error = refusal(&snapshot);
    assert!(error.contains("notes.md changed"), "{error}");
    fs::remove_file(&notes).unwrap();
    let error = refusal(&snapshot);
    assert!(error.contains("Cannot read notes.md"), "{error}");
}

#[test]
fn two_sources_share_a_destination_only_with_equal_bytes() {
    let out = tempfile::tempdir().unwrap();
    let (_root, equal) = workspace(SKILLS, ["same", "same"]);
    compile_to_dir(&equal, out.path()).unwrap();
    assert!(check_drift(&equal, out.path()).unwrap().is_clean());
    let (_root, different) = workspace(SKILLS, ["one", "two"]);
    let error = refusal(&different);
    assert!(error.contains("writing/review/notes.md"), "{error}");
}

#[test]
fn a_companion_never_takes_the_place_of_a_skill_folder() {
    let skills = SKILLS
        .replace("loadout Writing", "loadout Shared")
        .replace("skill Writing", "skill Shared")
        .replace("review/notes.md", "review");
    let (root, snapshot) = workspace(&SKILLS.replace("review/notes.md", "notes.md"), ["a", "a"]);
    fs::remove_dir_all(root.path().join("review")).unwrap();
    fs::write(root.path().join("review"), "a file").unwrap();
    let file = snapshot.files[0].id.clone();
    let snapshot = apply_in_memory_edit(&snapshot, &file, skills);
    assert_eq!(snapshot.stats.error_count, 0, "{:#?}", snapshot.diagnostics);
    let error = refusal(&snapshot);
    assert!(error.contains("shared/review"), "{error}");
}

#[test]
fn a_damaged_list_of_generated_files_is_reported_and_never_followed() {
    let (_root, snapshot) = workspace(SKILLS, ["same", "same"]);
    let out = tempfile::tempdir().unwrap();
    let report = compile_to_dir(&snapshot, out.path()).unwrap();
    for damaged in ["[", r#"["../outside.md"]"#] {
        fs::write(&report.manifest, damaged).unwrap();
        assert!(check_drift(&snapshot, out.path()).is_err());
        assert!(compile_to_dir(&snapshot, out.path()).is_err());
    }
    fs::remove_file(&report.manifest).unwrap();
    assert!(!check_drift(&snapshot, out.path()).unwrap().is_clean());
    compile_to_dir(&snapshot, out.path()).unwrap();
    assert!(check_drift(&snapshot, out.path()).unwrap().is_clean());
}

#[cfg(unix)]
#[test]
fn compiling_never_writes_through_a_link() {
    use std::os::unix::fs::symlink;

    let (_root, snapshot) = workspace(SKILLS, ["same", "same"]);
    let outside = tempfile::tempdir().unwrap();
    let mine = outside.path().join("SKILL.md");
    fs::write(&mine, "mine").unwrap();
    let out = tempfile::tempdir().unwrap();
    let folder = out.path().join("writing");
    let refused = || {
        assert!(compile_to_dir(&snapshot, out.path()).is_err());
        assert_eq!(fs::read_to_string(&mine).unwrap(), "mine");
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 1);
        assert_eq!(fs::read_dir(out.path()).unwrap().count(), 1);
        assert!(!check_drift(&snapshot, out.path()).unwrap().is_clean());
    };
    symlink(outside.path(), &folder).unwrap();
    refused();
    fs::remove_file(&folder).unwrap();
    fs::create_dir(&folder).unwrap();
    symlink(&mine, folder.join("SKILL.md")).unwrap();
    refused();
}

#[test]
fn a_principle_reference_never_loses_its_bytes_to_a_same_named_attachment() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("base")).unwrap();
    fs::create_dir(root.path().join("skills")).unwrap();
    fs::write(
        root.path().join("base/tenets.awp"),
        "module base\npremise P \"Fact.\" { status accepted when_false \"False.\" }\nprinciple R from P { status accepted rule \"Check.\" ref \"notes.md\" }\n",
    )
    .unwrap();
    fs::write(root.path().join("base/notes.md"), "principle copy").unwrap();
    fs::write(
        root.path().join("skills/app.awp"),
        "module skills\nskill S : rule { trigger \"Use.\" goal \"Ship.\" use base.R attach \"notes.md\" }\n",
    )
    .unwrap();
    fs::write(root.path().join("skills/notes.md"), "skill copy").unwrap();
    let snapshot = load_workspace(&LoadOptions {
        root: root.path().into(),
        vault: None,
    })
    .unwrap();
    assert_eq!(snapshot.stats.error_count, 0, "{:#?}", snapshot.diagnostics);
    let error = refusal(&snapshot);
    assert!(error.contains("s/notes.md"), "{error}");
}
