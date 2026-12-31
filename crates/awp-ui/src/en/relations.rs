#[macro_export]
macro_rules! tr_relations {
    (policy) => { "Policy" };
    (policies) => { "Policies" };
    (uses) => {
        "Uses"
    };
    (uses_nothing) => {
        "This item uses no other item"
    };
    (other_references) => {
        "Other references"
    };
    (explicit_links) => {
        "Explicit links"
    };
    (preferred_mentions) => {
        "Preferred-term mentions"
    };
    (mentions_hint) => {
        "Text mentions only. They are not dependencies."
    };
    (avoided_words) => {
        "Avoided words"
    };
    (unclear_matches) => {
        "Unclear matches"
    };
    (unclear_hint) => {
        "More than one term claims this word."
    };
    (no_usages) => {
        "None"
    };
    (usages) => {
        "Glossary usages"
    };
    (quoted_fmt) => {
        "“{text}” · {place}"
    };
    (relations_wait) => {
        "Relations are still being worked out"
    };
    (peek_uses_keys_fmt) => {
        "Arrows update this · {source} opens the source · {uses} opens Details"
    };
    (relation_compiles) => {
        "Compiles to"
    };
    (relation_upstream) => {
        "Builds on"
    };
    (relation_drops) => {
        "Drops"
    };
    (relation_grounded) => {
        "Grounded in"
    };
    (relation_includes) => {
        "Includes"
    };
    (relation_proves) => {
        "Proves"
    };
    (relation_routes) => {
        "Routes to"
    };
    (relation_serves) => {
        "Serves"
    };
    (relation_strains) => {
        "In tension"
    };
    (relation_uses) => {
        "Uses"
    };
    (relation_bug) => {
        "Bug premise"
    };
    (relation_binds) => {
        "Binds"
    };
    (relation_related) => {
        "Related"
    };
    (relation_imports) => {
        "Imports"
    };
    (relation_term) => {
        "Uses the term"
    };
    (relation_extends) => {
        "Extends"
    };
    (relation_belongs) => {
        "Belongs to"
    };
    (group_in_force) => {
        "In force"
    };
    (group_waiting) => {
        "Waiting for ruling"
    };
    (group_no_status) => {
        "No status"
    };
    (group_retired) => {
        "Retired"
    };
    (status_falsified) => {
        "Falsified"
    };
    (status) => {
        "Status"
    };
    (review_by) => {
        "Review by"
    };
    (review_overdue) => {
        "Review overdue"
    };
    (sort) => {
        "Sort"
    };
    (sort_default) => {
        "Default"
    };
    (sort_priority) => {
        "Priority"
    };
    (sort_priority_hint) => {
        "Priority 1 comes first. Items without a priority come last."
    };
    (sort_confidence) => {
        "Confidence"
    };
    (sort_confidence_hint) => {
        "The surest item comes first. Items without a confidence come last."
    };
    (sort_review) => {
        "Review due"
    };
    (sort_review_hint) => {
        "The earliest review date comes first. Items without a date come last."
    };
    (ranking) => {
        "Ranking"
    };
    (tenet_map) => {
        "Map"
    };
    (percent_fmt) => {
        "{value}%"
    };
    (surfaces) => {
        "Surfaces"
    };
    (surfaces_title) => {
        "Instruction surfaces"
    };
    (owner) => {
        "Owner"
    };
    (format) => {
        "Format"
    };
    (origin) => {
        "Origin"
    };
    (loads) => {
        "Loads"
    };
    (receivers) => {
        "Receivers"
    };
    (order) => {
        "Order"
    };
    (path) => {
        "Path"
    };
    (defines) => {
        "Defines"
    };
    (adapts) => {
        "Adapts"
    };
    (built_from) => {
        "Built from"
    };
    (origin_authored) => {
        "Authored"
    };
    (origin_built) => {
        "Built"
    };
    (origin_runtime) => {
        "Runtime"
    };
    (trigger_always) => {
        "Always on"
    };
    (trigger_demand) => {
        "On demand"
    };
    (trigger_hook) => {
        "Hook"
    };
    (trigger_manual) => {
        "Manual"
    };
    (no_receiver) => {
        "Nobody"
    };
    (order_in_fmt) => {
        "{place} in {harness}"
    };
    (no_surfaces) => {
        "No instruction surface"
    };
    (no_surfaces_hint) => {
        "Add an instruction file, a skill or a surface record to the workspace."
    };
    (responsibilities) => {
        "Who is responsible"
    };
    (topic) => {
        "Topic"
    };
    (cell_defines) => {
        "DEFINES"
    };
    (cell_uses) => {
        "uses"
    };
    (cell_adapts) => {
        "adapts"
    };
    (owners_fmt) => {
        "{count} owners define this"
    };
    (no_topics) => {
        "No surface declares a topic"
    };
    (no_topics_hint) => {
        "Add defines, uses or adapts to a surface record in the workspace file."
    };
    (overlaps) => {
        "Overlap and drift"
    };
    (no_overlaps) => {
        "No overlap and no drift"
    };
    (finding_collision) => {
        "Two owners write one file"
    };
    (finding_copy) => {
        "Exact copy without a shared origin"
    };
    (finding_drift) => {
        "Built text differs from its source"
    };
    (finding_unreached) => {
        "Reaches nobody"
    };
    (finding_overlap) => {
        "Two surfaces define this"
    };
    (pair_fmt) => {
        "{left} and {right}"
    };
    (no_shared_lines) => {
        "No line is the same on both sides"
    };
    (shared_lines) => {
        "Marked lines are the same on both sides"
    };
    (changed_lines) => {
        "Marked lines differ"
    };
    (no_text) => {
        "No text is available here"
    };
    (keep_owner) => {
        "Keep one owner"
    };
    (which_owner) => {
        "Who keeps it?"
    };
    (intended_copy) => {
        "Intended copy"
    };
    (not_same) => {
        "Not the same"
    };
    (later) => {
        "Later"
    };
    (kept_fmt) => {
        "Keep {owner}"
    };
    (settled) => {
        "Settled"
    };
    (reopen) => {
        "Reopen"
    };
    (no_ruling_needed) => {
        "A ruling cannot settle this. Change the text or its owner."
    };
    (rule_needs_file) => {
        "Open a workspace file to save rulings. A folder has no place for them."
    };
    (rule_read_only) => {
        "The workspace file is read-only, so rulings cannot be saved."
    };
    (rule_unsupported) => {
        "The rulings in the workspace file have comments or a layout that cannot be kept here. Edit overlap_rulings by hand."
    };
    (rule_conflict) => {
        "The workspace file changed after it was opened. Refresh, then rule again."
    };
    (rule_failed_fmt) => {
        "The ruling was not saved: {detail}"
    };
    (software_patches) => {
        "Software patches"
    };
    (software_patch) => {
        "Software patch"
    };
    (skill_patch) => {
        "Patched"
    };
    (skill_patches) => {
        "Skill patches"
    };
    (skill_patch_hint) => {
        "Open the patch on its base"
    };
    (scope_everywhere) => {
        "Everywhere"
    };
    (scope_project_fmt) => {
        "Project {name}"
    };
    (scope_repo_fmt) => {
        "Repository {name}"
    };
    (patched_software) => {
        "Software"
    };
    (scope) => {
        "Scope"
    };
    (why) => {
        "Why"
    };
    (until_when) => {
        "Until when"
    };
    (bug_premise) => {
        "Bug premise"
    };
    (no_until) => {
        "No end is declared"
    };
    (no_bug) => {
        "No bug premise is linked"
    };
    (ready_to_retire) => {
        "Ready to retire"
    };
    (retire_falsified) => {
        "The bug premise is false."
    };
    (retire_what_if) => {
        "What if: the bug premise is false."
    };
    (retire_retired) => {
        "The bug premise is retired."
    };
    (retire_overdue_fmt) => {
        "The review was due on {date}."
    };
    (what_if) => {
        "What if the bug is gone?"
    };
    (what_if_clear) => {
        "Clear the what-if"
    };
    (no_software) => {
        "No software patch"
    };
    (no_software_hint) => {
        "A software patch records a workaround for a bug, and when to remove it."
    };
    (findings_surfaces) => {
        "Instruction overlap and drift"
    };
    (findings_software) => {
        "Software patches ready to retire"
    };
    (findings_reviews) => {
        "Overdue reviews"
    };
    (due_fmt) => {
        "Due {date}"
    };
}
