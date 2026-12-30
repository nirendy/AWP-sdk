use super::Session;
use crate::loading::Loaded;
use awp_core::{FileId, SourceFile, SourceOrigin, WorkspaceSnapshot};
use awp_remote::{RemoteSourceSpec, WorkspaceManifest};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Refreshed {
    pub diverged: Vec<FileId>,
    pub detached: Vec<FileId>,
}

#[derive(Default)]
struct Merge {
    saved: BTreeMap<FileId, String>,
    upstream: BTreeMap<FileId, String>,
    diverged: BTreeSet<FileId>,
    detached: BTreeSet<FileId>,
    replaced: Vec<FileId>,
    kept: bool,
}

fn is_same_place(old: &SourceFile, new: &SourceFile) -> bool {
    old.origin.same_target(&new.origin) && (!old.origin.is_local() || old.path == new.path)
}

fn still_offers(manifest: &WorkspaceManifest, file: &SourceFile) -> bool {
    manifest
        .sources
        .iter()
        .any(|spec| match (spec, &file.origin) {
            (
                RemoteSourceSpec::Local { id, path, .. },
                SourceOrigin::LocalManaged {
                    source_id,
                    relative_path,
                    ..
                },
            ) => {
                let root = fs::canonicalize(path).unwrap_or_else(|_| path.clone());
                id == source_id && root.join(relative_path) == Path::new(&file.path)
            }
            (
                RemoteSourceSpec::SilverBullet { id, space, .. },
                SourceOrigin::SilverBullet {
                    source_id,
                    space: loaded,
                    ..
                },
            ) => id == source_id && space == loaded,
            (
                RemoteSourceSpec::GitRepo {
                    id,
                    repo_url,
                    branch,
                    ..
                },
                SourceOrigin::GitRemote {
                    source_id,
                    repo_url: loaded,
                    branch: base,
                    ..
                },
            ) => id == source_id && repo_url == loaded && branch == base,
            _ => false,
        })
}

impl Session {
    pub fn refresh(&mut self, loaded: Loaded) -> Refreshed {
        let mut snapshot = loaded.snapshot;
        self.proposals
            .retain(|proposal| !proposal.is_merged_in(&snapshot));
        let mut merge = Merge::default();
        for file in &mut snapshot.files {
            self.merge(file, &mut merge);
        }
        snapshot
            .documents
            .retain(|document| !merge.detached.contains(&document.id));
        let replacing = merge.detached.iter();
        snapshot
            .documents
            .extend(replacing.filter_map(|id| self.snapshot.document(id).cloned()));
        self.keep_removed(&mut snapshot, loaded.manifest.as_ref(), &mut merge);
        if merge.kept {
            snapshot = awp_workspace::reanalyze(&snapshot);
        }
        for id in merge.replaced {
            *self.replaced.entry(id).or_default() += 1;
        }
        let news = Refreshed {
            diverged: merge.diverged.difference(&self.diverged).cloned().collect(),
            detached: merge.detached.difference(&self.detached).cloned().collect(),
        };
        self.manifest = loaded.manifest;
        self.manifest_text = loaded.manifest_text;
        self.saved = merge.saved;
        self.upstream = merge.upstream;
        self.diverged = merge.diverged;
        self.detached = merge.detached;
        self.replace(snapshot);
        if !merge.kept {
            self.keep_insights(loaded.insights);
        }
        self.falsified = self
            .falsified
            .take()
            .filter(|id| self.snapshot.premise(id).is_some());
        self.active_file = self
            .active_file
            .take()
            .filter(|id| self.snapshot.file(id).is_some())
            .or_else(|| self.snapshot.files.first().map(|file| file.id.clone()));
        news
    }

    fn merge(&self, file: &mut SourceFile, merge: &mut Merge) {
        let id = file.id.clone();
        let shown = self.snapshot.file(&id);
        let is_dirty = self.dirty.contains(&id);
        let saved = self.saved.get(&id);
        let moved = shown.filter(|shown| !is_same_place(shown, file));
        if let Some(draft) = moved.filter(|_| is_dirty) {
            if let Some(saved) = saved {
                merge.saved.insert(id.clone(), saved.clone());
            }
            *file = draft.clone();
            merge.detached.insert(id);
            merge.kept = true;
            return;
        }
        let shown = shown.map(|shown| &shown.content);
        let in_review = moved.is_none() && self.upstream.get(&id) == Some(&file.content);
        let kept = match (shown, saved) {
            (Some(shown), Some(saved)) if in_review => {
                merge.upstream.insert(id.clone(), file.content.clone());
                merge.saved.insert(id.clone(), saved.clone());
                Some(shown)
            }
            _ => {
                merge.saved.insert(id.clone(), file.content.clone());
                shown.filter(|_| is_dirty)
            }
        };
        let kept = kept.filter(|kept| **kept != file.content);
        if let Some(kept) = kept {
            let is_changed = !in_review && saved != Some(&file.content);
            if is_dirty && (is_changed || self.diverged.contains(&id)) {
                merge.diverged.insert(id);
            }
            file.content.clone_from(kept);
            merge.kept = true;
        } else if shown.is_some_and(|shown| *shown != file.content) {
            merge.replaced.push(id);
        }
    }

    fn keep_removed(
        &self,
        snapshot: &mut WorkspaceSnapshot,
        manifest: Option<&WorkspaceManifest>,
        merge: &mut Merge,
    ) {
        for id in &self.dirty {
            if snapshot.file(id).is_some() {
                continue;
            }
            let Some(file) = self.snapshot.file(id).cloned() else {
                continue;
            };
            let saved = self.saved.get(id);
            if manifest.is_some_and(|manifest| !still_offers(manifest, &file)) {
                merge.detached.insert(id.clone());
            } else if saved.is_some() || self.diverged.contains(id) {
                merge.diverged.insert(id.clone());
            }
            if let Some(saved) = saved.filter(|_| merge.detached.contains(id)) {
                merge.saved.insert(id.clone(), saved.clone());
            }
            snapshot.files.push(file);
            snapshot
                .documents
                .extend(self.snapshot.document(id).cloned());
            merge.kept = true;
        }
    }
}
