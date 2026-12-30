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
        "Import external skill"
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
}
