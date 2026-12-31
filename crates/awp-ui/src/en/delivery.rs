#[macro_export]
macro_rules! tr_delivery {
    (place_delivery) => {
        "Delivery"
    };
    (place_instructions) => {
        "Instructions"
    };
    (place_reasons) => {
        "Reasons"
    };
    (place_projects) => {
        "Projects"
    };
    (place_findings) => {
        "Findings"
    };
    (place_changes) => {
        "Changes"
    };
    (places) => {
        "Places"
    };
    (hint_delivery) => {
        "Who gets what?"
    };
    (hint_instructions) => {
        "Where is it written?"
    };
    (hint_reasons) => {
        "Why does it exist?"
    };
    (hint_projects) => {
        "How is the work organized?"
    };
    (hint_findings) => {
        "What is wrong?"
    };
    (hint_changes) => {
        "What have I changed?"
    };
    (harnesses) => {
        "Harnesses"
    };
    (harness) => {
        "Harness"
    };
    (external_skills) => {
        "External skills"
    };
    (documents) => {
        "Documents"
    };
    (view_effective) => {
        "Effective"
    };
    (view_overview) => {
        "Overview"
    };
    (view_as) => {
        "View as"
    };
    (view_as_fmt) => {
        "{view}: {name}"
    };
    (view_whole) => {
        "Whole workspace"
    };
    (view_count_fmt) => {
        "{count} chosen"
    };
    (view_search) => {
        "Find a receiver"
    };
    (view_add) => {
        "Add to the view"
    };
    (view_remove) => {
        "Remove from the view"
    };
    (view_keys_fmt) => {
        "Use {add} to add or remove a name."
    };
    (receives) => {
        "Receives"
    };
    (receives_hint) => {
        "Show everything that reaches this receiver"
    };
    (owns) => {
        "Owns"
    };
    (owns_hint) => {
        "Show only what this owner defines"
    };
    (hidden_one_fmt) => {
        "{count} item hidden by {view} · {show}"
    };
    (hidden_many_fmt) => {
        "{count} items hidden by {view} · {show}"
    };
    (hidden_all_fmt) => {
        "Everything here is hidden by {view}"
    };
    (hidden_all_hint) => {
        "Show the whole workspace to see these items."
    };
    (show_all) => {
        "Show"
    };
    (outside_view) => {
        "Outside this view"
    };
    (search_commands) => {
        "Search or run a command"
    };
    (more_actions) => {
        "More actions"
    };
    (sync) => {
        "Sync"
    };
    (sync_hint) => {
        "Fetch the newest files from every source"
    };
    (toggle_sidebar) => {
        "Show or hide the sidebar"
    };
    (toggle_inspector) => {
        "Show or hide the details"
    };
    (details) => {
        "Details"
    };
    (back) => {
        "Back"
    };
    (forward) => {
        "Forward"
    };
    (workspace) => {
        "Workspace"
    };
    (open_other) => {
        "Open another workspace"
    };
    (sources) => {
        "Sources"
    };
    (sources_current_fmt) => {
        "{current} of {total} sources current"
    };
    (source_local) => {
        "Local folder"
    };
    (source_sync) => {
        "Sources are syncing"
    };
    (unsaved_fmt) => {
        "{count} unsaved"
    };
    (unpublished_fmt) => {
        "{count} not published"
    };
    (in_review_fmt) => {
        "{count} in review"
    };
    (nothing_changed) => {
        "No changes"
    };
    (diagnostics) => {
        "Diagnostics:"
    };
    (errors_fmt) => {
        "{count} errors"
    };
    (warnings_fmt) => {
        "{count} warnings"
    };
    (hint_tree_fmt) => {
        "Arrows move and fold · {peek} peek · {open} open"
    };
    (hint_source_fmt) => {
        "Esc leaves the editor · {pane} next pane"
    };
    (hint_list_fmt) => {
        "Arrows move · {peek} peek · {open} open"
    };
    (hint_rows_fmt) => {
        "Arrows move · {peek} peek · {open} source · {difference} next difference"
    };
    (hint_page_fmt) => {
        "Arrows scroll · {pane} next pane · Tab next link"
    };
    (item) => {
        "Item"
    };
    (source) => {
        "Source"
    };
    (installed) => {
        "Installed"
    };
    (loaded) => {
        "Loaded"
    };
    (tokens) => {
        "Tokens"
    };
    (on_demand) => {
        "On demand"
    };
    (our_text) => {
        "Our text"
    };
    (of_budget_fmt) => {
        "{used} of {budget}"
    };
    (runtime) => {
        "Runtime"
    };
    (total) => {
        "Total"
    };
    (at_least_fmt) => {
        "at least {count}"
    };
    (unknown) => {
        "Unknown"
    };
    (over_budget) => {
        "Over budget"
    };
    (drifted) => {
        "Drifted"
    };
    (missing) => {
        "Missing"
    };
    (loaded_yes) => {
        "Loaded"
    };
    (loaded_no) => {
        "Not loaded"
    };
    (over_limit) => {
        "Over file limit"
    };
    (counted_in_fmt) => {
        "counted in {place}"
    };
    (also_through_fmt) => {
        "Also through {place}"
    };
    (left_out_fmt) => {
        "Left out: not approved ({count})"
    };
    (left_out) => {
        "Left out"
    };
    (no_harness) => {
        "No harness"
    };
    (no_harness_hint) => {
        "No harness is declared, so installed and loaded states can be unknown."
    };
    (nothing_delivered) => {
        "Nothing reaches this receiver"
    };
    (nothing_delivered_hint) => {
        "Add a loadout, an add-on or an instruction file."
    };
    (cannot_resolve) => {
        "This delivery cannot be resolved"
    };
    (unresolved) => {
        "Cannot be resolved"
    };
    (why_here) => {
        "Why it is here"
    };
    (why_left_out) => {
        "Why it is left out"
    };
    (counted_here) => {
        "Counted here"
    };
    (size) => {
        "Size"
    };
    (chars_fmt) => {
        "{count} characters"
    };
    (chars_limit_fmt) => {
        "{count} of {limit} characters"
    };
    (baseline) => {
        "Baseline"
    };
    (review_when) => {
        "Review when"
    };
    (confidence) => {
        "Confidence"
    };
    (priority) => {
        "Priority"
    };
    (used_by) => {
        "Used by"
    };
    (not_used) => {
        "Nothing refers to this item"
    };
    (revision_source) => {
        "Source revision"
    };
    (revision_installed) => {
        "Installed revision"
    };
    (select_row) => {
        "Select an item"
    };
    (select_row_hint) => {
        "The reasons, limits and uses of the selected item appear here."
    };
    (open_source) => {
        "Open source"
    };
    (no_source) => {
        "No source available"
    };
    (peek_keys_fmt) => {
        "Arrows update this · {open} opens · Esc closes"
    };
    (kind_instruction) => {
        "Instruction file"
    };
    (kind_add_on) => {
        "Add-on"
    };
    (kind_skill) => {
        "Skill"
    };
    (kind_overlay) => {
        "External skill"
    };
    (kind_patch) => {
        "Patch"
    };
    (kind_guard) => {
        "Guard"
    };
    (kind_role) => {
        "Independent role"
    };
    (trust_rule) => {
        "Trust rule"
    };
    (file_order) => {
        "Files, in order"
    };
    (file_limit) => {
        "File limit"
    };
    (budget) => {
        "Token budget"
    };
    (hook_events) => {
        "Hook events"
    };
    (supported_kinds) => {
        "Supported kinds"
    };
    (independent_roles) => {
        "Independent roles"
    };
    (used_by_profiles) => {
        "Used by profiles"
    };
    (declared_empty) => {
        "None"
    };
    (not_declared) => {
        "Not declared"
    };
    (tokens_fmt) => {
        "{count} tokens"
    };
    (no_harnesses) => {
        "No harness is declared"
    };
    (no_harnesses_hint) => {
        "Add harness records to the workspace file to compare what each one loads."
    };
    (no_documents) => {
        "No documents"
    };
    (no_documents_hint) => {
        "This workspace has no rule documents."
    };
    (differences) => {
        "Delivery differences"
    };
    (omissions) => {
        "Left out: not approved"
    };
    (problems) => {
        "Problems"
    };
    (no_findings) => {
        "Nothing needs attention"
    };
    (no_findings_hint) => {
        "Every rule passes and no installed copy differs."
    };
    (more_receivers_fmt) => {
        "{name} and {count} more"
    };
    (unsaved_files) => {
        "Unsaved files"
    };
    (incoming) => {
        "Changed at the source"
    };
    (proposals) => {
        "In review"
    };
    (no_changes) => {
        "Nothing has changed"
    };
    (no_changes_hint) => {
        "Unsaved edits, incoming updates and proposals appear here."
    };
    (location_fmt) => {
        "{path}:{line}"
    };
    (ratchet) => {
        "Ratchet"
    };
}
