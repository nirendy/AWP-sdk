use super::Session;
use awp_core::{FileId, PublishMode, PublishResult, SourceId, WorkspaceSnapshot};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingProposal {
    pub file: FileId,
    pub source_id: SourceId,
    pub pr_url: Option<String>,
    pub branch: Option<String>,
    pub base_revision: Option<String>,
    pub submitted_content: String,
}

impl PendingProposal {
    pub(super) fn is_merged_in(&self, snapshot: &WorkspaceSnapshot) -> bool {
        snapshot.file(&self.file).is_some_and(|file| {
            file.origin.source_id() == Some(&self.source_id)
                && file.content == self.submitted_content
        })
    }
}

impl Session {
    pub fn proposals(&self) -> &[PendingProposal] {
        &self.proposals
    }

    pub fn proposals_for(&self, file: &FileId) -> impl Iterator<Item = &PendingProposal> {
        self.proposals.iter().filter(move |item| item.file == *file)
    }

    pub fn shows_proposal(&self, proposal: &PendingProposal) -> bool {
        self.snapshot
            .file(&proposal.file)
            .is_some_and(|file| file.content == proposal.submitted_content)
    }

    pub fn publish_done(
        &mut self,
        source_id: &SourceId,
        files: BTreeMap<FileId, String>,
        result: &PublishResult,
    ) {
        let mut sources = self.snapshot.remote_sources.iter();
        let base_revision = sources
            .find(|status| status.id == *source_id)
            .and_then(|status| status.revision.clone());
        for (file, content) in files {
            let before = self.saved.insert(file.clone(), content.clone());
            if result.mode == PublishMode::GitPullRequest {
                if let Some(before) = before {
                    self.upstream.entry(file.clone()).or_insert(before);
                }
                self.proposals.push(PendingProposal {
                    file: file.clone(),
                    source_id: source_id.clone(),
                    pr_url: result.pr_url.clone(),
                    branch: result.branch.clone(),
                    base_revision: base_revision.clone(),
                    submitted_content: content,
                });
            } else {
                self.upstream.remove(&file);
            }
            self.diverged.remove(&file);
        }
        self.track_changes();
    }

    pub fn dismiss(&mut self, proposal: &PendingProposal) {
        let file = &proposal.file;
        self.proposals.retain(|known| known != proposal);
        if self.proposals_for(file).next().is_some() {
            return;
        }
        let Some(upstream) = self.upstream.remove(file) else {
            return;
        };
        self.saved.insert(file.clone(), upstream.clone());
        if self.dirty.contains(file) {
            self.track_changes();
        } else {
            *self.replaced.entry(file.clone()).or_default() += 1;
            let mut next = self.snapshot.clone();
            let sources = next.files.iter_mut();
            for source in sources.filter(|source| source.id == *file) {
                source.content.clone_from(&upstream);
            }
            self.replace(awp_workspace::reanalyze(&next));
        }
    }
}
