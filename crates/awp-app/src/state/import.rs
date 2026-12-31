use super::{Notice, Studio};
use awp_remote::{ExternalSkillRequest, stage_external_skill};
use awp_ui::{ImportAction, ImportDraft, ImportState, tr_remote, tr_views};

fn request(draft: &ImportDraft) -> ExternalSkillRequest {
    let trimmed = |text: &str| text.trim().to_owned();
    ExternalSkillRequest {
        id: draft.slug(),
        name: trimmed(&draft.name),
        description: trimmed(&draft.description),
        reason: trimmed(&draft.reason),
        repo_url: trimmed(&draft.repo_url),
        revision: trimmed(&draft.revision),
        path: trimmed(&draft.path),
        compatibility: draft.harnesses(),
        target_loadout: draft.loadout.clone(),
        mode: draft.mode,
    }
}

impl Studio {
    pub fn act_on_import(&mut self, action: ImportAction, ctx: &egui::Context) {
        match action {
            ImportAction::Close => self.import = ImportState::default(),
            ImportAction::Stage => self.stage_import(ctx),
        }
    }

    fn stage_import(&mut self, ctx: &egui::Context) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.settle();
        let request = request(&self.import.draft);
        let edits = match stage_external_skill(&session.snapshot, &request) {
            Ok(edits) => edits,
            Err(error) => {
                self.import.problem = Some(format!(tr_views!(import_failed_fmt), detail = error));
                return;
            }
        };
        let mut edited = session.snapshot.clone();
        let mut files = Vec::new();
        for (file, content) in edits {
            edited = awp_workspace::apply_in_memory_edit(&edited, &file, content);
            if edited
                .file(&file)
                .is_none_or(|source| source.content == session.saved_text(&file))
            {
                self.import.problem = Some(format!(tr_remote!(publish_locked_fmt), file = file));
                return;
            }
            files.push(file);
        }
        if edited.stats.error_count > session.snapshot.stats.error_count {
            self.import.problem = Some(tr_views!(import_adds_errors).into());
            return;
        }
        session.replace(edited);
        let has_manifest = session.manifest().is_some();
        self.import = ImportState::default();
        self.notice = Some(Notice::Imported(request.name, files.clone()));
        if has_manifest {
            self.preview(&files, ctx);
        }
    }
}
