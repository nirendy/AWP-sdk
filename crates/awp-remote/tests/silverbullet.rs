#![cfg(unix)]

mod common;

use awp_core::{FileId, PublishMode, SourceId, SourceOrigin, SyncState, WorkspaceSnapshot};
use awp_remote::{
    RemoteSourceSpec, ToolOverrides, WorkspaceManifest, load_cached_sources, load_manifest,
    preview_publish, publish_changes_with_tools, sync_manifest_with_tools,
};
use common::{edit, script};
use std::fs;
use tempfile::{TempDir, tempdir};

const TOOLS: &str = r#"
import json, pathlib, sys

tool = pathlib.Path(sys.argv[0])
root = tool.parent
args = sys.argv[1:]
with (root/'log').open('a') as log:
    log.write(json.dumps([tool.name]+args)+'\n')
if (root/'offline').exists():
    sys.exit('offline')
state = json.loads((root/'state').read_text())
def missing():
    print(json.dumps({'error':{'code':'not_found'}}), file=sys.stderr)
    sys.exit(3)
if tool.name == 'sb':
    assert args[:3] == ['-s','Docs','fs'] and args[-1] == '--json'
    action, path = args[3:5]
    if (root/('fail-'+action)).exists() and path == 'work/b.md':
        sys.exit('simulated failure')
    if action == 'ls':
        assert args[5] == '--recursive'
        if path == 'missing':
            missing()
        assert path == 'work' and '--glob' in args and '*.md' in args
        items = [{'path':p,'type':'file','size':len(v[0].encode()),'lastModified':v[1]} for p,v in state.items()]
        result = {'entries':items,'truncated':False}
    elif action == 'read':
        if path not in state:
            missing()
        content, stamp, rev = state[path]
        result = {'content':content, 'revision':rev}
    else:
        assert action == 'write'
        if path in state:
            assert args[5:-1] == ['--revision',state[path][2]]
        else:
            assert args[5:-1] == ['--create']
        state[path] = [sys.stdin.buffer.read().decode(), 5, '"saved"']
        (root/'state').write_text(json.dumps(state))
        result = {'revision':'"saved"','lastModified':5}
elif args[0] == 'begin':
    assert args[1] == '--' and all(p.startswith('docs/work/') for p in args[2:])
    if (root/'dirty').exists():
        sys.exit('dirty files')
    before = {p:state.get(p[5:], [None,None,'absent'])[2].strip('"') for p in args[2:]}
    if (root/'stale').exists():
        before[args[-1]] = 'stale'
    result = {'id':'t1','before':before}
elif args[0] == 'submit':
    assert args[1:4] == ['t1','-m','Save rules']
    assert args[4::2] == ['--after']*len(args[5::2])
    for arg in args[5::2]:
        path, rev = arg.split('=')
        assert path.startswith('docs/') and state[path[5:]][2] == rev
    after = dict(arg.split('=',1) for arg in args[5::2])
    result = {'id':'t1', 'after':after, 'state':'rejected' if (root/'rejected').exists() else 'committed', 'commit':'abc'}
    if (root/'wrong-id').exists():
        result['id'] = 'another'
    if (root/'wrong-path').exists():
        result['after'] = {'docs/work/other.md':'"saved"'}
    if (root/'wrong-revision').exists():
        result['after'][path] = '"wrong"'
    if (root/'extra-path').exists():
        result['after']['extra.md'] = '"saved"'
    if (root/'failed-submit').exists():
        sys.exit('submit error')
else:
    raise AssertionError(args)
print(json.dumps(result))
"#;

fn setup() -> (TempDir, WorkspaceManifest, ToolOverrides) {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    script(&root.join("sb"), TOOLS);
    script(&root.join("vault-commit"), TOOLS);
    fs::write(
        root.join("state"),
        r#"{"work/a.md":["old",1,"\"r1\""],"work/b.md":["two",2,"\"r2\""]}"#,
    )
    .unwrap();
    let path = root.join("sources.yaml");
    fs::write(
        &path,
        r#"
version: 1
name: Test
cache_dir: cache
sources:
  - kind: silverbullet
    id: docs
    label: Docs
    space: Docs
    commit_prefix: docs/
    layout:
      projects_dir: work
      standing_dirs: [work, missing]
    read_only: ["work/b.*"]
"#,
    )
    .unwrap();
    let manifest = load_manifest(&path).unwrap();
    let tools = ToolOverrides {
        sb: root.join("sb"),
        vault_commit: root.join("vault-commit"),
        ..Default::default()
    };
    (tmp, manifest, tools)
}

fn log(tmp: &TempDir) -> String {
    let path = tmp.path().join("log");
    let operations = fs::read_to_string(&path).unwrap_or_default();
    fs::write(path, "").unwrap();
    operations
}

fn ids(snapshot: &WorkspaceSnapshot) -> Vec<FileId> {
    snapshot.files.iter().map(|file| file.id.clone()).collect()
}

#[test]
fn unchanged_files_use_the_cache_and_offline_sync_preserves_the_last_copy() {
    let (tmp, manifest, tools) = setup();
    assert_eq!(
        load_cached_sources(&manifest).unwrap()[0].status.state,
        SyncState::Idle
    );
    assert!(log(&tmp).is_empty());
    let source = sync_manifest_with_tools(&manifest, &tools)
        .unwrap()
        .remove(0);
    assert_eq!(source.status.state, SyncState::Connected);
    assert!(source.file_origins["work/b.md"].is_read_only());
    let initial = log(&tmp);
    assert_eq!(initial.matches("\"read\"").count(), 2);
    assert_eq!(initial.matches("\"ls\"").count(), 2);
    assert_eq!(
        sync_manifest_with_tools(&manifest, &tools).unwrap()[0],
        source
    );
    assert_eq!(log(&tmp).matches("\"read\"").count(), 0);
    for (text, stamp) in [("new", 3), ("longer", 3)] {
        fs::write(
            tmp.path().join("state"),
            serde_json::json!({"work/a.md":[text,stamp,"r3"], "work/b.md":["two",2,"\"r2\""]})
                .to_string(),
        )
        .unwrap();
        let updated = sync_manifest_with_tools(&manifest, &tools)
            .unwrap()
            .remove(0);
        assert_eq!(updated.status.state, SyncState::Connected);
        assert_eq!(
            fs::read_to_string(updated.root.join("work/a.md")).unwrap(),
            text
        );
        assert_eq!(log(&tmp).matches("\"read\"").count(), 1);
    }
    fs::write(tmp.path().join("offline"), "").unwrap();
    let cached = load_cached_sources(&manifest).unwrap().remove(0);
    assert!(log(&tmp).is_empty());
    let offline = sync_manifest_with_tools(&manifest, &tools)
        .unwrap()
        .remove(0);
    assert!(
        matches!(offline.status.state, SyncState::Offline { detail } if detail.contains("offline"))
    );
    assert_eq!(offline.file_origins, cached.file_origins);
    assert_eq!(
        fs::read_to_string(offline.root.join("work/a.md")).unwrap(),
        "longer"
    );
}

#[test]
fn only_the_written_revisions_are_submitted_and_cached_after_commit() {
    let (tmp, manifest, tools) = setup();
    let source = sync_manifest_with_tools(&manifest, &tools)
        .unwrap()
        .remove(0);
    log(&tmp);
    let mut snapshot = edit(&source, &["work/a.md"]);
    let mut created = snapshot.files[0].clone();
    created.id = FileId::new("docs/work/new.md");
    created.content = "new file".into();
    if let SourceOrigin::SilverBullet {
        remote_path,
        revision,
        ..
    } = &mut created.origin
    {
        *remote_path = "work/new.md".into();
        *revision = None;
    }
    snapshot.files.push(created);
    let preview = preview_publish(&manifest, &snapshot, &ids(&snapshot)).unwrap();
    assert_eq!(preview[0].changes.len(), 2);
    assert_eq!(preview[0].warnings.len(), 1);
    assert_eq!(preview[0].changes[0].removed, 1);
    let result = publish_changes_with_tools(
        &manifest,
        &snapshot,
        &source.id,
        &ids(&snapshot),
        "Save rules",
        &tools,
    )
    .unwrap();
    assert_eq!(result.mode, PublishMode::VaultCommit);
    assert_eq!(result.commit.as_deref(), Some("abc"));
    let calls = log(&tmp);
    let calls: Vec<Vec<String>> = calls
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let names = calls
        .iter()
        .map(|args| if args[0] == "sb" { &args[4] } else { &args[1] })
        .map(String::as_str)
        .collect::<Vec<_>>();
    assert_eq!(names, ["begin", "read", "read", "write", "write", "submit"]);
    assert_eq!(
        calls.last().unwrap()[5..],
        [
            "--after",
            "docs/work/a.md=\"saved\"",
            "--after",
            "docs/work/new.md=\"saved\""
        ]
    );
    let cached = load_cached_sources(&manifest).unwrap().remove(0);
    for (i, path) in result.files.iter().enumerate() {
        assert_eq!(
            fs::read_to_string(cached.root.join(path)).unwrap(),
            snapshot.files[i].content
        );
        assert!(
            matches!(&cached.file_origins[path], SourceOrigin::SilverBullet{revision:Some(r),..} if r == "\"saved\"")
        );
    }
    assert_eq!(
        sync_manifest_with_tools(&manifest, &tools).unwrap()[0],
        cached
    );
    assert_eq!(log(&tmp).matches("\"read\"").count(), 0);
}

#[test]
fn protected_or_unsafe_batch_never_starts_a_ticket() {
    let (tmp, manifest, tools) = setup();
    let source = sync_manifest_with_tools(&manifest, &tools)
        .unwrap()
        .remove(0);
    log(&tmp);
    let mut snapshot = edit(&source, &["work/a.md", "work/b.md"]);
    for (target, protected) in [
        ("work/b.md", false),
        ("work/z.md", true),
        ("../bad", false),
        ("/abs", false),
    ] {
        if let SourceOrigin::SilverBullet {
            read_only,
            remote_path,
            ..
        } = &mut snapshot.files[1].origin
        {
            *read_only = protected;
            *remote_path = target.into();
        }
        let preview = preview_publish(&manifest, &snapshot, &ids(&snapshot)).unwrap();
        assert!(preview[0].blocked_reason.is_some());
        let error = publish_changes_with_tools(
            &manifest,
            &snapshot,
            &source.id,
            &ids(&snapshot),
            "Save rules",
            &tools,
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains(if protected || target.ends_with("b.md") {
                    "read-only"
                } else {
                    "Unsafe"
                })
        );
    }
    let only_first = &ids(&snapshot)[..1];
    for (id, files, message) in [
        (&source.id, only_first, " "),
        (&source.id, &[][..], "Save"),
        (&SourceId::new("other"), only_first, "Save"),
    ] {
        assert!(
            publish_changes_with_tools(&manifest, &snapshot, id, files, message, &tools).is_err()
        );
    }
    assert!(log(&tmp).is_empty());
}

#[test]
fn dirty_ticket_or_stale_second_file_prevents_all_writes() {
    let (tmp, mut manifest, tools) = setup();
    if let RemoteSourceSpec::SilverBullet { read_only, .. } = &mut manifest.sources[0] {
        read_only.clear();
    }
    let source = sync_manifest_with_tools(&manifest, &tools)
        .unwrap()
        .remove(0);
    log(&tmp);
    let snapshot = edit(&source, &["work/a.md", "work/b.md"]);
    for flag in ["dirty", "stale", "changed"] {
        if flag == "changed" {
            fs::write(
                tmp.path().join("state"),
                r#"{"work/a.md":["old",1,"\"r1\""],"work/b.md":["new",3,"\"r3\""]}"#,
            )
            .unwrap();
        }
        let path = tmp.path().join(flag);
        fs::write(&path, "").unwrap();
        let err = publish_changes_with_tools(
            &manifest,
            &snapshot,
            &source.id,
            &ids(&snapshot),
            "Save rules",
            &tools,
        )
        .unwrap_err();
        assert!(err.to_string().contains(if flag == "dirty" {
            "dirty files"
        } else {
            "revision mismatch"
        }));
        let calls = log(&tmp);
        assert!(!calls.contains("\"write\"") && !calls.contains("\"submit\""));
        fs::remove_file(path).unwrap();
    }
    fs::write(tmp.path().join("rejected"), "").unwrap();
    let err = publish_changes_with_tools(
        &manifest,
        &snapshot,
        &source.id,
        &ids(&snapshot)[..1],
        "Save rules",
        &tools,
    )
    .unwrap_err();
    assert!(err.to_string().contains("not committed"));
    assert_eq!(
        fs::read_to_string(source.root.join("work/a.md")).unwrap(),
        "old"
    );
}

#[test]
fn a_recreated_file_cannot_be_replaced_by_a_draft_without_a_revision() {
    let (tmp, manifest, tools) = setup();
    let source = sync_manifest_with_tools(&manifest, &tools)
        .unwrap()
        .remove(0);
    let mut snapshot = edit(&source, &["work/a.md"]);
    let origin = &mut snapshot.files[0].origin;
    if let SourceOrigin::SilverBullet { revision, .. } = origin {
        *revision = None;
    }
    let state = tmp.path().join("state");
    let replacement = r#"{"work/a.md":["replacement",9,"new"]}"#;
    fs::write(&state, replacement).unwrap();
    log(&tmp);
    let error = publish_changes_with_tools(
        &manifest,
        &snapshot,
        &source.id,
        &ids(&snapshot),
        "Save rules",
        &tools,
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("Loaded revision mismatch"),
        "{error:#}"
    );
    assert!(error.to_string().contains("t1"));
    assert_eq!(fs::read_to_string(state).unwrap(), replacement);
    let calls = log(&tmp);
    assert!(!calls.contains("\"write\"") && !calls.contains("\"submit\""));
}

#[test]
fn a_failed_ticket_reports_exactly_the_writes_that_finished_and_keeps_the_previous_cache() {
    for (flag, completed) in [
        ("fail-read", 0),
        ("fail-write", 1),
        ("failed-submit", 2),
        ("wrong-id", 2),
        ("wrong-path", 2),
        ("extra-path", 2),
        ("wrong-revision", 2),
    ] {
        let (tmp, mut manifest, tools) = setup();
        if let RemoteSourceSpec::SilverBullet { read_only, .. } = &mut manifest.sources[0] {
            read_only.clear();
        }
        let source = sync_manifest_with_tools(&manifest, &tools)
            .unwrap()
            .remove(0);
        let snapshot = edit(&source, &["work/a.md", "work/b.md"]);
        fs::write(tmp.path().join(flag), "").unwrap();
        let err = publish_changes_with_tools(
            &manifest,
            &snapshot,
            &source.id,
            &ids(&snapshot),
            "Save rules",
            &tools,
        )
        .unwrap_err();
        let message = err.to_string();
        assert!(message.contains("t1"), "{flag}: {err:#}");
        assert_eq!(
            message.contains("docs/work/a.md=\"saved\""),
            completed >= 1,
            "{flag}: {err:#}"
        );
        assert_eq!(
            message.contains("docs/work/b.md=\"saved\""),
            completed >= 2,
            "{flag}: {err:#}"
        );
        let cached = load_cached_sources(&manifest).unwrap().remove(0);
        assert_eq!(cached, source, "{flag}");
        assert_eq!(
            fs::read_to_string(cached.root.join("work/a.md")).unwrap(),
            "old"
        );
        assert_eq!(
            fs::read_to_string(cached.root.join("work/b.md")).unwrap(),
            "two"
        );
    }
}

#[test]
fn inventory_checks_the_root_and_patterns_before_reading_any_listed_path() {
    let (tmp, mut manifest, tools) = setup();
    let state = tmp.path().join("state");
    fs::write(
        &state,
        r#"{
        "work/my-file.md":["allowed",1,"a"],
        "work/alpha/.awp/loadout.json":["{}",1,"b"],
        "work/tenets.yml":["tenets",1,"c"],
        "work/alpha/profile.yml":["profile",1,"d"],
        "work/secret.txt":["never read",1,"e"]
    }"#,
    )
    .unwrap();
    let source = sync_manifest_with_tools(&manifest, &tools)
        .unwrap()
        .remove(0);
    let calls = log(&tmp);
    assert_eq!(source.file_origins.len(), 4, "{calls}");
    assert!(!calls.contains("secret.txt"));
    assert!(source.file_origins.contains_key("work/my-file.md"));
    for invalid in ["work/-rf", "work/-flag/tenets.yml", "work2/tenets.yml"] {
        fs::write(
            &state,
            serde_json::json!({(invalid):["bad",2,"r2"]}).to_string(),
        )
        .unwrap();
        let offline = sync_manifest_with_tools(&manifest, &tools)
            .unwrap()
            .remove(0);
        assert!(
            matches!(offline.status.state, SyncState::Offline { .. }),
            "{invalid}"
        );
        assert!(!log(&tmp).contains("\"read\""));
    }
    if let RemoteSourceSpec::SilverBullet { layout, .. } = &mut manifest.sources[0] {
        *layout = awp_core::SourceLayout::default();
    }
    assert!(sync_manifest_with_tools(&manifest, &tools).is_err());
    assert!(log(&tmp).is_empty());
}

#[test]
fn a_failure_while_staging_a_generation_does_not_change_any_cached_file_or_revision() {
    let (tmp, manifest, tools) = setup();
    let source = sync_manifest_with_tools(&manifest, &tools)
        .unwrap()
        .remove(0);
    fs::write(
        tmp.path().join("state"),
        r#"{
        "work/a.md":["new",3,"changed"],
        "work/z.md":["first",4,"file"],
        "work/z.md/inside.md":["second",5,"conflict"]
    }"#,
    )
    .unwrap();
    let offline = sync_manifest_with_tools(&manifest, &tools)
        .unwrap()
        .remove(0);
    assert!(matches!(offline.status.state, SyncState::Offline { .. }));
    let cached = load_cached_sources(&manifest).unwrap().remove(0);
    assert_eq!(cached, source);
    assert_eq!(
        fs::read_to_string(cached.root.join("work/a.md")).unwrap(),
        "old"
    );
    assert!(!cached.root.join("work/z.md").exists());
}
