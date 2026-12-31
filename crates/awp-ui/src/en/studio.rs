#[macro_export]
macro_rules! tr_studio {
    (view_group) => {
        "Group"
    };
    (tab_group_hint) => {
        "Totals, parts, members and detail of this group"
    };
    (tab_effective_hint) => {
        "What the receiver gets, and where each item comes from"
    };
    (tab_overview_hint) => {
        "The definition and its links"
    };
    (tab_split_hint) => {
        "Text and overview side by side"
    };
    (tab_source_hint) => {
        "The text of the file"
    };
    (tab_compiled_hint) => {
        "The files that Compile writes"
    };
    (close_tab) => {
        "Close tab"
    };
    (close_others) => {
        "Close other tabs"
    };
    (keep_tab) => {
        "Keep open"
    };
    (keep_hint) => {
        "Preview tab. Double-click, press Enter or edit to keep it open."
    };
    (unsaved_mark) => {
        "This tab has unsaved changes"
    };
    (beside_mark) => {
        "Shown beside the active tab"
    };
    (compare) => {
        "Compare beside"
    };
    (compare_with) => {
        "Compare with"
    };
    (compare_none) => {
        "Open a second tab to compare it here."
    };
    (compare_end) => {
        "Close the comparison"
    };
    (search_text) => {
        "Search in files"
    };
    (search_box) => {
        "Text to find"
    };
    (search_path) => {
        "Path contains"
    };
    (search_case) => {
        "Match case"
    };
    (search_case_hint) => {
        "Tell upper case and lower case apart"
    };
    (search_every) => {
        "All sources"
    };
    (search_wait) => {
        "Searching…"
    };
    (search_counts_fmt) => {
        "{hits} matches in {files} files"
    };
    (search_truncated_fmt) => {
        "Only the first {shown} of {hits} matches are shown. Make the search narrower."
    };
    (search_start) => {
        "Search the text of this workspace"
    };
    (search_start_hint) => {
        "Type a word. Use the arrow keys to move and Enter to open the line."
    };
    (search_none) => {
        "No file has this text"
    };
    (search_none_hint) => {
        "Check the spelling, or remove a filter."
    };
    (line_fmt) => {
        "Line {line}"
    };
    (settings) => {
        "Settings"
    };
    (settings_hint) => {
        "Your choices, where each value comes from, and the files that keep them."
    };
    (setting_theme) => {
        "Theme"
    };
    (setting_theme_hint) => {
        "Colors of the whole window"
    };
    (setting_text) => {
        "Text size"
    };
    (setting_text_hint) => {
        "Makes all text and controls larger or smaller at once"
    };
    (setting_smaller) => {
        "Make text smaller"
    };
    (setting_larger) => {
        "Make text larger"
    };
    (setting_keys) => {
        "Keymap"
    };
    (setting_keys_hint) => {
        "Keys that move the cursor in lists and trees"
    };
    (keys_default) => {
        "Arrow keys"
    };
    (keys_vim) => {
        "Arrow keys and H J K L"
    };
    (setting_restore) => {
        "Restore session"
    };
    (setting_restore_hint) => {
        "Open the same tabs again when this workspace opens"
    };
    (setting_output) => {
        "Output target"
    };
    (setting_output_hint) => {
        "Where Compile writes its files. A change here lasts until the window closes."
    };
    (output_plain) => {
        "Output folder"
    };
    (switch_on) => {
        "On"
    };
    (switch_off) => {
        "Off"
    };
    (copy) => {
        "Copy path"
    };
    (reset) => {
        "Reset"
    };
    (reset_hint) => {
        "Return to the next value below this one"
    };
    (from_default) => {
        "Default"
    };
    (from_default_hint) => {
        "The built-in value. Nothing overrides it."
    };
    (from_user) => {
        "User"
    };
    (from_user_hint) => {
        "Saved in your settings file. It applies to every workspace."
    };
    (from_workspace) => {
        "Workspace"
    };
    (from_workspace_hint) => {
        "Declared in the workspace file. It applies to everyone who opens it."
    };
    (from_session) => {
        "Local session"
    };
    (from_session_hint) => {
        "Changed in this window only. It is not saved."
    };
    (files_kept) => {
        "Files"
    };
    (file_settings) => {
        "Settings file"
    };
    (file_session) => {
        "Session file"
    };
    (file_workspace) => {
        "Workspace file"
    };
    (file_none) => {
        "Not saved"
    };
    (sources_page) => {
        "Workspace & Sources"
    };
    (sources_page_hint) => {
        "What the workspace file declares, and what was loaded from it."
    };
    (sources_open) => {
        "Open the workspace and its sources"
    };
    (workspace_switch) => {
        "Open another workspace"
    };
    (sources_none) => {
        "This workspace is a folder"
    };
    (sources_none_hint) => {
        "A workspace file adds sources, harnesses, read-only rules and output targets."
    };
    (sources_failed) => {
        "The workspace file cannot be read"
    };
    (source_root) => {
        "Folder"
    };
    (source_layout) => {
        "Layout"
    };
    (source_rules) => {
        "Read-only rules"
    };
    (source_rules_none) => {
        "No path is read-only"
    };
    (skipped) => {
        "Skipped files"
    };
    (skipped_none) => {
        "Every file was loaded"
    };
    (skip_directory) => {
        "Ignored folder"
    };
    (skip_special) => {
        "Link or special file"
    };
    (skip_outside) => {
        "Outside the declared layout"
    };
    (skip_text) => {
        "Not valid text"
    };
    (skip_profile) => {
        "The adviser has no profile"
    };
    (skip_owner) => {
        "The owner is not valid"
    };
    (targets) => {
        "Output targets"
    };
    (targets_none) => {
        "No output target is declared. Compile writes to dist."
    };
    (target_chosen) => {
        "Compile writes here"
    };
    (target_choose) => {
        "Use for Compile"
    };
    (compile_to_fmt) => {
        "Compile to {name}"
    };
    (compile_stale) => {
        "Nothing was compiled. The workspace file on disk is not the one that is loaded. Reload it, then compile again."
    };
    (reload) => {
        "Reload"
    };
    (cache_dir) => {
        "Cache folder"
    };
    (manifest) => {
        "Workspace file"
    };
    (manifest_hint) => {
        "Read only. It shows the text that was loaded."
    };
    (impact) => {
        "Effect on receivers"
    };
    (impact_wait) => {
        "Working out the effect on each receiver"
    };
    (impact_same) => {
        "No receiver changes size."
    };
    (impact_rest_fmt) => {
        "Receivers with no change: {count}"
    };
    (impact_budget_fmt) => {
        "budget {budget}"
    };
    (impact_known) => {
        "Known part"
    };
    (impact_unknown_hint) => {
        "Some items have no known size, so the total is unknown."
    };
    (impact_unresolved_hint) => {
        "What this receiver gets could not be resolved, so the change is unknown."
    };
    (impact_added) => {
        "New"
    };
    (impact_removed) => {
        "Removed"
    };
    (impact_failed) => {
        "The effect on receivers could not be worked out."
    };
    (level_summary) => {
        "Summary"
    };
    (level_composition) => {
        "Composition"
    };
    (level_members) => {
        "Members"
    };
    (level_detail) => {
        "Detail"
    };
    (level_hint) => {
        "Fold or unfold this level"
    };
    (detail_pick) => {
        "Select a member to see its detail. Space peeks and Enter opens it."
    };
    (stat_items) => {
        "Items"
    };
    (stat_tokens) => {
        "Tokens"
    };
    (stat_findings) => {
        "Findings"
    };
    (stat_kinds) => {
        "Kinds"
    };
    (stat_hidden) => {
        "Hidden by the view"
    };
    (stat_tokens_hint) => {
        "Tokens that these items add when they are delivered"
    };
    (stat_findings_hint) => {
        "Problems, differences and overdue reviews of these items"
    };
    (by_kind) => {
        "By kind"
    };
    (by_loadout) => {
        "By loadout"
    };
    (by_harness) => {
        "By harness"
    };
    (share_hint) => {
        "Click to show only this kind. Click again to show all."
    };
    (group_empty) => {
        "This group is empty"
    };
    (group_empty_hint) => {
        "Items appear here when a file declares them."
    };
    (group_wait) => {
        "Counting this group"
    };
    (kind_document) => {
        "Document"
    };
    (kind_surface) => {
        "Surface"
    };
    (sort_name) => {
        "Name"
    };
    (sort_tokens) => {
        "Tokens"
    };
    (sort_findings) => {
        "Findings"
    };
    (share_fmt) => {
        "{share}% of the tokens in this group"
    };
    (open_member) => {
        "Open"
    };
    (set_all) => {
        "All"
    };
    (set_pinned) => {
        "Pinned"
    };
    (set_new) => {
        "New collection"
    };
    (set_new_hint) => {
        "Name of the collection"
    };
    (set_add) => {
        "Create"
    };
    (set_drop) => {
        "Delete this collection"
    };
    (set_edit) => {
        "Add to a collection"
    };
    (set_hint) => {
        "Collections and pins are yours. They stay in the local session file."
    };
    (saved_views) => {
        "Saved views"
    };
    (save_view) => {
        "Save a view"
    };
    (save_view_hint) => {
        "Save an open tab under its name"
    };
    (save_tab) => {
        "Save as a view"
    };
    (view_drop) => {
        "Remove this view"
    };
    (pin) => {
        "Pin this project"
    };
    (unpin) => {
        "Unpin this project"
    };
    (col_title) => {
        "Project"
    };
    (col_status) => {
        "Status"
    };
    (col_uses) => {
        "Uses"
    };
    (col_used_by) => {
        "Used by"
    };
    (col_loadouts) => {
        "Loadouts"
    };
    (col_repos) => {
        "Repositories"
    };
    (col_findings) => {
        "Findings"
    };
    (col_changed) => {
        "Changed"
    };
    (col_uses_hint) => {
        "Projects that this one depends on"
    };
    (col_used_by_hint) => {
        "Projects that depend on this one"
    };
    (col_changed_hint) => {
        "Files of this project with unsaved or unpublished changes"
    };
    (no_projects) => {
        "No project here"
    };
    (no_projects_hint) => {
        "Choose another collection, or declare a project in a file."
    };
    (map) => {
        "Dependency map"
    };
    (map_hint) => {
        "A solid arrow points to a project that is needed. A dashed line is a weaker link. Click a project to open it."
    };
    (map_none) => {
        "No project declares a link to another one."
    };
    (map_loose_fmt) => {
        "Not drawn, no link: {count}"
    };
    (link_depends) => {
        "Depends on"
    };
    (link_related) => {
        "Related to"
    };
    (link_loadout) => {
        "Shared loadout"
    };
    (link_repo) => {
        "Shared repository"
    };
    (link_loadout_fmt) => {
        "Loadout: {names}"
    };
    (link_repo_fmt) => {
        "Repository: {names}"
    };
    (unresolved_fmt) => {
        "Unknown project: {names}"
    };
    (policy_checker) => {
        "Native checker"
    };
    (policy_checker_hint) => {
        "The tool that enforces these rules"
    };
    (policy_rules) => {
        "Rules"
    };
    (policy_cases) => {
        "Expected outcomes"
    };
    (policy_cases_note) => {
        "Verification runs in the external native checker. It is not executed here."
    };
    (policy_no_cases) => {
        "No expected outcome is declared"
    };
    (policy_shared) => {
        "Shared through loadouts"
    };
    (policy_not_shared) => {
        "No loadout shares this policy"
    };
    (policy_files) => {
        "Files"
    };
    (policy_rules_file) => {
        "Rules file"
    };
    (policy_tests_file) => {
        "Test file"
    };
    (policy_definition) => {
        "Definition"
    };
    (policy_none) => {
        "No policy"
    };
    (policy_none_hint) => {
        "A policy is a projection with rules that a native checker enforces."
    };
    (rule_name) => {
        "Rule"
    };
    (rule_enforcement) => {
        "Enforcement"
    };
    (rule_approval) => {
        "Approval"
    };
    (rule_paths) => {
        "Applies to"
    };
    (rule_tenets) => {
        "Tenets"
    };
    (rule_everywhere) => {
        "All files"
    };
    (enforce_required) => {
        "Required"
    };
    (enforce_required_hint) => {
        "A violation blocks the change"
    };
    (enforce_advisory) => {
        "Advisory"
    };
    (enforce_advisory_hint) => {
        "A violation is reported and does not block"
    };
    (enforce_ratchet) => {
        "Ratchet"
    };
    (enforce_ratchet_hint) => {
        "Old violations stay, new ones block"
    };
    (approval_hint) => {
        "Only an approved rule is delivered and enforced"
    };
    (outcome_pass) => {
        "Expect pass"
    };
    (outcome_violation) => {
        "Expect violation"
    };
    (outcome_hint) => {
        "The outcome that the native checker must report for this case. It is not a result."
    };
    (session_failed_fmt) => {
        "The session file could not be used: {detail}"
    };
    (session_changed) => {
        "Another program changed it."
    };
    (session_kept) => {
        "The file stays unchanged. Tabs and collections of this window are not saved."
    };
}
