#[macro_export]
macro_rules! tr {
    (app_title) => {
        "AWP Studio"
    };
    (workspace_path) => {
        "Workspace path"
    };
    (open) => {
        "Open"
    };
    (open_workspace) => {
        "Open workspace"
    };
    (compile) => {
        "Compile"
    };
    (save) => {
        "Save"
    };
    (save_all) => {
        "Save all"
    };
    (skills) => {
        "Skills"
    };
    (workflows) => {
        "Workflows"
    };
    (tenets) => {
        "Tenets"
    };
    (premises) => {
        "Premises"
    };
    (principles) => {
        "Principles"
    };
    (outcomes) => {
        "Outcomes"
    };
    (bundles) => {
        "Bundles"
    };
    (glossary) => {
        "Glossary"
    };
    (guards) => {
        "Guards"
    };
    (loadouts) => {
        "Loadouts"
    };
    (profiles) => {
        "Profiles"
    };
    (loadouts_profiles) => {
        "Loadouts and profiles"
    };
    (overlays) => {
        "Overlays"
    };
    (mode_visual) => {
        "Visual"
    };
    (mode_split) => {
        "Split"
    };
    (mode_source) => {
        "Source"
    };
    (mode_compiled) => {
        "Compiled"
    };
    (dock_problems) => {
        "Problems"
    };
    (dock_references) => {
        "References"
    };
    (dock_what_if) => {
        "What if"
    };
    (no_problems) => {
        "No problems found"
    };
    (no_problems_hint) => {
        "Every symbol resolves and every rule passes."
    };
    (no_references) => {
        "No references"
    };
    (no_references_hint) => {
        "Nothing in this workspace uses the selected symbol."
    };
    (select_symbol) => {
        "Select a symbol"
    };
    (select_symbol_hint) => {
        "Choose an item in the sidebar to see its lineage and source."
    };
    (select_premise) => {
        "Select a premise"
    };
    (select_premise_hint) => {
        "Mark a premise as false to see what falls and what weakens."
    };
    (falls) => {
        "Falls"
    };
    (weakened) => {
        "Weakened"
    };
    (trigger_tokens) => {
        "Trigger tokens"
    };
    (body_tokens) => {
        "Body tokens"
    };
    (total_tokens) => {
        "Total tokens"
    };
    (grade) => {
        "Grade"
    };
    (workspace_missing_fmt) => {
        "This workspace does not exist: {path}"
    };
    (workspace_not_dir_fmt) => {
        "This workspace is not a directory: {path}"
    };
    (workspace_io_fmt) => {
        "Cannot read this workspace: {path}"
    };
    (workspace_load_failed_fmt) => {
        "Cannot load the workspace: {detail}"
    };
    (compiled_to_fmt) => {
        "Compiled {count} skills to {path}"
    };
    (compiled_unsaved_fmt) => {
        "Compiled {count} skills, with unsaved changes in {files}, to {path}"
    };
    (standalone) => {
        "Standalone"
    };
    (saved_fmt) => {
        "Saved {path}"
    };
    (unsaved) => {
        "Unsaved changes"
    };
    (apply_fix) => {
        "Apply fix"
    };
    (command_palette) => {
        "Command palette"
    };
    (command_palette_hint) => {
        "Search symbols and commands"
    };
    (command_palette_empty) => {
        "No matching result"
    };
    (command_palette_empty_hint) => {
        "Try fewer letters or another name."
    };
    (command_palette_keys) => {
        "Arrow keys to move · Enter to open · Esc to close"
    };
    (theme) => {
        "Theme"
    };
    (errors_fmt) => {
        "Errors: {count}"
    };
    (warnings_fmt) => {
        "Warnings: {count}"
    };
    (skills_count_fmt) => {
        "Skills: {count}"
    };
    (tokens_fmt) => {
        "{count} tokens"
    };
    (token_budget_fmt) => {
        "{used} of {budget} tokens"
    };
    (hits_fmt) => {
        "Hits: {count}"
    };
    (reset_view) => {
        "Reset view"
    };
    (all_grounding) => {
        "All"
    };
    (any_grounding) => {
        "Any"
    };
    (all_grounding_hint) => {
        "This principle falls when any one of its premises is false."
    };
    (any_grounding_hint) => {
        "This principle falls only when all of its premises are false."
    };
    (positive_framing) => {
        "Positive framing"
    };
    (balanced_framing) => {
        "Balanced framing"
    };
    (manual_gate) => {
        "Manual gate"
    };
    (exit_gate) => {
        "Exit gate"
    };
    (no_phases) => {
        "No phases"
    };
    (no_phases_hint) => {
        "Add ordered phases to this skill."
    };
    (no_steps) => {
        "No steps"
    };
    (no_steps_hint) => {
        "Add ordered steps to this workflow."
    };
    (no_routes) => {
        "No routes"
    };
    (no_edges) => {
        "No lineage to show"
    };
    (no_edges_hint) => {
        "Ground a principle in a premise to draw its lineage."
    };
    (clear_falsification) => {
        "Clear what-if"
    };
    (mark_false) => {
        "Mark as false"
    };
    (marked_false) => {
        "Marked as false"
    };
    (premise_hint) => {
        "Click to trace. Double-click to mark as false."
    };
    (trace_hint) => {
        "Click to trace its lineage."
    };
    (supporting_premises_fmt) => {
        "Premises: {count}"
    };
    (supported_principles_fmt) => {
        "Principles: {count}"
    };
    (verified_outcomes_fmt) => {
        "Outcomes: {count}"
    };
    (shared_principles) => {
        "Shared principles"
    };
    (always_on) => {
        "Always-on context"
    };
    (budget) => {
        "Budget"
    };
    (no_budget) => {
        "No budget"
    };
    (over_budget) => {
        "Over budget"
    };
    (attached_files) => {
        "Attached files"
    };
    (verified) => {
        "Verified"
    };
    (missing) => {
        "Missing"
    };
    (preview_empty) => {
        "Nothing to preview"
    };
    (preview_empty_hint) => {
        "This skill has no compiled content."
    };
    (phases) => {
        "Phases"
    };
    (steps) => {
        "Steps"
    };
    (routes) => {
        "Routes"
    };
    (next_steps_fmt) => {
        "Next: {steps}"
    };
    (what_if_hint) => {
        "Click a premise to test it."
    };
    (falls_count_fmt) => {
        "Falls: {count}"
    };
    (weakened_count_fmt) => {
        "Weakens: {count}"
    };
    (no_impact) => {
        "No effect"
    };
    (no_impact_hint) => {
        "Nothing in this workspace depends on this premise."
    };
    (no_premises) => {
        "No premises"
    };
    (no_premises_hint) => {
        "Declare a premise to test what depends on it."
    };
    (no_loadout_skills) => {
        "No skills in this loadout"
    };
    (no_loadout_skills_hint) => {
        "Include a skill to measure its context cost."
    };
    (no_shared_principles) => {
        "No shared principles"
    };
    (no_shared_principles_hint) => {
        "No skill in this loadout uses a principle yet."
    };
    (missing_scope) => {
        "Symbol not found"
    };
    (missing_scope_hint) => {
        "It may have been renamed or removed."
    };
    (unmeasured) => {
        "Not measured"
    };
    (matrix_cell_fmt) => {
        "{principle} · {skill}: {coverage}"
    };
    (line_fmt) => {
        "Line {line}"
    };
    (location_fmt) => {
        "{path}:{line}:{column}"
    };
    (rail_lineage) => {
        "Tenet lineage"
    };
    (kind_module) => {
        "Module"
    };
    (kind_premise) => {
        "Premise"
    };
    (kind_principle) => {
        "Principle"
    };
    (kind_outcome) => {
        "Outcome"
    };
    (kind_bundle) => {
        "Bundle"
    };
    (kind_term) => {
        "Term"
    };
    (kind_guard) => {
        "Guard"
    };
    (kind_skill) => {
        "Skill"
    };
    (kind_workflow) => {
        "Workflow"
    };
    (kind_loadout) => {
        "Loadout"
    };
    (kind_profile) => {
        "Profile"
    };
    (kind_overlay) => {
        "Overlay"
    };
    (kind_project) => {
        "Project"
    };
    (kind_adviser) => {
        "Adviser"
    };
    (skill_rule) => {
        "Rule"
    };
    (skill_workflow) => {
        "Workflow"
    };
    (skill_prompt) => {
        "Prompt"
    };
    (skill_router) => {
        "Router"
    };
    (skill_reference) => {
        "Reference"
    };
    (skill_template) => {
        "Template"
    };
    (route_invoke) => {
        "Invoke"
    };
    (route_consult) => {
        "Consult"
    };
    (route_tell_user) => {
        "Tell user"
    };
    (severity_error) => {
        "Error"
    };
    (severity_warning) => {
        "Warning"
    };
    (severity_info) => {
        "Info"
    };
    (coverage_bundle) => {
        "From a bundle"
    };
    (coverage_direct) => {
        "Direct"
    };
    (coverage_excluded) => {
        "Excluded"
    };
    (coverage_none) => {
        "Not used"
    };
    (evidence_command_output) => {
        "Command output"
    };
    (evidence_artifact) => {
        "Artifact"
    };
    (evidence_diff) => {
        "Diff"
    };
    (evidence_verdict) => {
        "Verdict"
    };
    (evidence_measurement) => {
        "Measurement"
    };
    (guard_block) => {
        "Block"
    };
    (guard_warn) => {
        "Warn"
    };
    (guard_audit) => {
        "Audit"
    };
    (overlay_as_is) => {
        "As is"
    };
    (overlay_patched) => {
        "Patched"
    };
    (overlay_tenet) => {
        "Tenet overlay"
    };
    (grade_a) => {
        "A"
    };
    (grade_b) => {
        "B"
    };
    (grade_c) => {
        "C"
    };
    (grade_d) => {
        "D"
    };
    (fix_replace_term_fmt) => {
        "Use “{preferred}”"
    };
    (fix_add_falsifier) => {
        "Add when_false"
    };
    (diag_syntax_fmt) => {
        "Syntax error: {detail}"
    };
    (diag_duplicate_fmt) => {
        "{symbol} is already declared."
    };
    (diag_unresolved_fmt) => {
        "Cannot find {symbol}."
    };
    (diag_wrong_kind_fmt) => {
        "{symbol} is a {actual}. This field needs a {expected}."
    };
    (diag_cycle_fmt) => {
        "These symbols form a cycle: {symbols}"
    };
    (diag_ungrounded_fmt) => {
        "{symbol} has no premise that supports it."
    };
    (diag_missing_falsifier_fmt) => {
        "{symbol} does not say when it is false."
    };
    (diag_avoid_term_fmt) => {
        "Use “{preferred}” instead of “{avoided}”."
    };
    (diag_missing_attachment_fmt) => {
        "Cannot find the attached file {path}."
    };
    (diag_invalid_field_fmt) => {
        "A {kind} skill cannot use {field}."
    };
    (diag_budget_fmt) => {
        "{profile} uses {actual} always-on tokens. Its limit is {limit}."
    };
    (reason_concise_prompt) => {
        "Short, direct prompt"
    };
    (reason_clear_trigger) => {
        "Clear trigger"
    };
    (reason_missing_trigger) => {
        "No trigger"
    };
    (reason_grounded_fmt) => {
        "Grounded principles: {count}"
    };
    (reason_ungrounded_fmt) => {
        "Principles without a premise: {count}"
    };
    (reason_outcomes_fmt) => {
        "Outcome checks: {count}"
    };
    (reason_missing_outcomes) => {
        "No outcome check"
    };
    (reason_phases_fmt) => {
        "Ordered phases: {count}"
    };
    (reason_exit_gates_fmt) => {
        "Phases with an exit gate: {covered} of {total}"
    };
    (reason_routes_fmt) => {
        "Typed routes: {count}"
    };
    (reason_attachments_fmt) => {
        "Verified files: {verified} of {total}"
    };
    (reason_missing_attachments_fmt) => {
        "Missing files: {count}"
    };
    (reason_verbatim_body) => {
        "Verbatim body"
    };
    (reason_missing_body) => {
        "No verbatim body"
    };
    (reason_ceremony) => {
        "Too much fixed structure"
    };
    (reason_high_body_fmt) => {
        "Large body: {tokens} tokens"
    };
    (theme_obsidian) => {
        "Obsidian"
    };
    (theme_hazelnut) => {
        "Hazelnut"
    };
    (theme_midnight_neon) => {
        "Midnight Neon"
    };
    (theme_dracula) => {
        "Dracula"
    };
    (theme_nord) => {
        "Nord"
    };
    (theme_crisp_light) => {
        "Crisp Light"
    };
    (reload) => {
        "Reload"
    };
    (opening_fmt) => {
        "Opening {path}"
    };
    (open_workspace_hint) => {
        "Enter a folder path above, then choose Open."
    };
    (no_files) => {
        "No .awp files"
    };
    (no_files_hint) => {
        "Open a folder that contains .awp files."
    };
    (no_items) => {
        "Nothing here"
    };
    (no_items_hint) => {
        "This workspace does not declare any of these."
    };
    (trigger_tokens_fmt) => {
        "Trigger tokens: {count}"
    };
    (show_workspace) => {
        "Show the whole workspace"
    };
    (toggle_dock) => {
        "Show or hide this panel"
    };
    (select_skill) => {
        "Select a skill"
    };
    (select_skill_hint) => {
        "Choose a skill to see its compiled SKILL.md."
    };
    (compile_blocked_fmt) => {
        "Fix the errors before you compile. Errors: {count}"
    };
    (compile_failed_fmt) => {
        "Cannot compile: {detail}"
    };
    (save_failed_fmt) => {
        "Cannot save: {detail}"
    };
    (save_conflict_fmt) => {
        "Changed, removed or unreadable on disk: {paths}"
    };
    (overwrite) => {
        "Overwrite"
    };
    (unsaved_files_fmt) => {
        "Unsaved changes in {paths}"
    };
    (discard_changes) => {
        "Discard changes"
    };
    (dismiss) => {
        "Dismiss"
    };
    (settings_failed_fmt) => {
        "Cannot save the settings: {detail}"
    };
    (field_trigger) => {
        "Trigger"
    };
    (field_goal) => {
        "Goal"
    };
    (field_avoid) => {
        "Words to avoid"
    };
    (field_runs_at) => {
        "Runs at"
    };
    (field_check) => {
        "Check"
    };
    (field_serves) => {
        "Serves"
    };
    (field_tensions) => {
        "In tension with"
    };
    (field_upstream) => {
        "Upstream"
    };
    (field_pin) => {
        "Pinned version"
    };
    (field_path) => {
        "Path"
    };
    (field_drops) => {
        "Intentional drops"
    };
    (field_target) => {
        "Compiles to"
    };
}
