use awp_core::*;
use awp_workspace::*;
use std::fs;
#[cfg(unix)]
use std::{
    fs::Permissions,
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    process::Command,
};
use tempfile::TempDir;

const RULES: &str = r#"module rules
premise Drift "Notes go stale." { status accepted when_false "Notes never change." }
principle Check from Drift { status accepted rule "Check the notes." }
bundle Habits { use Check }
"#;
const GUIDE: &str = r#"module guide
term Draft { definition "An open document." avoid "sketch" }
skill Édit : reference {
  trigger "Édit a sketch"
  body "Use the table."
  attach "data/table.md"
}
skill Review : rule { trigger "Review notes" use rules.Check, rules.Habits drop rules.Check }
"#;

fn workspace(files: &[(&str, &str)]) -> (TempDir, WorkspaceSnapshot) {
    let root = tempfile::tempdir().unwrap();
    for (path, content) in files {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    let snapshot = load(&root);
    (root, snapshot)
}

fn load(root: &TempDir) -> WorkspaceSnapshot {
    load_workspace(&LoadOptions {
        root: root.path().into(),
        vault: None,
    })
    .unwrap()
}

fn sample() -> (TempDir, WorkspaceSnapshot) {
    workspace(&[
        ("rules.awp", RULES),
        ("notes/guide.awp", GUIDE),
        ("notes/data/table.md", "abc"),
    ])
}

fn check_id() -> AnyEntityId {
    PrincipleId::new("rules#principle:check").into()
}

#[test]
fn attachments_use_the_owner_folder_and_never_leave_the_workspace() {
    let (root, snapshot) = sample();
    let digest = |snapshot: &WorkspaceSnapshot| {
        let skill = SkillId::new("guide#skill:édit");
        snapshot.skill(&skill).unwrap().attachments[0]
            .sha256
            .clone()
    };
    let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(digest(&snapshot).as_deref(), Some(abc));

    fs::write(root.path().join("shared.md"), "abc").unwrap();
    let guide = FileId::new("notes/guide.awp");
    let attach = |path: &str| {
        let text = GUIDE.replace("data/table.md", path);
        let edited = apply_in_memory_edit(&snapshot, &guide, text);
        let missing = edited.diagnostics.iter().any(|item| {
            matches!(&item.code, DiagnosticCode::MissingAttachment { path: found } if found == path)
        });
        let digest = digest(&edited);
        assert_eq!(missing, digest.is_none(), "{path}");
        digest
    };
    assert_eq!(attach("shared.md").as_deref(), Some(abc));
    assert_eq!(attach("../shared.md"), None);
    let outside = tempfile::NamedTempFile::new_in(root.path().parent().unwrap()).unwrap();
    let name = outside.path().file_name().unwrap().to_str().unwrap();
    assert!(outside.path().is_file());
    assert_eq!(attach(&format!("../../{name}")), None);
    assert_eq!(attach(outside.path().to_str().unwrap()), None);
    assert_eq!(attach("data"), None);
}

#[cfg(unix)]
#[test]
fn a_linked_attachment_resolves_only_inside_the_workspace() {
    let (root, snapshot) = sample();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("table.md"), "abc").unwrap();
    let data = root.path().join("notes/data");
    let resolves = || reanalyze(&snapshot).stats.error_count == 0;
    fs::rename(&data, root.path().join("moved")).unwrap();
    assert!(!resolves());
    symlink(root.path().join("moved"), &data).unwrap();
    assert!(resolves());
    fs::remove_file(&data).unwrap();
    symlink(outside.path(), &data).unwrap();
    assert!(!resolves());
}

#[cfg(unix)]
#[test]
fn saving_never_follows_a_link_or_opens_a_special_file() {
    let (root, snapshot) = sample();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("guide.awp");
    fs::write(&target, "mine").unwrap();
    let rules = FileId::new("rules.awp");
    let guide = FileId::new("notes/guide.awp");
    let edited = apply_in_memory_edit(&snapshot, &rules, format!("{RULES}\n"));
    let refused = |place: &str| {
        let error = save_files(&edited, &[rules.clone(), guide.clone()]).unwrap_err();
        assert!(error.to_string().contains(place), "{error}");
        assert_eq!(
            fs::read_to_string(root.path().join("rules.awp")).unwrap(),
            RULES
        );
        assert_eq!(fs::read_to_string(&target).unwrap(), "mine");
    };

    let disk = root.path().join("notes/guide.awp");
    fs::remove_file(&disk).unwrap();
    symlink(&target, &disk).unwrap();
    refused("notes/guide.awp");
    fs::remove_file(&disk).unwrap();
    let made = Command::new("mkfifo").arg(&disk).status().unwrap();
    assert!(made.success());
    refused("notes/guide.awp");
    fs::remove_file(&disk).unwrap();
    fs::create_dir(&disk).unwrap();
    refused("notes/guide.awp");
    fs::remove_dir_all(root.path().join("notes")).unwrap();
    symlink(outside.path(), root.path().join("notes")).unwrap();
    refused("notes");
}

#[cfg(unix)]
#[test]
fn saving_replaces_the_file_and_keeps_its_permissions() {
    let (root, snapshot) = sample();
    let rules = FileId::new("rules.awp");
    let disk = root.path().join("rules.awp");
    let edited = apply_in_memory_edit(&snapshot, &rules, format!("{RULES}\n"));
    fs::set_permissions(&disk, Permissions::from_mode(0o640)).unwrap();
    save_files(&edited, std::slice::from_ref(&rules)).unwrap();
    assert_eq!(fs::read_to_string(&disk).unwrap(), format!("{RULES}\n"));
    assert_eq!(fs::metadata(&disk).unwrap().mode() & 0o777, 0o640);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);
    fs::set_permissions(&disk, Permissions::from_mode(0o440)).unwrap();
    assert!(save_files(&snapshot, &[rules]).is_err());
}

#[test]
fn a_glossary_fix_changes_only_the_avoided_word_and_stays_in_memory_until_saved() {
    let (root, snapshot) = sample();
    let [diagnostic] = snapshot.diagnostics.as_slice() else {
        panic!("{:#?}", snapshot.diagnostics);
    };
    let fixed = apply_quick_fix(&snapshot, diagnostic).unwrap();
    let guide = FileId::new("notes/guide.awp");
    let source = fixed.file(&guide).unwrap();
    assert_eq!(source.content, GUIDE.replace("a sketch", "a Draft"));
    assert_eq!(source.version, snapshot.file(&guide).unwrap().version + 1);
    assert!(fixed.diagnostics.is_empty());
    let disk = root.path().join("notes/guide.awp");
    assert_eq!(fs::read_to_string(&disk).unwrap(), GUIDE);
    save_files(&fixed, &[guide]).unwrap();
    assert_eq!(fs::read_to_string(&disk).unwrap(), source.content);

    let mut outdated = diagnostic.clone();
    outdated.quick_fix.as_mut().unwrap().span.end_byte = GUIDE.len() + 1;
    assert!(apply_quick_fix(&snapshot, &outdated).is_none());
    outdated.quick_fix = None;
    assert!(apply_quick_fix(&snapshot, &outdated).is_none());
}

#[test]
fn a_rename_updates_each_module_and_keeps_every_link() {
    let (_root, snapshot) = sample();
    let edits = plan_rename(&snapshot, &check_id(), "VérifyNotes").unwrap();
    assert_eq!(edits.len(), 4);
    let renamed = apply_edits(&snapshot, &edits).unwrap();
    assert_eq!(renamed.stats.error_count, 0, "{:#?}", renamed.diagnostics);
    let content = |file: &str| renamed.file(&FileId::new(file)).unwrap().content.clone();
    assert_eq!(
        content("notes/guide.awp"),
        GUIDE.replace("rules.Check", "rules.VérifyNotes")
    );
    assert_eq!(
        content("rules.awp"),
        RULES
            .replace("principle Check", "principle VérifyNotes")
            .replace("use Check", "use VérifyNotes")
    );
    let id = PrincipleId::new("rules#principle:vérify-notes").into();
    assert_eq!(find_references(&renamed, &id, true).len(), 4);

    let mut overlapping = edits.clone();
    overlapping.push(edits[0].clone());
    assert!(apply_edits(&snapshot, &overlapping).is_err());
}

#[test]
fn a_rename_refuses_names_and_states_that_would_break_links() {
    let (_root, snapshot) = sample();
    for name in [
        "",
        "two words",
        "a.b",
        "-",
        "1:2",
        "use",
        "Habits",
        "habits",
        "A->B",
    ] {
        assert!(plan_rename(&snapshot, &check_id(), name).is_err(), "{name}");
    }
    assert!(plan_rename(&snapshot, &check_id(), "Drift").is_ok());
    assert!(
        plan_rename(&snapshot, &check_id(), "Check")
            .unwrap()
            .is_empty()
    );
    let broken = apply_in_memory_edit(
        &snapshot,
        &FileId::new("notes/guide.awp"),
        format!("{GUIDE}\nskill Late : rule {{ use rules.Check"),
    );
    let error = plan_rename(&broken, &check_id(), "Verify").unwrap_err();
    assert!(error.to_string().contains("notes/guide.awp"), "{error}");
}

#[test]
fn a_new_file_stays_inside_the_workspace() {
    let (root, snapshot) = sample();
    let fresh = FileId::new("more/new.awp");
    let content = "module more\nbundle Extra { use rules.Check }\n";
    let added = apply_in_memory_edit(&snapshot, &fresh, content.into());
    assert_eq!(find_references(&added, &check_id(), false).len(), 4);
    save_files(&added, &[fresh]).unwrap();
    assert_eq!(load(&root).files.len(), 3);
    for path in ["../escape.awp", "/escape.awp", "notes.txt"] {
        let same = apply_in_memory_edit(&snapshot, &FileId::new(path), content.into());
        assert_eq!(same, snapshot, "{path}");
    }
}
