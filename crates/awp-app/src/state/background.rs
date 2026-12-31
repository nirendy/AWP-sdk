use super::Studio;
use crate::memo::{Memo, Stamp};
use crate::session::Session;
use crate::task::{Stopped, Task};
use awp_core::{FileId, SourceId, Span, WorkspaceSnapshot};
use awp_remote::{SkipReason, WorkspaceInspection};
use awp_ui::{
    Found, FoundFile, FoundLine, Impact, SearchState, SkippedRow, SourceRow, SourcesData,
    TokenImpact, receiver_name, tr_studio,
};
use awp_workspace::{ContentSearchQuery, search_content};
use std::collections::BTreeMap;

const SHOWN_HITS: usize = 500;

type SearchKey = (u64, String, String, bool, Option<SourceId>);

pub type Inspected = Result<SourcesData, String>;
pub type Impacts = Task<BTreeMap<SourceId, Impact>>;

#[derive(Default)]
pub struct Background {
    pub search: Memo<SearchKey, Found>,
    pub sources: Memo<(Stamp, std::path::PathBuf), Inspected>,
}

fn found(snapshot: &WorkspaceSnapshot, query: &ContentSearchQuery) -> Found {
    let report = search_content(snapshot, query);
    let labels: BTreeMap<_, _> = snapshot
        .remote_sources
        .iter()
        .map(|item| (&item.id, &item.label))
        .collect();
    let files = report.files.into_iter().map(|file| {
        let lines = file.hits.into_iter().map(|hit| FoundLine {
            span: Span {
                file: file.file.clone(),
                start_byte: hit.byte_range.start,
                end_byte: hit.byte_range.end,
                start_line: hit.line,
                start_col: 1,
                end_line: hit.line,
                end_col: 1,
            },
            mark: hit.match_offset..hit.match_offset + hit.match_len,
            text: hit.snippet,
        });
        let source = file.source.as_ref().and_then(|id| labels.get(id));
        FoundFile {
            lines: lines.collect(),
            source: source.map_or_else(String::new, |label| (*label).clone()),
            file: file.file,
        }
    });
    Found {
        files: files.collect(),
        total: report.total_matches,
        is_truncated: report.truncated,
    }
}

fn reason(reason: &SkipReason) -> &'static str {
    match reason {
        SkipReason::IgnoredDirectory => tr_studio!(skip_directory),
        SkipReason::LinkOrSpecialFile => tr_studio!(skip_special),
        SkipReason::OutsideLayout => tr_studio!(skip_outside),
        SkipReason::InvalidUtf8 => tr_studio!(skip_text),
        SkipReason::MissingAdviserProfile => tr_studio!(skip_profile),
        SkipReason::InvalidOwner => tr_studio!(skip_owner),
    }
}

fn layout(layout: &awp_core::SourceLayout) -> Vec<String> {
    let lists = [
        ("global_tenets_dirs", &layout.global_tenets_dirs),
        ("global_workflows_dirs", &layout.global_workflows_dirs),
        ("standing_dirs", &layout.standing_dirs),
        ("rubric_paths", &layout.rubric_paths),
        ("workflows_graph_dirs", &layout.workflows_graph_dirs),
        ("awp_roots", &layout.awp_roots),
    ];
    let single = [
        ("project_entities_dir", &layout.project_entities_dir),
        ("projects_dir", &layout.projects_dir),
        ("advisers_dir", &layout.advisers_dir),
        ("marketplace_root", &layout.marketplace_root),
        ("workflow_names_dir", &layout.workflow_names_dir),
    ];
    let lists = lists.into_iter();
    let lists = lists.flat_map(|(name, paths)| paths.iter().map(move |path| (name, path)));
    let single = single.into_iter();
    let single = single.filter_map(|(name, path)| Some((name, path.as_ref()?)));
    let every = lists.chain(single);
    every
        .map(|(name, path)| [name, path.as_str()].join("="))
        .collect()
}

fn described(found: WorkspaceInspection) -> SourcesData {
    let sources = found.sources.into_iter().map(|source| SourceRow {
        root: source.root.display().to_string(),
        layout: layout(&source.layout),
        read_only: source.read_only,
        status: source.status,
    });
    let skipped = found.skipped.iter().map(|item| SkippedRow {
        source: item.source.to_string(),
        path: item.path.display().to_string(),
        reason: reason(&item.reason),
    });
    SourcesData {
        path: found.manifest_path.display().to_string(),
        text: found.manifest_text,
        cache: found.cache_dir.display().to_string(),
        sources: sources.collect(),
        skipped: skipped.collect(),
        targets: found.output_targets,
    }
}

impl Background {
    pub fn want_search(&mut self, ctx: &egui::Context, session: &Session, state: &SearchState) {
        let key = search_key(session, state);
        if state.query.is_empty() {
            return;
        }
        self.search.want(ctx, key, || {
            let snapshot = WorkspaceSnapshot {
                files: session.snapshot.files.clone(),
                remote_sources: session.snapshot.remote_sources.clone(),
                ..WorkspaceSnapshot::default()
            };
            let path = state.path.trim();
            let query = ContentSearchQuery {
                query: state.query.clone(),
                case_sensitive: state.is_case_sensitive,
                source: state.source.clone(),
                path_contains: (!path.is_empty()).then(|| path.to_owned()),
                limit: Some(SHOWN_HITS),
                ..ContentSearchQuery::default()
            };
            move || found(&snapshot, &query)
        });
    }

    pub fn want_sources(&mut self, ctx: &egui::Context, session: &Session) {
        let (Some(manifest), Some(text)) = (session.manifest(), session.manifest_text()) else {
            return;
        };
        let location = session.location().to_owned();
        self.sources
            .want(ctx, (session.stamp(), location.clone()), || {
                let (manifest, text) = (manifest.clone(), text.to_owned());
                move || {
                    let found = awp_remote::inspect_workspace(&location, manifest, text);
                    found
                        .map(described)
                        .map_err(|problem| format!("{problem:#}"))
                }
            });
    }
}

pub fn search_key(session: &Session, state: &SearchState) -> SearchKey {
    (
        session.stamp().text,
        state.query.clone(),
        state.path.clone(),
        state.is_case_sensitive,
        state.source.clone(),
    )
}

fn saved(session: &Session) -> WorkspaceSnapshot {
    let mut before = session.snapshot.clone();
    for file in &mut before.files {
        if session.dirty().contains(&file.id) {
            session.saved_text(&file.id).clone_into(&mut file.content);
        }
    }
    before
}

fn impacts(
    before: &WorkspaceSnapshot,
    drafts: BTreeMap<SourceId, BTreeMap<FileId, String>>,
) -> BTreeMap<SourceId, Impact> {
    let before = awp_workspace::reanalyze(before);
    let known = drafts.into_iter().map(|(source, drafts)| {
        let found = awp_workspace::preview_publish_impact(&before, &drafts).into_iter();
        let items = found.map(|item| TokenImpact {
            receiver: receiver_name(&before, &item.receiver),
            harness: item.harness.map(|id| awp_ui::part_name(&before, &id)),
            before: item.before,
            after: item.after,
            budget: item.budget,
            is_over_budget: item.over_budget,
            has_unknown_sizes: item.has_unknown_sizes,
        });
        (source, Impact::Known(items.collect()))
    });
    known.collect()
}

impl Studio {
    pub(super) fn weigh_drafts(&mut self, ctx: &egui::Context) {
        let Some(session) = &self.session else {
            return;
        };
        let previews = self.publish.previews.iter();
        let drafts = previews.map(|preview| {
            let files = preview.changes.iter();
            let files = files.filter_map(|change| session.snapshot.file(&change.file));
            let files = files.map(|file| (file.id.clone(), file.content.clone()));
            (preview.source_id.clone(), files.collect())
        });
        let drafts: BTreeMap<SourceId, BTreeMap<_, _>> = drafts.collect();
        let waiting = drafts.keys().map(|id| (id.clone(), Impact::Waiting));
        self.publish.impacts = waiting.collect();
        let before = saved(session);
        self.weighing = Some(Task::spawn(ctx, move || impacts(&before, drafts)));
    }

    pub(super) fn poll_impacts(&mut self) {
        let Some(result) = self.weighing.as_ref().and_then(Task::poll) else {
            return;
        };
        self.weighing = None;
        match result {
            Ok(impacts) => self.publish.impacts = impacts,
            Err(Stopped) => {
                for impact in self.publish.impacts.values_mut() {
                    *impact = Impact::Failed;
                }
            }
        }
    }
}
