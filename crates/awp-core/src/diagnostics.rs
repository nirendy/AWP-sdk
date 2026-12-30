use crate::{ProfileId, SkillKind, Span, SymbolKind, TermId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub severity: DiagnosticSeverity,
    pub span: Span,
    pub quick_fix: Option<QuickFix>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticCode {
    SyntaxError {
        detail: String,
    },
    DuplicateSymbol {
        symbol: String,
    },
    UnresolvedSymbol {
        symbol: String,
    },
    WrongSymbolKind {
        symbol: String,
        expected: SymbolKind,
        actual: SymbolKind,
    },
    CycleDetected {
        symbols: Vec<String>,
    },
    UngroundedPrinciple {
        symbol: String,
    },
    UnspecifiedStatus {
        symbol: String,
    },
    UnapprovedGrounding {
        symbol: String,
        parents: Vec<String>,
    },
    NoApprovedRules {
        symbol: String,
    },
    MissingFalsifier {
        symbol: String,
    },
    GlossaryAvoidTerm {
        term_id: TermId,
        avoided: String,
        preferred: String,
    },
    MissingAttachment {
        path: String,
    },
    InvalidSkillKindField {
        kind: SkillKind,
        field: String,
    },
    BudgetExceeded {
        profile_id: ProfileId,
        actual_tokens: usize,
        limit_tokens: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickFix {
    pub span: Span,
    pub replacement: String,
    pub kind: QuickFixKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuickFixKind {
    ReplaceAvoidTerm { preferred: String },
    AddFalsifier,
    Generic,
}
