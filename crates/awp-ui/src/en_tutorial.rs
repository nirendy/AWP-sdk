#[macro_export]
macro_rules! tr_tutorial {
    (menu) => {
        "Interactive tutorial"
    };
    (help_hint) => {
        "Interactive tutorial (F1)"
    };
    (start) => {
        "Start interactive tutorial"
    };
    (restart) => {
        "Restart interactive tutorial"
    };
    (palette_hint) => {
        "12 short steps in this window"
    };
    (restart_hint) => {
        "From step 1, with no step marked as done"
    };
    (setting) => {
        "Tutorial"
    };
    (setting_hint) => {
        "A guided tour of every feature, in this window"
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
    (count_fmt) => {
        "Step {step} of {total}"
    };
    (jump_fmt) => {
        "Step {step}: {title}"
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
        "Opens this feature in the window behind this card"
    };
    (next) => {
        "Next"
    };
    (finish) => {
        "Finish"
    };
    (close) => {
        "Close the tutorial (Esc)"
    };
    (places_title) => {
        "The six places"
    };
    (places_what) => {
        "Every page belongs to one of six places. Each place answers one question about your agents."
    };
    (places_note_1) => {
        "Delivery, Instructions and Reasons: who gets what, where it is written, and why it exists."
    };
    (places_note_2) => {
        "Projects, Findings and Changes: how work is organized, what is wrong, and what you changed."
    };
    (places_click) => {
        "The Places list at the top of the left sidebar."
    };
    (places_try) => {
        "Open a different place with a click or with its number key."
    };
    (delivery_title) => {
        "What each agent gets"
    };
    (delivery_what) => {
        "Delivery lists every item that reaches one receiver, and whether the installed copy matches its source."
    };
    (delivery_note_1) => {
        "The strip on top counts our text, on-demand text and runtime tokens."
    };
    (delivery_note_2) => {
        "The Harness buttons show the same receiver in another harness."
    };
    (delivery_note_3) => {
        "Left out: not approved lists items that wait for approval."
    };
    (delivery_click) => {
        "Delivery in Places, then a profile, then a row of the table."
    };
    (delivery_try) => {
        "Move to another row of the Delivery table, or choose another harness."
    };
    (delivery_without) => {
        "There are fewer than two rows to show. Open another item in the Delivery part of the sidebar."
    };
    (details_title) => {
        "Peek and the Details pane"
    };
    (details_what) => {
        "The Details pane explains the selected row. Peek shows the same facts beside the row."
    };
    (details_note_1) => {
        "Why it is here lists each path that includes the item, and counts its tokens once."
    };
    (details_note_2) => {
        "Uses and Used by link to the related items."
    };
    (details_note_3) => {
        "If the window is narrow, the pane is closed. The menu with three dots shows or hides it."
    };
    (details_click) => {
        "A row in the main pane. Then read the Details pane on the right."
    };
    (details_try) => {
        "Peek at a row, or show or hide the Details pane."
    };
    (view_title) => {
        "Filter with View as"
    };
    (view_what) => {
        "View as limits the whole window to one project, adviser, profile, harness or loadout."
    };
    (view_note_1) => {
        "Receives shows all that reaches the receiver. Owns shows only what it defines."
    };
    (view_note_2) => {
        "Whole workspace removes the filter."
    };
    (view_click) => {
        "The View as button in the title bar. Then choose a name in the list."
    };
    (view_try) => {
        "Choose one name in View as."
    };
    (surfaces_title) => {
        "Surfaces and overlap"
    };
    (surfaces_what) => {
        "A surface is one place where an agent reads instructions. This page finds text that two owners define."
    };
    (surfaces_note_1) => {
        "Who is responsible shows the owners of each topic in a matrix."
    };
    (surfaces_note_2) => {
        "Overlap and drift compares two texts side by side."
    };
    (surfaces_note_3) => {
        "Four buttons settle an overlap: Keep one owner, Intended copy, Not the same and Later. The workspace file keeps your answer."
    };
    (surfaces_click) => {
        "Instructions, then Surfaces, then the Overview button above the page."
    };
    (surfaces_try) => {
        "Select another row on the Surfaces overview."
    };
    (surfaces_without) => {
        "There are fewer than two surfaces to show. Change between Group and Overview above the page."
    };
    (patches_title) => {
        "Two types of patch"
    };
    (patches_what) => {
        "A skill patch changes the text of an external skill. A software patch records a workaround for a bug in a tool."
    };
    (patches_note_1) => {
        "External skills shows each skill patch on its base. Delivery marks the skill as Patched."
    };
    (patches_note_2) => {
        "Software patches gives the scope, why, until when and the bug premise."
    };
    (patches_note_3) => {
        "A patch is ready to retire when its bug premise is false or its review is due."
    };
    (patches_note_4) => {
        "To add an external skill, choose Import external skill in the menu with three dots."
    };
    (patches_click) => {
        "Instructions, then External skills or Software patches."
    };
    (patches_try) => {
        "Open Software patches or External skills."
    };
    (policies_title) => {
        "Shared policies"
    };
    (policies_what) => {
        "A policy is a set of rules that many receivers share through their loadouts."
    };
    (policies_note_1) => {
        "Each rule shows its enforcement, its approval and the files it applies to."
    };
    (policies_note_2) => {
        "Expected outcomes are test cases. An external native checker runs them, not this app."
    };
    (policies_click) => {
        "Instructions, then Policies, then a policy."
    };
    (policies_try) => {
        "Open the Policies page or a policy."
    };
    (policies_without) => {
        "There are no policies to show. Select Policies in the sidebar, or change between Group and Overview."
    };
    (reasons_title) => {
        "Reasons, glossary and what-if"
    };
    (reasons_what) => {
        "Reasons holds the premises, principles and decisions behind the instructions, grouped by approval."
    };
    (reasons_note_1) => {
        "Sort by Priority, Confidence or Review due to see what needs you first."
    };
    (reasons_note_2) => {
        "Glossary puts the uses of a term in four groups. A text mention is not a dependency."
    };
    (reasons_note_3) => {
        "What if shows what falls when a premise is false."
    };
    (reasons_click) => {
        "Reasons in Places. Then use the Sort buttons, Glossary or What if."
    };
    (reasons_try) => {
        "Change the sort, or open a reason."
    };
    (projects_title) => {
        "Projects and group pages"
    };
    (projects_what) => {
        "Projects shows each project with its links, findings and changes in a table that you can sort."
    };
    (projects_note_1) => {
        "Pins, collections and saved views keep your own selection."
    };
    (projects_note_2) => {
        "In the dependency map, a solid arrow means Depends on. A dashed line is a weaker link."
    };
    (projects_note_3) => {
        "Every group page has four levels: Summary, Composition, Members and Detail."
    };
    (projects_click) => {
        "Projects in Places, then a row of the table."
    };
    (projects_try) => {
        "Open a project."
    };
    (projects_without) => {
        "There are no projects to show. Select Projects in the sidebar, or open the group page of a loadout."
    };
    (tabs_title) => {
        "Tabs, compare, edit and save"
    };
    (tabs_what) => {
        "Pages open in tabs. An italic title is a preview tab, which the next page replaces."
    };
    (tabs_note_1) => {
        "Double-click a tab, press Enter or edit the text to keep it open."
    };
    (tabs_note_2) => {
        "A star marks a tab with unsaved changes."
    };
    (tabs_note_3) => {
        "The split button shows two tabs, or two harnesses, side by side."
    };
    (tabs_note_4) => {
        "To edit a file, open Source or Split above the page. Then click in the text and type."
    };
    (tabs_note_5) => {
        "Save writes the open file. Save all writes every changed file. Publish replaces Save for a remote file."
    };
    (tabs_click) => {
        "A tab in the strip, or the split button at its right end."
    };
    (tabs_try) => {
        "Change to another tab, or compare two tabs."
    };
    (search_title) => {
        "Jump to a name or search all text"
    };
    (search_what) => {
        "The command palette opens any item, page or command by name. Search in files looks inside every file."
    };
    (search_note_1) => {
        "Search in files can match case and keep only paths that contain a word."
    };
    (search_note_2) => {
        "Enter opens the file at the matching line."
    };
    (search_click) => {
        "The search button in the title bar. Search in files is in the menu with three dots."
    };
    (search_try) => {
        "Open the command palette, or search in files and open a match."
    };
    (workspace_title) => {
        "Workspace, findings, changes and settings"
    };
    (workspace_what) => {
        "The workspace name opens Workspace & Sources: the workspace file, read-only rules and output targets."
    };
    (workspace_note_1) => {
        "Findings lists what is wrong. Changes holds your edits, and Publish first shows the token effect on each receiver."
    };
    (workspace_note_2) => {
        "Settings has the theme, the text size, the H J K L keys and a Reset for each value."
    };
    (workspace_note_3) => {
        "To compile, choose Compile in the menu with three dots. Choose the output target in Workspace & Sources."
    };
    (workspace_click) => {
        "The workspace name at the top left, or the counts in the status bar below."
    };
    (workspace_try) => {
        "Open Workspace & Sources, Findings, Changes or Settings."
    };
    (key_places) => {
        "Open a place"
    };
    (key_sidebar) => {
        "Sidebar"
    };
    (key_move) => {
        "Move"
    };
    (key_move_sidebar) => {
        "Move in the sidebar"
    };
    (key_difference) => {
        "Next difference"
    };
    (key_peek) => {
        "Peek"
    };
    (key_source) => {
        "Open source"
    };
    (key_details) => {
        "Details pane"
    };
    (key_view) => {
        "View as"
    };
    (key_add) => {
        "Add a second name"
    };
    (key_instructions) => {
        "Instructions"
    };
    (key_open) => {
        "Open"
    };
    (key_open_row) => {
        "Open the sidebar row"
    };
    (key_reasons) => {
        "Reasons"
    };
    (key_uses) => {
        "Show uses"
    };
    (key_peek_uses) => {
        "Peek at uses"
    };
    (key_projects) => {
        "Projects"
    };
    (key_compare) => {
        "Compare"
    };
    (key_next_tab) => {
        "Next tab"
    };
    (key_close_tab) => {
        "Close"
    };
    (key_reopen) => {
        "Reopen"
    };
    (key_travel) => {
        "Back and forward"
    };
    (key_pane) => {
        "Next pane"
    };
    (key_mode) => {
        "Next view of the page"
    };
    (key_save) => {
        "Save"
    };
    (key_save_all) => {
        "Save all"
    };
    (key_palette) => {
        "Palette"
    };
    (key_search) => {
        "Search in files"
    };
    (key_findings) => {
        "Findings"
    };
    (key_changes) => {
        "Changes"
    };
    (key_settings) => {
        "Settings"
    };
    (key_tour) => {
        "This tutorial"
    };
}
