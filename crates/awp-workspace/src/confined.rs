use crate::safe_path::SafeRelPath;
use anyhow::{Context, Result, bail};
use std::{
    fs::{self, File, OpenOptions, Permissions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
};

pub(crate) enum Slot {
    Vacant,
    File(Permissions),
    Blocked(PathBuf),
}

pub(crate) fn inspect(base: &Path, relative: &SafeRelPath) -> Result<Slot> {
    for folder in relative.folders() {
        let path = folder.under(base);
        match kind(&path)? {
            None => return Ok(Slot::Vacant),
            Some(metadata) if metadata.is_dir() => {}
            Some(_) => return Ok(Slot::Blocked(path)),
        }
    }
    let path = relative.under(base);
    Ok(match kind(&path)? {
        None => Slot::Vacant,
        Some(metadata) if metadata.is_file() => Slot::File(metadata.permissions()),
        Some(_) => Slot::Blocked(path),
    })
}

pub(crate) fn ensure_writable(base: &Path, relative: &SafeRelPath) -> Result<Option<Permissions>> {
    match inspect(base, relative)? {
        Slot::Vacant => Ok(None),
        Slot::File(permissions) if permissions.readonly() => {
            bail!("{} is read-only", relative.under(base).display())
        }
        Slot::File(permissions) => Ok(Some(permissions)),
        Slot::Blocked(path) => bail!(
            "Refused to write through {}. It is a link or a special file.",
            path.display()
        ),
    }
}

pub(crate) fn write_atomic(base: &Path, relative: &SafeRelPath, content: &[u8]) -> Result<()> {
    let permissions = ensure_writable(base, relative)?;
    fs::create_dir_all(base).with_context(|| format!("Cannot create {}", base.display()))?;
    let mut parent = base.to_owned();
    for folder in relative.folders() {
        parent = folder.under(base);
        match fs::create_dir(&parent) {
            Err(error) if error.kind() != ErrorKind::AlreadyExists => {
                return Err(error).with_context(|| format!("Cannot create {}", parent.display()));
            }
            _ => {}
        }
    }
    ensure_writable(base, relative)?;
    let path = relative.under(base);
    let (temporary, file) =
        temporary(&parent).with_context(|| format!("Cannot write in {}", parent.display()))?;
    let replaced = fill(file, content, permissions)
        .map_err(Into::into)
        .and_then(|()| ensure_writable(base, relative))
        .and_then(|_| Ok(fs::rename(&temporary, &path)?));
    if replaced.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    replaced.with_context(|| format!("Cannot write {}", path.display()))
}

fn kind(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("Cannot inspect {}", path.display())),
    }
}

fn temporary(parent: &Path) -> std::io::Result<(PathBuf, File)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    loop {
        let serial = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = parent.join(format!(".awp-{}-{serial}.tmp", process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            opened => return opened.map(|file| (path, file)),
        }
    }
}

fn fill(mut file: File, content: &[u8], permissions: Option<Permissions>) -> std::io::Result<()> {
    file.write_all(content)?;
    if let Some(permissions) = permissions {
        file.set_permissions(permissions)?;
    }
    file.sync_all()
}
