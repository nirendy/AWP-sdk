use awp_core::{AnyEntityId, FileId, PremiseId, QuickFix, Scope, Span, SymbolKind};

mod budget_view;
mod catalog_view;
mod chart;
mod command_palette;
mod decision_map;
mod decision_view;
mod editor;
mod en;
mod en_remote;
mod en_views;
mod facts;
mod glossary_map;
mod glossary_view;
mod guard_view;
mod highlight;
mod icons;
mod import_modal;
pub mod labels;
mod lineage_canvas;
mod lineage_layout;
mod lineage_scene;
mod lineage_select;
mod loadout_panel;
mod markdown;
mod overlay_records;
mod overlay_view;
mod patch_view;
mod publish;
mod remote;
mod scope_cards;
mod theme;
mod view_filter;
mod widgets;
mod workflow_rail;
mod workflow_text;
mod workflow_view;

pub use budget_view::{budget_card, budget_overview};
pub use command_palette::{
    PaletteEntry, PaletteState, command_palette_modal, document_entries, symbol_entries,
};
pub use decision_view::{DecisionFilter, DecisionState, decision_overview, decision_view};
pub use editor::{EditorOptions, EditorOutput, awp_editor, awp_editor_for, skill_preview};
pub use facts::{lazily, masonry};
pub use glossary_view::{GlossaryFilter, GlossaryState, avoid_hits, glossary_view, term_view};
pub use guard_view::{guard_overview, guard_view};
pub use highlight::{HighlightKind, highlight_kind_for_path};
pub use icons::{IconKind, icon_button, paint_icon};
pub use import_modal::{ImportAction, ImportDraft, ImportState, import_modal, import_targets};
pub use lineage_canvas::{LineageState, lineage_canvas};
pub use lineage_select::{Layers, LineageScope};
pub use loadout_panel::{LoadoutScope, loadout_panel, what_if_panel};
pub use markdown::markdown_preview;
pub use overlay_view::{
    OverlayState, OverlayTab, overlay_overview, overlay_view, patch_series_view,
};
pub use publish::{PublishAction, PublishModalState, diff_viewer, publish_modal};
pub use remote::{lock_badge, remote_status_pill, scope_badge};
pub use scope_cards::{AdviserGroup, adviser_card, document_preview, project_card};
pub use theme::{
    SyntaxPalette, Theme, ThemeKind, apply_theme, configure_fonts, cr, lerp_color, lighten,
    paint_backdrop, theme_for, vgradient, with_alpha,
};
pub use view_filter::ViewFilter;
pub use widgets::{
    NavItem, badge, card, diagnostic_row, empty_state, pill_button, rating_card, search_field,
    section_header, severity_color, sidebar_nav_row, symbol_hint, symbol_row, token_meter,
    token_stack,
};
pub use workflow_rail::skill_rail;
pub use workflow_view::{WorkflowState, workflow_overview, workflow_view};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiEvent {
    Select(AnyEntityId),
    Reveal(Span),
    OpenDocument(FileId),
    Falsify(Option<PremiseId>),
    ApplyQuickFix(QuickFix),
    Explore { scope: Scope, kind: SymbolKind },
    BeginImport,
}

#[cfg(test)]
mod tests;
