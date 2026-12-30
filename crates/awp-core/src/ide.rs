use crate::{AnyEntityId, FileId, ModuleId, Scope, Span, SymbolKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolInfo {
    pub id: AnyEntityId,
    pub symbol: String,
    pub module: ModuleId,
    pub kind: SymbolKind,
    #[serde(default)]
    pub scope: Scope,
    #[serde(default)]
    pub display_name: Option<String>,
    pub summary: String,
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolReference {
    pub symbol_id: AnyEntityId,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenameEdit {
    pub file: FileId,
    pub span: Span,
    pub new_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompletionCandidate {
    pub label: String,
    pub kind: SymbolKind,
    pub detail: String,
    pub insert_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoverInfo {
    pub id: AnyEntityId,
    pub symbol: String,
    pub kind: SymbolKind,
    pub summary: String,
    pub details: Vec<(String, String)>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceStats {
    pub file_count: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub total_trigger_tokens: usize,
    pub total_body_tokens: usize,
}

impl SymbolInfo {
    pub fn label(&self) -> &str {
        self.display_name.as_deref().unwrap_or(&self.symbol)
    }
}
