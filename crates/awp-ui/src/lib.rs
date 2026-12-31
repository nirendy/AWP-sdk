use awp_core::{
    AnyEntityId, DeliveryReceiver, FileId, NavigationTarget, OverlapRuling, PremiseId, QuickFix,
    Scope, Span, SurfaceFinding, SymbolKind,
};

mod base_view;
mod budget_view;
mod catalog_view;
mod chart;
mod command_palette;
mod cursor;
mod decision_map;
mod decision_view;
mod delivery_rows;
mod delivery_view;
mod delivery_why;
mod diff_rows;
mod editor;
mod en;
mod en_delivery;
mod en_relations;
mod en_remote;
mod en_studio;
mod en_views;
mod facts;
mod glossary_map;
mod glossary_view;
mod group_page;
mod grouping;
mod guard_view;
mod guide_copy;
mod guide_lookup;
mod guide_terms;
mod highlight;
mod icons;
mod import_modal;
pub mod labels;
mod lineage_canvas;
mod lineage_layout;
mod lineage_scene;
mod lineage_select;
mod loadout_panel;
mod lookup;
mod manifest_views;
mod markdown;
mod overlay_records;
mod overlay_view;
mod overviews;
mod page_views;
mod patch_view;
mod policies_view;
mod project_map;
mod projects_table;
mod publish;
mod publish_impact;
mod reasons_view;
mod record;
mod relations_view;
mod remote;
mod responsibility;
mod scope_cards;
mod search_view;
mod settings_view;
mod software_view;
mod sources_view;
mod standing;
mod studio_parts;
mod surface_compare;
mod surfaces_view;
mod tab_strip;
mod theme;
mod tiles;
mod tree_row;
mod tutorial_steps;
mod tutorial_view;
mod view_filter;
mod widgets;
mod workflow_choice;
mod workflow_overview;
mod workflow_rail;
mod workflow_text;
mod workflow_view;

pub use awp_spotlight::Site;
pub use base_view::{BaseMode, BaseState, UpstreamBases};
pub use budget_view::{budget_card, budget_overview};
pub use command_palette::{
    PaletteEntry, PaletteState, command_palette_modal, document_entries, symbol_entries,
};
pub use cursor::{Cursor, NavKey, PageOutput, Step, Stop, claim_pane};
pub use decision_view::{DecisionFilter, DecisionState, decision_overview, decision_view};
pub use delivery_rows::{DeliveryState, part_name, place_name, receiver_icon, receiver_name};
pub use delivery_view::{DeliveryOutput, DeliveryPage, delivery_view};
pub use delivery_why::{
    WhyHere, entity_facts, harness_card, harness_overview, open_source_button, why_here,
};
pub use editor::{EditorOptions, EditorOutput, awp_editor, awp_editor_for, skill_preview};
pub use facts::{lazily, masonry};
pub use glossary_view::{GlossaryFilter, GlossaryState, avoid_hits, glossary_view, term_view};
pub use group_page::{GroupData, GroupPage, GroupRow, GroupState, group_page};
pub use guard_view::{guard_overview, guard_view};
pub use guide_copy::Locale;
pub use guide_lookup::HelpEntry;
pub use guide_terms::Concept;
pub use highlight::{HighlightKind, highlight_kind_for_path};
pub use icons::{IconKind, icon_button, paint_icon};
pub use import_modal::{ImportAction, ImportDraft, ImportState, import_modal, import_targets};
pub use lineage_canvas::{LineageState, lineage_canvas};
pub use lineage_select::{Layers, LineageScope};
pub use loadout_panel::{LoadoutScope, loadout_panel, what_if_panel};
pub use markdown::markdown_preview;
pub use overlay_records::patch_series_title;
pub use overlay_view::{
    GroupBy, OverlayState, OverlayTab, overlay_overview, overlay_view, patch_series_view,
};
pub use overviews::{
    OverviewState, adviser_overview, global_overview, loadout_overview, project_overview,
    skills_overview, workflows_in,
};
pub use page_views::{document_page, skill_page};
pub use policies_view::{policy_card, policy_links, policy_overview};
pub use project_map::{LinkKind, ProjectLink};
pub use projects_table::{Organize, Personal, ProjectRow, ProjectsPage, ProjectsState};
pub use publish::{PublishAction, PublishModalState, diff_viewer, publish_modal};
pub use publish_impact::{Impact, TokenImpact};
pub use reasons_view::{ReasonSort, ReasonsState, reason_modes, reasons_overview};
pub use relations_view::{RelationLine, RelationLink, relation_lines, relation_list};
pub use remote::{lock_badge, remote_status_pill, scope_badge};
pub use scope_cards::{AdviserGroup, adviser_card, project_card};
pub use search_view::{Found, FoundFile, FoundLine, SearchPage, SearchState, search_view};
pub use settings_view::{
    OutputChoice, Setting, SettingsAction, SettingsPage, TEXT_SIZES, ValueSource, settings_view,
};
pub use software_view::{Retiring, retirement_reason, software_patch_card, software_patches_view};
pub use sources_view::{
    SkippedRow, SourceRow, SourcesAction, SourcesData, SourcesPage, sources_view,
};
pub use standing::Standing;
pub use surface_compare::{is_about, is_rulable};
pub use surfaces_view::{
    Surfaces, SurfacesPage, SurfacesState, finding_name, surface_facts, surface_source,
    surfaces_view,
};
pub use tab_strip::{TabAction, TabLabel, tab_strip};
pub use theme::{
    SyntaxPalette, Theme, ThemeKind, apply_theme, configure_fonts, cr, lerp_color, lighten,
    paint_backdrop, theme_for, vgradient, with_alpha,
};
pub use tree_row::{
    TREE_ROW, TreeItem, TreeResponse, chrome_button, paint_focus, status_item, tree_row,
};
pub use tutorial_steps::{Anchor, Keys, Lesson, TutorialAnchors, TutorialStep};
pub use tutorial_view::{TutorialAction, TutorialPage, cap_text, tutorial_card_id, tutorial_view};
pub use view_filter::ViewFilter;
pub use widgets::{
    NavItem, badge, card, diagnostic_row, empty_state, pill_button, rating_card, search_field,
    section_header, severity_color, sidebar_nav_row, symbol_hint, symbol_row, token_meter,
    token_stack,
};
pub use workflow_overview::{workflow_catalog, workflow_overview};
pub use workflow_rail::skill_rail;
pub use workflow_view::{WorkflowState, workflow_view};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiEvent {
    Select(AnyEntityId),
    Reveal(Span),
    OpenDocument(FileId),
    OpenScope(Scope),
    Falsify(Option<PremiseId>),
    ApplyQuickFix(QuickFix),
    Explore {
        scope: Scope,
        kind: SymbolKind,
    },
    BeginImport,
    OpenSource {
        id: String,
        span: Span,
    },
    OpenHarness(String),
    UseHarness(Option<String>),
    OpenDelivery {
        receiver: DeliveryReceiver,
        harness: Option<String>,
        item: String,
    },
    OpenFinding(SurfaceFinding),
    Rule(OverlapRuling),
    Open(NavigationTarget),
    Organize(Organize),
}

#[cfg(test)]
mod tests;
