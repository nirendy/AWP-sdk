use awp_core::*;

pub(crate) fn error(span: &Span, code: DiagnosticCode) -> Diagnostic {
    Diagnostic {
        code,
        severity: DiagnosticSeverity::Error,
        span: span.clone(),
        quick_fix: None,
    }
}

pub(crate) fn warning(span: &Span, code: DiagnosticCode) -> Diagnostic {
    Diagnostic {
        severity: DiagnosticSeverity::Warning,
        ..error(span, code)
    }
}

pub(crate) fn syntax(span: &Span, detail: impl Into<String>) -> Diagnostic {
    error(
        span,
        DiagnosticCode::SyntaxError {
            detail: detail.into(),
        },
    )
}

pub fn diagnostic_message(code: &DiagnosticCode) -> String {
    use DiagnosticCode::*;
    match code {
        SyntaxError { detail } => detail.clone(),
        DuplicateSymbol { symbol } => format!("Duplicate declaration of {symbol}"),
        UnresolvedSymbol { symbol } => format!("No declaration for {symbol}"),
        WrongSymbolKind {
            symbol,
            expected,
            actual,
        } => {
            format!("{symbol} is a {actual}. Expected a {expected}.")
        }
        CycleDetected { symbols } => format!("Dependency cycle through {}", symbols.join(" → ")),
        UngroundedPrinciple { symbol } => format!("Principle {symbol} needs a premise"),
        UnspecifiedStatus { symbol } => {
            format!("{symbol} has no recognized approval status. Set status explicitly.")
        }
        UnapprovedGrounding { symbol, parents } => format!(
            "{symbol} is accepted but lacks approved support from {}",
            parents.join(", ")
        ),
        NoApprovedRules { symbol } => {
            format!("Skill {symbol} will have no rules. None of its rules are approved.")
        }
        MissingFalsifier { symbol } => format!("Specify when_false for premise {symbol}"),
        GlossaryAvoidTerm {
            avoided, preferred, ..
        } => {
            format!("Replace “{avoided}” with “{preferred}”")
        }
        MissingAttachment { path } => format!("Cannot read attachment {path}"),
        InvalidSkillKindField { kind, field } => match (kind, field.as_str()) {
            (_, "trigger" | "body") => format!("A {kind:?} skill needs a nonempty {field}"),
            (SkillKind::Workflow, "phase") | (SkillKind::Router, "route") => {
                format!("A {kind:?} skill needs at least one {field}")
            }
            _ => format!("A {kind:?} skill cannot use {field}"),
        },
        BudgetExceeded {
            profile_id,
            actual_tokens,
            limit_tokens,
        } => {
            format!(
                "{profile_id} uses {actual_tokens} always-on tokens. The limit is {limit_tokens}."
            )
        }
    }
}
