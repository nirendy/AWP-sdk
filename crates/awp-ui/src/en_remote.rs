#[macro_export]
macro_rules! tr_remote {
    (state_idle) => {
        "Not fetched yet"
    };
    (state_syncing) => {
        "Syncing"
    };
    (state_connected) => {
        "Connected"
    };
    (state_offline) => {
        "Offline"
    };
    (remote_local) => {
        "Local folder"
    };
    (remote_silverbullet) => {
        "SilverBullet space"
    };
    (remote_git) => {
        "Git repository"
    };
    (file_count_fmt) => {
        "Files: {count}"
    };
    (source_revision_fmt) => {
        "Revision {revision}"
    };
    (refresh) => {
        "Refresh"
    };
    (refresh_hint) => {
        "Fetch the newest files from every source"
    };
    (scope_all) => {
        "All"
    };
    (scope_global) => {
        "Global"
    };
    (scope_projects) => {
        "Projects"
    };
    (scope_advisers) => {
        "Advisers"
    };
    (scope_loadouts) => {
        "Loadouts"
    };
    (scope_workspace) => {
        "Workspace"
    };
    (scope_named_fmt) => {
        "{kind}: {name}"
    };
    (global_items) => {
        "Global definitions"
    };
    (read_only) => {
        "Read-only"
    };
    (read_only_hint) => {
        "You cannot edit this file here. Change it at its source."
    };
    (changed_at_source) => {
        "Changed at the source"
    };
    (changed_at_source_hint) => {
        "This file changed after you started your edit. Your edit replaces that change."
    };
    (in_review) => {
        "In a pull request"
    };
    (in_review_hint) => {
        "A pull request contains this version. The source still has the older one."
    };
    (document_standing) => {
        "Standing rule"
    };
    (document_workflow) => {
        "Workflow"
    };
    (document_rubric) => {
        "Rubric"
    };
    (document_soul) => {
        "Voice"
    };
    (document_skill) => {
        "Skill file"
    };
    (document_patches) => {
        "Patch series"
    };
    (document_budget) => {
        "Budget"
    };
    (document_catalog) => {
        "Catalog file"
    };
    (defines) => {
        "Defines"
    };
    (not_defined) => {
        "Not defined"
    };
    (part_tenets) => {
        "Tenets"
    };
    (part_glossary) => {
        "Glossary"
    };
    (part_guards) => {
        "Guards"
    };
    (part_budgets) => {
        "Budgets"
    };
    (dispatcher) => {
        "Dispatcher"
    };
    (bound_profiles) => {
        "Profiles"
    };
    (bound_loadouts) => {
        "Loadouts"
    };
    (mounted_loadouts) => {
        "Mounted loadouts"
    };
    (workflow_files) => {
        "Workflow files"
    };
    (seat_skills) => {
        "Seat skills"
    };
    (seat_workflows) => {
        "Workflows"
    };
    (adapters) => {
        "Adapters"
    };
    (watches) => {
        "Watches"
    };
    (remit) => {
        "Remit"
    };
    (soul_file) => {
        "SOUL.md"
    };
    (open_source) => {
        "Source"
    };
    (not_found_fmt) => {
        "Not found: {name}"
    };
    (publish) => {
        "Publish"
    };
    (publish_title) => {
        "Publish changes"
    };
    (publish_vault) => {
        "Vault commit"
    };
    (publish_pull_request) => {
        "Git PR"
    };
    (publish_local) => {
        "Local save"
    };
    (confirm_vault) => {
        "Commit to the vault"
    };
    (confirm_pull_request) => {
        "Open pull request"
    };
    (confirm_local) => {
        "Save files"
    };
    (publish_target_fmt) => {
        "Target: {target}"
    };
    (publish_blocked_fmt) => {
        "You cannot publish these changes: {reason}"
    };
    (publish_locked_fmt) => {
        "{file} is read-only"
    };
    (publish_invalid_fmt) => {
        "Invalid path for {file}"
    };
    (publish_revision_fmt) => {
        "No saved revision for {file}"
    };
    (publish_stale_fmt) => {
        "Refresh {source} to check for changes"
    };
    (publish_detached_fmt) => {
        "{file} is a draft for a source that the manifest replaced"
    };
    (publish_check_skipped) => {
        "No check will run before publishing"
    };
    (publish_message_hint) => {
        "Describe the change"
    };
    (publishing) => {
        "Publishing. Keep this window open."
    };
    (publish_nothing) => {
        "No changes to publish"
    };
    (publish_nothing_hint) => {
        "Edit a file, then publish it."
    };
    (publish_preparing) => {
        "Comparing your changes with the source"
    };
    (publish_done_fmt) => {
        "Published to {target}"
    };
    (publish_failed_fmt) => {
        "Not published to {target}: {detail}"
    };
    (publish_unversioned_fmt) => {
        "{file} has no known revision. Refresh before you publish."
    };
    (nested_loadouts) => {
        "Nested loadouts"
    };
    (add_ons) => {
        "Add-ons"
    };
    (draft_detached) => {
        "Detached draft"
    };
    (draft_detached_fmt) => {
        "The manifest now points {file} to a different source. Your draft is only in memory."
    };
    (publish_detached_hint) => {
        "The manifest replaced the source of this draft. You cannot publish it. Discard it to see the new file."
    };
    (discard_draft) => {
        "Discard draft"
    };
    (in_review_other_hint) => {
        "A pull request contains another version of this file."
    };
    (in_review_count_fmt) => {
        "Pull requests: {count}"
    };
    (dismiss_proposal) => {
        "Stop tracking"
    };
    (dismiss_proposal_hint) => {
        "Remove this pull request from the list. The pull request itself does not change."
    };
    (publish_commit_fmt) => {
        "Commit {commit}"
    };
    (publish_branch_fmt) => {
        "Branch {branch}"
    };
    (publish_open_pull_request) => {
        "View the pull request"
    };
    (publish_preview_failed_fmt) => {
        "Cannot prepare the changes: {detail}"
    };
    (publish_running) => {
        "A publish is still running. Close the window again to stop it."
    };
    (publish_replaces_fmt) => {
        "{path} changed at its source after you started your edit. This diff replaces that change."
    };
    (close) => {
        "Close"
    };
    (cancel) => {
        "Cancel"
    };
    (unchanged_lines_fmt) => {
        "Unchanged lines: {count}"
    };
    (sync_failed_fmt) => {
        "Cannot refresh: {detail}"
    };
    (sync_conflict_fmt) => {
        "Changed at the source during your edit: {paths}. Your edits are still here."
    };
    (worker_stopped) => {
        "The task stopped without a result."
    };
    (first_sync) => {
        "Waiting for the first files"
    };
    (first_sync_hint) => {
        "The sources are syncing. Their files appear here when they arrive."
    };
    (nothing_synced) => {
        "No files from these sources"
    };
    (nothing_synced_hint) => {
        "Check the source status above, then choose Refresh."
    };
    (compile_needs_local) => {
        "Add a local source to the manifest. Compiled skills are written beside it."
    };
}
