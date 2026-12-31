#[macro_export]
macro_rules! tr_views {
    (import_adds_errors) => {
        "The import adds errors. No file changed."
    };
    (visions) => {
        "Visions"
    };
    (decisions) => {
        "Decisions"
    };
    (modules) => {
        "Modules"
    };
    (kind_vision) => {
        "Vision"
    };
    (kind_decision) => {
        "Decision"
    };
    (document_graph) => {
        "Workflow graph"
    };
    (document_patch) => {
        "Patch"
    };
    (document_rationale) => {
        "Patch rationale"
    };
    (document_decision_spec) => {
        "Decision spec"
    };
    (document_spec) => {
        "Spec"
    };
    (document_overview) => {
        "Overview"
    };
    (document_checks) => {
        "Behavior checks"
    };
    (document_retired) => {
        "Retired skills"
    };
    (document_contract) => {
        "Add-on contract"
    };
    (document_interactions) => {
        "Add-on interactions"
    };
    (document_coverage) => {
        "Upstream coverage"
    };
    (status_experimental) => {
        "Experimental"
    };
    (status_unspecified) => {
        "Unspecified"
    };
    (diag_status_fmt) => {
        "{symbol} has no recognized approval status. Set status explicitly."
    };
    (diag_no_approved_rules_fmt) => {
        "Skill {symbol} will have no rules. None of its rules are approved."
    };
    (filtered_count_fmt) => {
        "{filtered} of {total}"
    };
    (diag_grounding_fmt) => {
        "{symbol} is accepted but lacks approved support from {parents}"
    };
    (direct_add_ons) => {
        "Direct add-ons"
    };
    (loadout_tokens_only) => {
        "Token totals cover skills in loadouts."
    };
    (omitted_not_approved) => {
        "Left out: not approved"
    };
    (no_artifact) => {
        "No compiled SKILL.md"
    };
    (no_artifact_hint) => {
        "Select a valid skill declared in or included by an .awp file."
    };
    (hidden_by_filter) => {
        "Hidden by filter"
    };
    (clear_filter_hint) => {
        "Clear the scope filter to show these items."
    };
    (status_accepted) => {
        "Accepted"
    };
    (status_proposed) => {
        "Proposed"
    };
    (status_deprecated) => {
        "Deprecated"
    };
    (status_superseded) => {
        "Superseded"
    };
    (hooks) => {
        "Hooks"
    };
    (instructions) => {
        "Instructions"
    };
    (mcp_servers) => {
        "MCP servers"
    };
    (subagents) => {
        "Subagents"
    };
    (patches) => {
        "Patches"
    };
    (priority_fmt) => {
        "Priority {value}"
    };
    (confidence_fmt) => {
        "Confidence {value}"
    };
    (expand_all) => {
        "Expand all"
    };
    (collapse_all) => {
        "Collapse all"
    };
    (search_tenets) => {
        "Find a tenet"
    };
    (matches_fmt) => {
        "Matches: {count}"
    };
    (tier_roots) => {
        "Premises and visions"
    };
    (tier_downstream) => {
        "Decisions, guards, outcomes and skills"
    };
    (legend_grounds) => {
        "Grounds"
    };
    (legend_uses) => {
        "Used by"
    };
    (canvas_keys) => {
        "Scroll to move · Ctrl and scroll to zoom"
    };
    (links_fmt) => {
        "Links in: {above} · Links out: {below}"
    };
    (hidden_links_fmt) => {
        "Links to closed groups: {count}"
    };
    (serves) => {
        "Serves"
    };
    (strains) => {
        "In tension"
    };
    (related) => {
        "Related"
    };
    (imports) => {
        "Imports"
    };
    (owner) => {
        "Owner"
    };
    (filter_all) => {
        "All"
    };
    (filter_hits) => {
        "With hits"
    };
    (search_terms) => {
        "Find a term"
    };
    (concept_map) => {
        "Concept map"
    };
    (whole_map) => {
        "Show the whole map"
    };
    (map_hint) => {
        "Click to focus · Double-click to open"
    };
    (no_relations) => {
        "These terms have no relations yet."
    };
    (more_fmt) => {
        "Show {count} more"
    };
    (no_match) => {
        "No match"
    };
    (no_match_hint) => {
        "Change the filter or the search."
    };
    (entry) => {
        "Entry"
    };
    (triggers) => {
        "Triggers"
    };
    (rendered) => {
        "Rendered text"
    };
    (format_awp) => {
        "AWP workflow"
    };
    (format_markdown) => {
        "Markdown"
    };
    (graph_hint) => {
        "Click a stage to show only its step · Double-click to open its source"
    };
    (steps_fmt) => {
        "Steps: {count}"
    };
    (search_workflows) => {
        "Find a workflow"
    };
    (plain_guides) => {
        "Without steps"
    };
    (decision_map) => {
        "Decision map"
    };
    (decision_map_fmt) => {
        "Decisions: {decisions} · Tenets: {tenets}"
    };
    (body_lines_fmt) => {
        "{count} of {limit} lines"
    };
    (review_when) => {
        "Review when"
    };
    (open_spec) => {
        "Open the spec"
    };
    (search_decisions) => {
        "Find a decision"
    };
    (no_decisions) => {
        "No decisions here"
    };
    (no_decisions_hint) => {
        "Choose another project, or add a decision to this one."
    };
    (no_area) => {
        "No area"
    };
    (requires) => {
        "Requires"
    };
    (open_checks) => {
        "Open the checks"
    };
    (no_patches) => {
        "No patches"
    };
    (no_patches_hint) => {
        "This selection has no patch series."
    };
    (patches_fmt) => {
        "Patches: {count}"
    };
    (source) => {
        "Source"
    };
    (providers) => {
        "Provided by"
    };
    (contracts) => {
        "Contracts"
    };
    (interactions) => {
        "Interactions"
    };
    (tracked) => {
        "Tracked upstreams"
    };
    (ignored) => {
        "Ignored upstream items"
    };
    (external_skills) => {
        "External skills"
    };
    (patch_series) => {
        "Patch series"
    };
    (other_add_ons) => {
        "Other add-ons"
    };
    (agreements) => {
        "Contracts and interactions"
    };
    (search_overlays) => {
        "Find by name"
    };
    (no_external) => {
        "No external skills"
    };
    (no_external_hint) => {
        "Import a skill from a Git repository to track it here."
    };
    (import_skill) => {
        $crate::Locale::En.key_import()
    };
    (import_name) => {
        "Name"
    };
    (import_name_hint) => {
        "Short skill name"
    };
    (import_url) => {
        "Repository URL"
    };
    (import_url_hint) => {
        "https://example.org/skills.git"
    };
    (import_pin_hint) => {
        "Commit, tag or branch"
    };
    (import_path_hint) => {
        "Folder of the skill in the repository"
    };
    (import_description) => {
        "Description"
    };
    (import_description_hint) => {
        "What the skill does"
    };
    (import_reason) => {
        "Reason"
    };
    (import_reason_hint) => {
        "Why you want it"
    };
    (compatibility) => {
        "Works with"
    };
    (compatibility_hint) => {
        "Harness names, separated by commas"
    };
    (import_mode) => {
        "Mode"
    };
    (catalog_only) => {
        "Catalog only"
    };
    (import_preview) => {
        "Preview the import"
    };
    (import_incomplete) => {
        "Fill in every field except Works with."
    };
    (import_staged_fmt) => {
        "Added {name} as unsaved changes in {files}. Save to keep it."
    };
    (exempt) => {
        "Exempt"
    };
    (open_budgets) => {
        "Open the budget file"
    };
    (ceilings) => {
        "Ceilings"
    };
    (specs) => {
        "Specs"
    };
    (entrypoint) => {
        "Entry point"
    };
    (markers) => {
        "Markers"
    };
    (resources_fmt) => {
        "{name}: {count} resources"
    };
    (jump_tenets) => {
        "Tenets and decisions"
    };
    (jump_decisions) => {
        "Decision map"
    };
    (jump_glossary) => {
        "Glossary map"
    };
    (status) => {
        "Status"
    };
    (category) => {
        "Category"
    };
    (repositories) => {
        "Repositories"
    };
    (council_seat) => {
        "Council seat"
    };
    (no_council_seat) => {
        "No council seat"
    };
    (bot_fmt) => {
        "Bot: {name}"
    };
    (no_bot) => {
        "No bot linked"
    };
    (advisers_live) => {
        "Live seats"
    };
    (advisers_quiet) => {
        "Quiet pattern-keepers"
    };
    (advisers_market) => {
        "Marketplace only"
    };
    (overview_adapter) => {
        "Overview and adapter"
    };
    (guards_budgets) => {
        "Guards and budgets"
    };
    (other_files) => {
        "Other files"
    };
    (pick_scopes) => {
        "Choose projects, advisers or loadouts"
    };
    (picked_fmt) => {
        "Chosen: {count}"
    };
    (search_scopes) => {
        "Find a project, adviser or loadout"
    };
    (include_global) => {
        "Include Global"
    };
    (clear_filter) => {
        "Clear"
    };
    (remove_filter) => {
        "Remove this filter"
    };
    (open_scope) => {
        "Open this scope"
    };
    (format_yaml) => {
        "YAML workflow"
    };
    (backing_doc) => {
        "Written guide"
    };
    (only_if) => {
        "Only if"
    };
    (choose_one) => {
        "Choose one route"
    };
    (choices_fmt) => {
        "Routes: {count}"
    };
    (workflow_catalog) => {
        "Workflow catalog"
    };
    (exclusions) => {
        "Files that are not workflows"
    };
    (exclusions_hint) => {
        "The workflow list skips these files. Select one to read it."
    };
    (group_by) => {
        "Group by"
    };
    (no_loadout) => {
        "No loadout"
    };
    (patched_fmt) => {
        "Patched: {count}"
    };
    (base_loading) => {
        "Fetching the upstream files"
    };
    (base_failed_fmt) => {
        "Cannot fetch the upstream files: {detail}"
    };
    (retry) => {
        "Retry"
    };
    (base_absent) => {
        "The upstream does not have this file at the pinned version."
    };
    (on_base) => {
        "On base"
    };
    (on_base_hint) => {
        "The whole file before this patch, with the changes of this patch"
    };
    (cumulative) => {
        "Cumulative"
    };
    (cumulative_hint) => {
        "Every change from the upstream file up to this patch"
    };
    (patched_preview) => {
        "Patched preview"
    };
    (patched_preview_hint) => {
        "The file after this patch"
    };
    (raw_diff) => {
        "Raw diff"
    };
    (raw_diff_hint) => {
        "The patch file as it is stored"
    };
    (all_context) => {
        "Expand all context"
    };
    (gap_fmt) => {
        "··· {count} unchanged lines"
    };
    (gap_hint) => {
        "Show these lines"
    };
    (next_change) => {
        "Next"
    };
    (previous_change) => {
        "Previous"
    };
    (change_of_fmt) => {
        "Change {place} of {count}"
    };
    (changes_fmt) => {
        "Changes: {count}"
    };
    (failed_hunks_fmt) => {
        "Parts that do not fit the base: {count}"
    };
    (incomplete_preview) => {
        "Incomplete result"
    };
    (approximate_comparison) => {
        "This change is too large for an exact comparison, so the changed lines are approximate."
    };
    (new_file) => {
        "New file"
    };
    (empty_file) => {
        "This file is empty after the patch."
    };
    (upstream_file) => {
        "Upstream skill"
    };
    (no_upstream) => {
        "No upstream repository pinned — showing unified diff"
    };
    (no_targets) => {
        "No text changes to apply — showing unified diff"
    };
    (other_targets) => {
        "This patch changes other files of the same upstream."
    };
    (not_readable) => {
        "Studio cannot read this file as a record. Open the source to correct it."
    };
    (mentioned) => {
        "Links"
    };
    (outline) => {
        "On this page"
    };
    (grade_fmt) => {
        "Grade {grade}"
    };
    (entries) => {
        "Entries"
    };
    (must_contain) => {
        "Must contain"
    };
    (must_exclude) => {
        "Must exclude"
    };
    (no_state) => {
        "No decision"
    };
    (intent) => {
        "Intent"
    };
    (reason) => {
        "Reason"
    };
    (need_lives_in) => {
        "Now covered by"
    };
    (criteria) => {
        "Criteria"
    };
    (reasons) => {
        "Reasons"
    };
    (hosts) => {
        "Hosts"
    };
    (registries) => {
        "Registries"
    };
    (enabled) => {
        "Enabled"
    };
    (disabled) => {
        "Disabled"
    };
    (open_lineage) => {
        "Open the tenet lineage"
    };
    (where_mounted) => {
        "Loadouts of each profile"
    };
    (search_loadouts) => {
        "Find a loadout"
    };
    (search_skills) => {
        "Find a skill"
    };
    (search_advisers) => {
        "Find an adviser"
    };
    (search_projects) => {
        "Find a project"
    };
    (projects_fmt) => {
        "Projects: {count}"
    };
}
