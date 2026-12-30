use super::{Entry, Index, Space, revision};
use crate::{disk, validation};
use anyhow::{Context, Result, ensure};
use awp_core::SourceLayout;
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    thread,
};

#[derive(Deserialize)]
struct Listing {
    path: String,
    #[serde(default)]
    size: u64,
    #[serde(default, alias = "lastModified")]
    last_modified: Value,
}

fn roots<'a>(
    layout: &'a SourceLayout,
    globs: &'a [String],
) -> BTreeMap<&'a str, BTreeSet<&'a str>> {
    let mut roots = BTreeMap::<&str, BTreeSet<&str>>::new();
    for dir in validation::dirs(layout) {
        roots
            .entry(dir)
            .or_default()
            .extend(globs.iter().map(String::as_str));
    }
    for path in &layout.rubric_paths {
        let dir = path.rsplit_once('/').map_or(".", |(parent, _)| parent);
        roots.entry(dir).or_default().insert(path);
    }
    for dir in &layout.standing_dirs {
        roots.entry(dir).or_default().insert("*.md");
    }
    roots
}

impl Space<'_> {
    fn inventory(
        &self,
        layout: &SourceLayout,
        globs: &[String],
    ) -> Result<BTreeMap<String, Listing>> {
        let mut listings = BTreeMap::new();
        for (dir, patterns) in roots(layout, globs) {
            let allowed = validation::patterns(&patterns)?;
            let mut cmd = self.command("ls", dir);
            cmd.arg("--recursive");
            for pattern in patterns {
                cmd.args(["--glob", pattern]);
            }
            let Some(output) = self.query(&mut cmd)? else {
                continue;
            };
            ensure!(
                output["truncated"] != true,
                "Incomplete SilverBullet inventory"
            );
            let files = output["entries"]
                .as_array()
                .or_else(|| output.as_array())
                .context("Invalid SilverBullet inventory")?;
            for file in files {
                if file.get("type").is_some_and(|kind| kind != "file") {
                    continue;
                }
                let entry: Listing = serde_json::from_value(file.clone())?;
                validation::relative(&entry.path)?;
                ensure!(
                    dir == "."
                        || entry
                            .path
                            .strip_prefix(dir)
                            .is_some_and(|tail| tail.starts_with('/')),
                    "Entry outside {dir}"
                );
                if allowed.is_match(&entry.path) {
                    listings.insert(entry.path.clone(), entry);
                }
            }
        }
        Ok(listings)
    }

    fn read(&self, listing: &Listing) -> Result<(String, Entry, String)> {
        let data = self
            .query(&mut self.command("read", &listing.path))?
            .with_context(|| format!("{} disappeared during sync", listing.path))?;
        let content = data["content"]
            .as_str()
            .context("Expected UTF-8 file content")?;
        let entry = Entry {
            size: listing.size,
            last_modified: listing.last_modified.clone(),
            revision: revision(&data)?.to_owned(),
        };
        Ok((listing.path.clone(), entry, content.to_owned()))
    }

    pub(super) fn refresh(&self, layout: &SourceLayout, globs: &[String]) -> Result<()> {
        let cached = self.index()?;
        let populated = cached.is_some();
        let mut old = cached.unwrap_or_default();
        let mut next = Index::new();
        let mut changed = Vec::new();
        for (path, listing) in self.inventory(layout, globs)? {
            let target = disk::target(self.root, &path)?;
            if let Some(cached) = old.remove(&path)
                && cached.size == listing.size
                && !listing.last_modified.is_null()
                && cached.last_modified == listing.last_modified
                && target.try_exists()?
            {
                next.insert(path, cached);
            } else {
                changed.push(listing);
            }
        }
        if populated && changed.is_empty() && old.is_empty() {
            return Ok(());
        }
        let fetched = thread::scope(|scope| -> Result<Vec<_>> {
            let mut jobs = Vec::new();
            let count = changed.len().min(6);
            for i in 0..count {
                let batch = changed.iter().skip(i).step_by(count);
                jobs.push(scope.spawn(move || {
                    batch
                        .map(|item| self.read(item))
                        .collect::<Result<Vec<_>>>()
                }));
            }
            let mut fetched = Vec::new();
            for job in jobs {
                fetched.extend(job.join().ok().context("SilverBullet worker failed")??);
            }
            Ok(fetched)
        })?;
        let mut updates = BTreeMap::new();
        for (path, entry, content) in fetched {
            next.insert(path.clone(), entry);
            updates.insert(path, content);
        }
        self.store(
            next,
            updates
                .iter()
                .map(|(path, text)| (path.as_str(), text.as_bytes()))
                .collect(),
        )
    }
}
