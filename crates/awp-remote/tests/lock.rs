#![cfg(unix)]

use awp_core::WorkspaceSnapshot;
use awp_remote::{
    load_cached_sources, load_manifest, preview_publish, publish_changes, sync_manifest,
};
use std::io::Read;
use std::process::{Command, Stdio};
use std::{fs, thread};

#[test]
fn another_process_holding_the_cache_lock_blocks_every_entry_point() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("workspace.yaml");
    fs::write(
        &path,
        r#"
version: 1
name: Test
cache_dir: cache
sources:
  - {kind: local, id: notes, label: Notes, path: notes, layout: {awp_roots: ["."]}}
"#,
    )
    .unwrap();
    let root = temp.path().join("notes");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("rule.awp"), "module rule").unwrap();
    let manifest = load_manifest(&path).unwrap();
    let sources = sync_manifest(&manifest).unwrap();
    let snapshot = awp_workspace::load_federated(&sources).unwrap();
    let ids = [snapshot.files[0].id.clone()];
    let lock = manifest.cache_dir.join(".awp-cache.lock");
    assert!(!lock.exists());
    let mut child = Command::new("python3")
        .arg("-c")
        .arg(
            r#"
import pathlib, sys
lock = pathlib.Path(sys.argv[1])
with lock.open('x'):
    print('1', flush=True)
    sys.stdin.read()
lock.unlink()
"#,
        )
        .arg(&lock)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut ready = [0];
    child.stdout.take().unwrap().read_exact(&mut ready).unwrap();
    assert_eq!(ready, [b'1']);
    thread::scope(|scope| {
        let load = scope.spawn(|| load_cached_sources(&manifest).unwrap_err());
        let sync = scope.spawn(|| sync_manifest(&manifest).unwrap_err());
        let preview = scope.spawn(|| preview_publish(&manifest, &snapshot, &ids).unwrap_err());
        let publish = scope.spawn(|| {
            publish_changes(&manifest, &snapshot, &sources[0].id, &ids, "Save").unwrap_err()
        });
        for result in [load, sync, preview, publish] {
            let error = result.join().unwrap();
            assert!(error.to_string().contains("Cache is locked"), "{error:#}");
        }
    });
    assert!(lock.exists());
    drop(child.stdin.take());
    assert!(child.wait().unwrap().success());
    assert!(preview_publish(&manifest, &WorkspaceSnapshot::default(), &ids).is_err());
    assert!(!lock.exists());
    assert_eq!(sync_manifest(&manifest).unwrap(), sources);
    assert!(!lock.exists());
}
