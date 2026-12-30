use crate::validation;
use anyhow::{Context, Result, ensure};
use std::{
    fs::{self, Metadata, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
};

pub(crate) fn metadata(path: &Path) -> Result<Option<Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err).with_context(|| format!("Cannot inspect {}", path.display())),
    }
}

pub(crate) fn directory(root: &Path, path: &Path) -> Result<()> {
    let mut current = root.to_owned();
    for part in path.strip_prefix(root)?.iter().map(Some).chain([None]) {
        if let Some(meta) = metadata(&current)? {
            ensure!(
                meta.is_dir(),
                "Refusing link or non-directory {}",
                current.display()
            );
        }
        if let Some(part) = part {
            current.push(part);
        }
    }
    Ok(())
}

pub(crate) fn target(root: &Path, relative: &str) -> Result<PathBuf> {
    validation::relative(relative)?;
    let path = root.join(relative);
    directory(root, path.parent().context("Missing parent directory")?)?;
    if let Some(meta) = metadata(&path)? {
        ensure!(
            meta.is_file(),
            "Refusing link or non-regular file {}",
            path.display()
        );
    }
    Ok(path)
}

pub(crate) fn write(root: &Path, relative: &str, bytes: &[u8]) -> Result<()> {
    let path = target(root, relative)?;
    let parent = path.parent().context("Missing parent directory")?;
    fs::create_dir_all(parent)?;
    let temp = parent.join(format!(".awp-{}.tmp", unique()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let replace = || -> Result<()> {
        file.write_all(bytes)?;
        if let Some(meta) = metadata(&path)? {
            file.set_permissions(meta.permissions())?;
        }
        file.sync_all()?;
        drop(file);
        target(root, relative)?;
        fs::rename(&temp, &path)?;
        Ok(())
    };
    let result = replace();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result.with_context(|| format!("Cannot save {}", path.display()))
}

pub(crate) fn unique() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!("{}-{}", process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

pub(crate) struct CacheLock(PathBuf);

impl CacheLock {
    pub(crate) fn acquire(cache: &Path) -> Result<Self> {
        directory(cache, cache)?;
        fs::create_dir_all(cache)?;
        let path = cache.join(".awp-cache.lock");
        let start = std::time::Instant::now();
        loop {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    let guard = Self(path);
                    writeln!(file, "{}", process::id())?;
                    return Ok(guard);
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                    ensure!(
                        start.elapsed() < std::time::Duration::from_secs(2),
                        "Cache is locked. Timed out waiting for {}",
                        path.display()
                    );
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
                Err(error) => {
                    return Err(error).with_context(|| format!("Cannot lock {}", path.display()));
                }
            }
        }
    }
}

impl Drop for CacheLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
