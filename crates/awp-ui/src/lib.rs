use awp_core::{AnyEntityId, PremiseId, QuickFix, Span};

mod command_palette;
mod editor;
mod en;
mod highlight;
mod icons;
pub mod labels;
mod lineage_canvas;
mod lineage_layout;
mod loadout_panel;
mod markdown;
mod theme;
mod widgets;
mod workflow_rail;

pub use command_palette::{PaletteEntry, PaletteState, command_palette_modal, symbol_entries};
pub use editor::{EditorOutput, awp_editor, skill_preview};
pub use icons::{IconKind, icon_button, paint_icon};
pub use lineage_canvas::{LineageState, lineage_canvas};
pub use lineage_layout::LineageScope;
pub use loadout_panel::{LoadoutScope, loadout_panel, what_if_panel};
pub use markdown::markdown_preview;
pub use theme::{
    SyntaxPalette, Theme, ThemeKind, apply_theme, configure_fonts, cr, lerp_color, lighten,
    paint_backdrop, theme_for, vgradient, with_alpha,
};
pub use widgets::{
    NavItem, badge, card, diagnostic_row, empty_state, pill_button, rating_card, section_header,
    severity_color, sidebar_nav_row, symbol_row, token_meter, token_stack,
};
pub use workflow_rail::{RailScope, workflow_rail};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiEvent {
    Select(AnyEntityId),
    Reveal(Span),
    Falsify(Option<PremiseId>),
    ApplyQuickFix(QuickFix),
}

#[cfg(test)]
mod tests;
