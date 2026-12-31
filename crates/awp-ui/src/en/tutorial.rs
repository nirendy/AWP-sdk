#[macro_export]
macro_rules! tr_tutorial {
    (menu) => {
        "Interactive tutorial"
    };
    (help_hint) => {
        "Show or hide the tutorial"
    };
    (start) => {
        "Start interactive tutorial"
    };
    (restart) => {
        "Restart interactive tutorial"
    };
    (palette_hint) => {
        "Try short lessons in this window"
    };
    (restart_hint) => {
        "Clear your progress and start over"
    };
    (setting) => {
        "Tutorial"
    };
    (setting_hint) => {
        "Learn to use Studio in this window"
    };
    (setting_start) => {
        "Start tour"
    };
    (completed) => {
        "Completed"
    };
    (not_completed) => {
        "Not completed"
    };
    (click) => {
        "Where to click"
    };
    (press) => {
        "What to press"
    };
    (try_now) => {
        "Try it now"
    };
    (done) => {
        "Done"
    };
    (back) => {
        "Back"
    };
    (show) => {
        "Show me"
    };
    (show_hint) => {
        "Open this feature behind the card"
    };
    (next) => {
        "Next"
    };
    (finish) => {
        "Finish"
    };
    (close) => {
        "Close the tutorial"
    };
    (close_hint) => {
        "Close the tutorial (Esc)"
    };
    (back_to_lesson) => {
        "Back to lesson"
    };
    (lookup) => {
        "Find help"
    };
    (search_hint) => {
        "Search lessons, terms, commands or sections"
    };
    (when_empty) => {
        "When empty:"
    };
    (terms) => {
        "Terms:"
    };
    (product_terms) => {
        "Product terms"
    };
    (workspace_terms) => {
        "Workspace terms"
    };
    (lessons) => {
        "Lessons"
    };
    (commands) => {
        "Commands"
    };
    (sections) => {
        "Sections"
    };
    (no_results) => {
        "No matches"
    };
    (no_results_hint) => {
        "Try a shorter word. To find an item by name, use the command palette."
    };
    (open_palette) => {
        "Command palette"
    };
    (usage) => {
        "Usage: awp guide <default|vim> <mac|linux|windows>"
    };
    (places_title) => {
        "Explore Places"
    };
    (places_what) => {
        "Each place answers a different question about the agents in your workspace."
    };
    (places_note_1) => {
        "Delivery, Instructions and Reasons: who gets what, where it is written and why."
    };
    (places_note_2) => {
        "Projects, Findings and Changes: how work is organized, what is wrong and what you changed."
    };
    (places_click) => {
        "Find Places at the top of the left sidebar."
    };
    (places_try) => {
        "Open a different place."
    };
    (delivery_title) => {
        "What each agent gets"
    };
    (delivery_what) => {
        "Choose a profile to see which loadouts reach each harness. Compare installed copies with their sources."
    };
    (delivery_note_1) => {
        "The top bar counts tokens for Our text, On demand and Runtime."
    };
    (delivery_note_2) => {
        "Use the Harness buttons to see the same receiver in another harness."
    };
    (delivery_note_3) => {
        "Left out: not approved lists items awaiting approval."
    };
    (delivery_click) => {
        "Choose Delivery in Places, then a profile and a table row."
    };
    (delivery_try) => {
        "Select another Delivery row or switch harnesses."
    };
    (delivery_without) => {
        "There is no other row. Open another item under Delivery in the sidebar."
    };
    (details_title) => {
        "Peek and the Details pane"
    };
    (details_what) => {
        "The Details pane explains why a skill or another item reaches an agent. Peek shows the same facts beside the row."
    };
    (details_note_1) => {
        "Why it is here lists all paths to the item without double-counting its tokens."
    };
    (details_note_2) => {
        "Uses and Used by link to related items."
    };
    (details_note_3) => {
        "The pane starts closed in narrow windows. Use More actions to show or hide it."
    };
    (details_try) => {
        "Peek at a row or toggle the Details pane."
    };
    (view_note_2) => {
        "Select the whole workspace to clear the filter."
    };
    (surfaces_title) => {
        "Surfaces and overlap"
    };
    (surfaces_what) => {
        "A surface is where an agent reads instructions. Look for text that different owners define."
    };
    (surfaces_note_1) => {
        "Who is responsible maps topics to their owners."
    };
    (surfaces_note_2) => {
        "Overlap and drift compares texts side by side."
    };
    (surfaces_note_3) => {
        "Choose Keep one owner, Intended copy, Not the same or Later. The workspace file stores your choice."
    };
    (surfaces_click) => {
        "Open Instructions, then Surfaces. Choose Overview above the page."
    };
    (surfaces_try) => {
        "Select another row in the Surfaces overview."
    };
    (surfaces_without) => {
        "There is no other surface. Switch between Group and Overview."
    };
    (patches_title) => {
        "Skill and software patches"
    };
    (patches_what) => {
        "An overlay records changes to an external skill. A software patch records a workaround for a tool bug."
    };
    (patches_note_1) => {
        "External skills shows each patch on its base. Delivery marks the skill as Patched."
    };
    (patches_note_2) => {
        "Software patches shows where each patch applies, why, until when and the bug premise."
    };
    (patches_note_3) => {
        "Review a patch for removal when its premise is false or its review is due."
    };
    (patches_click) => {
        "Open Instructions, then External skills or Software patches."
    };
    (patches_try) => {
        "Open Software patches or External skills."
    };
    (policies_title) => {
        "Shared policies"
    };
    (policies_what) => {
        "A policy groups rules that receivers share through their loadouts."
    };
    (policies_note_1) => {
        "A guard checks a rule. Look for its approval status and the files it covers."
    };
    (policies_note_2) => {
        "Each test case specifies a pass or a violation. An external checker runs the tests."
    };
    (policies_click) => {
        "Open Instructions, then Policies. Select a policy."
    };
    (policies_try) => {
        "Open the Policies page or a policy."
    };
    (policies_without) => {
        "No policies to show. Select Policies in the sidebar or switch between Group and Overview."
    };
    (reasons_title) => {
        "Reasons, glossary and what-if"
    };
    (reasons_what) => {
        "Reasons groups premises, principles and decisions by approval status. A bundle lets skills share principles and outcomes."
    };
    (reasons_note_1) => {
        "Sort by Priority, Confidence or Review due to see what needs attention first."
    };
    (reasons_note_2) => {
        "Glossary groups the uses of each term. A text mention is not a dependency."
    };
    (reasons_note_3) => {
        "What if shows what no longer holds if a premise is false."
    };
    (reasons_click) => {
        "Choose Reasons in Places. Use Sort, Glossary or What if."
    };
    (reasons_try) => {
        "Change the sort order or open a reason."
    };
    (projects_title) => {
        "Projects and group pages"
    };
    (projects_what) => {
        "Projects lists each project's links, findings and changes in a sortable table."
    };
    (projects_note_1) => {
        "Use pins, collections and saved views to keep your selection."
    };
    (projects_note_2) => {
        "On the map, a solid arrow means Depends on. A dashed line shows a weaker link."
    };
    (projects_note_3) => {
        "Explore a group through Summary, Composition, Members and Detail."
    };
    (projects_click) => {
        "Choose Projects in Places, then a table row."
    };
    (projects_try) => {
        "Open a project."
    };
    (projects_without) => {
        "No projects to show. Select Projects in the sidebar or open a loadout's group page."
    };
    (tabs_title) => {
        "Tabs: compare, edit and save"
    };
    (tabs_what) => {
        "Pages open in tabs. An italic title marks a preview that the next page replaces."
    };
    (tabs_note_1) => {
        "Double-click a preview tab or edit its text to keep it open."
    };
    (tabs_note_2) => {
        "A star marks a tab with unsaved changes."
    };
    (tabs_note_3) => {
        "Use the split button to compare tabs or harnesses side by side."
    };
    (tabs_note_4) => {
        "To edit a file, choose Source or Split above the page, then click in the text and type."
    };
    (tabs_click) => {
        "Choose a tab or the split button at the right end of the tab bar."
    };
    (tabs_try) => {
        "Switch tabs or compare them side by side."
    };
    (search_title) => {
        "Find a name or search file contents"
    };
    (search_what) => {
        "Use the palette to open an item by name. Use Search in files to find a phrase across modules."
    };
    (search_note_1) => {
        "Use Match case to distinguish capitals and Path contains to filter file paths."
    };
    (search_note_2) => {
        "Open a match to go straight to its line in the file."
    };
    (search_click) => {
        "Use the search button in the title bar or choose Search in files under More actions."
    };
    (search_try) => {
        "Open the command palette or Search in files."
    };
    (workspace_title) => {
        "Workspace, findings, changes and settings"
    };
    (workspace_what) => {
        "Workspace & Sources shows the workspace file, read-only rules and output targets."
    };
    (workspace_note_1) => {
        "Findings lists problems. Changes shows edits. Publish previews token changes for each receiver."
    };
    (workspace_note_2) => {
        "Set the theme, text size and navigation keys in Settings. Reset restores a setting."
    };
    (workspace_click) => {
        "Click the workspace name at the top left or a count in the status bar."
    };
    (workspace_try) => {
        "Open Workspace & Sources, Findings, Changes or Settings."
    };
    (key_sidebar) => {
        "Sidebar"
    };
    (key_move) => {
        "Move"
    };
    (key_previous_difference) => {
        "Previous difference"
    };
    (key_difference) => {
        "Next difference"
    };
    (key_peek) => {
        "Peek"
    };
    (key_details) => {
        "Details pane"
    };
    (key_add) => {
        "Add another name"
    };
    (key_uses) => {
        "Show uses"
    };
    (key_peek_uses) => {
        "Peek at uses"
    };
    (key_compare) => {
        "Compare"
    };
    (key_previous_tab) => {
        "Previous tab"
    };
    (key_next_tab) => {
        "Next tab"
    };
    (key_reopen) => {
        "Reopen"
    };
    (key_back) => {
        "Go back"
    };
    (key_forward) => {
        "Go forward"
    };
    (key_previous_pane) => {
        "Previous pane"
    };
    (key_pane) => {
        "Next pane"
    };
    (key_previous_mode) => {
        "Previous page view"
    };
    (key_mode) => {
        "Next page view"
    };
    (key_palette) => {
        "Palette"
    };
    (key_previous_lesson) => {
        "Previous tutorial page"
    };
    (key_next_lesson) => {
        "Next tutorial page"
    };
    (key_tour) => {
        "This tutorial"
    };
    (define_workspace) => {
        "The modules and other sources that Studio loads and checks together."
    };
    (define_module) => {
        "A source unit whose name identifies the symbols it defines."
    };
    (define_profile) => {
        "Selects which harnesses receive a set of loadouts and sets a budget for permanent instructions."
    };
    (define_loadout) => {
        "A selection of skills and bundles that apply together."
    };
    (define_skill) => {
        "An instruction unit that compiles to a SKILL.md file."
    };
    (define_overlay) => {
        "Changes to an external skill that track the source version and intentional omissions."
    };
    (define_guard) => {
        "An automatic check linked to the principles it enforces or conflicts with."
    };
    (define_premise) => {
        "A claim that can be disproved. It explains why a principle applies."
    };
    (define_principle) => {
        "A rule for choosing between alternatives, based on one or more premises."
    };
    (define_outcome) => {
        "An observable result that shows whether a skill or workflow succeeded."
    };
    (define_bundle) => {
        "A named set of principles and outcomes that skills and loadouts can share."
    };
    (count_fmt) => {
        "Step {step} of {total}"
    };
    (jump_fmt) => {
        "Step {step}: {title}"
    };
    (tabs_note_5_fmt) => {
        "Use {save} for the open file, {all} for all edits and {publish} for remote files."
    };
    (workspace_note_3_fmt) => {
        "Choose the output target in {sources}, then choose {compile} under {menu}."
    };
    (patches_note_4_fmt) => {
        "To add a skill, open {menu} and choose {import}."
    };
    (view_title_fmt) => {
        "Filter with {view}"
    };
    (view_what_fmt) => {
        "Use {view} to hide unrelated work. Filter the window by project, adviser, profile, harness or loadout."
    };
    (view_click_fmt) => {
        "Click {view} in the title bar, then choose a name from the list."
    };
    (view_note_1_fmt) => {
        "{receives} shows everything that reaches the receiver. {owns} shows only what it defines."
    };
    (details_click_fmt) => {
        "Select a row in the main pane, then read Details on the right. If the pane is closed, open it from {menu}."
    };
    (lesson_link_fmt) => {
        "Lesson: {title}"
    };
    (view_try_fmt) => {
        "Choose a different name in {view}."
    };
}
