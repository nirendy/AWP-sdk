use super::Studio;
use crate::{
    session::Session,
    task::{Stopped, Task},
};
use awp_core::{SourceOrigin, WorkspaceSnapshot};
use awp_ui::{UpstreamBases, tr_remote};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

const AT_ONCE: usize = 3;
const CACHE_DIRECTORY: &str = "awp-studio";

type Pinned = (String, String);

pub(super) struct Fetching {
    pinned: Pinned,
    paths: Vec<String>,
    task: Task<Result<BTreeMap<String, String>, String>>,
}

fn may_fetch(url: &str) -> bool {
    !cfg!(test) || url.starts_with("file://")
}

fn at_hand(
    snapshot: &WorkspaceSnapshot,
    (url, pin): &Pinned,
    paths: &[String],
) -> BTreeMap<String, String> {
    let files = snapshot.files.iter().filter_map(|file| match &file.origin {
        SourceOrigin::GitRemote {
            repo_url,
            relative_path,
            branch,
            ..
        } if repo_url == url && branch == pin && paths.contains(relative_path) => {
            Some((relative_path.clone(), file.content.clone()))
        }
        _ => None,
    });
    files.collect()
}

fn cache_directory(session: &Session) -> Option<PathBuf> {
    match session.manifest() {
        Some(manifest) => Some(manifest.cache_dir.clone()),
        None => dirs::cache_dir().map(|root| root.join(CACHE_DIRECTORY)),
    }
}

impl Studio {
    pub(super) fn poll_upstream(&mut self) {
        let mut arrived = Vec::new();
        self.fetching.retain(|job| match job.task.poll() {
            Some(result) => {
                let result =
                    result.unwrap_or_else(|Stopped| Err(tr_remote!(worker_stopped).to_owned()));
                arrived.push((job.pinned.clone(), job.paths.clone(), result));
                false
            }
            None => true,
        });
        let Some(session) = &mut self.session else {
            return;
        };
        let bases = &mut session.panes.upstream;
        for (pinned, paths, result) in arrived {
            match result {
                Ok(found) => bases.arrive(&pinned, &paths, found),
                Err(detail) => {
                    bases.upstream_errors.insert(pinned, detail);
                }
            }
        }
    }

    pub fn fetch_upstream(&mut self, ctx: &egui::Context) {
        let Some(session) = &mut self.session else {
            return;
        };
        let UpstreamBases { wanted, .. } = &mut session.panes.upstream;
        let wanted: BTreeMap<Pinned, BTreeSet<String>> = std::mem::take(wanted);
        for (pinned, paths) in wanted {
            let is_running = self.fetching.iter().any(|job| job.pinned == pinned);
            if is_running || self.fetching.len() >= AT_ONCE || !may_fetch(&pinned.0) {
                continue;
            }
            let Some(cache) = cache_directory(session) else {
                continue;
            };
            let paths: Vec<_> = paths.into_iter().collect();
            let local = at_hand(&session.snapshot, &pinned, &paths);
            let (url, pin) = pinned.clone();
            let asked = paths.clone();
            let work = move || {
                let missing = asked.into_iter().filter(|path| !local.contains_key(path));
                let missing: Vec<_> = missing.collect();
                if missing.is_empty() {
                    return Ok(local);
                }
                let fetched = awp_remote::fetch_upstream_files(&cache, &url, &pin, &missing);
                let mut found = fetched.or_else(|error| {
                    let kept = awp_remote::cached_upstream_files(&cache, &url, &pin, &missing);
                    let is_whole = missing.iter().all(|path| kept.contains_key(path));
                    is_whole.then_some(kept).ok_or(format!("{error:#}"))
                })?;
                found.extend(local);
                Ok(found)
            };
            self.fetching.push(Fetching {
                pinned,
                paths,
                task: Task::spawn(ctx, work),
            });
        }
    }
}
