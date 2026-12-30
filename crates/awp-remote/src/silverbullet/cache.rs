use super::{Index, Space};
use crate::disk;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Metadata {
    Snapshot {
        generation: String,
        previous: Option<String>,
        entries: Index,
    },
    Legacy(Index),
}

fn generation_path(cache: &Path, name: &str) -> Result<PathBuf> {
    let serial = name
        .strip_prefix("files-")
        .context("Invalid cache generation")?;
    ensure!(
        !serial.is_empty() && serial.bytes().all(|b| b.is_ascii_digit() || b == b'-'),
        "Invalid cache generation"
    );
    let path = cache.join(name);
    disk::directory(cache, &path)?;
    Ok(path)
}

fn metadata(cache: &Path) -> Result<Option<Metadata>> {
    let path = disk::target(cache, "meta.json")?;
    if !path.try_exists()? {
        return Ok(None);
    }
    Ok(Some(serde_json::from_slice(&fs::read(path)?)?))
}

pub(crate) fn current(cache: &Path) -> Result<PathBuf> {
    match metadata(cache)? {
        Some(Metadata::Snapshot { generation, .. }) => generation_path(cache, &generation),
        _ => Ok(cache.join("files")),
    }
}

impl Space<'_> {
    pub(super) fn index(&self) -> Result<Option<Index>> {
        let index = match metadata(self.cache)? {
            Some(Metadata::Snapshot { entries, .. } | Metadata::Legacy(entries)) => entries,
            None => return Ok(None),
        };
        for relative in index.keys() {
            disk::target(self.root, relative)?;
        }
        Ok(Some(index))
    }

    pub(super) fn store(&self, entries: Index, updates: BTreeMap<&str, &[u8]>) -> Result<()> {
        let (previous, obsolete) = match metadata(self.cache)? {
            Some(Metadata::Snapshot {
                generation,
                previous,
                ..
            }) => (Some(generation), previous),
            _ => (None, None),
        };
        fs::create_dir_all(self.cache)?;
        let (generation, next) = loop {
            let name = format!("files-{}", disk::unique());
            let path = self.cache.join(&name);
            match fs::create_dir(&path) {
                Ok(()) => break (name, path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error.into()),
            }
        };
        let save = || -> Result<()> {
            for relative in entries.keys() {
                if let Some(content) = updates.get(relative.as_str()) {
                    disk::write(&next, relative, content)?;
                } else {
                    let from = disk::target(self.root, relative)?;
                    let to = disk::target(&next, relative)?;
                    fs::create_dir_all(to.parent().context("Missing cache parent")?)?;
                    if fs::hard_link(&from, to).is_err() {
                        disk::write(&next, relative, &fs::read(&from)?)?;
                    }
                }
            }
            let snapshot = Metadata::Snapshot {
                generation,
                previous,
                entries,
            };
            disk::write(self.cache, "space", self.name.as_bytes())?;
            disk::write(self.cache, "meta.json", &serde_json::to_vec(&snapshot)?)
        };
        if let Err(error) = save() {
            let _ = fs::remove_dir_all(next);
            return Err(error);
        }
        if let Some(name) = obsolete
            && let Ok(path) = generation_path(self.cache, &name)
            && path != self.root
            && path != next
        {
            let _ = fs::remove_dir_all(path);
        }
        Ok(())
    }
}
