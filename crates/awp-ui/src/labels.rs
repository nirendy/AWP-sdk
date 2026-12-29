use crate::tr;
use awp_core::{
    DiagnosticCode, DiagnosticSeverity, EvidenceKind, GuardMode, ImpactSeverity, OverlayMode,
    PrincipleCoverage, QuickFixKind, RatingGrade, RatingReason, RouteAction, SkillKind, SymbolKind,
};

pub fn symbol_kind(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Module => tr!(kind_module),
        SymbolKind::Premise => tr!(kind_premise),
        SymbolKind::Principle => tr!(kind_principle),
        SymbolKind::Outcome => tr!(kind_outcome),
        SymbolKind::Bundle => tr!(kind_bundle),
        SymbolKind::Term => tr!(kind_term),
        SymbolKind::Guard => tr!(kind_guard),
        SymbolKind::Skill => tr!(kind_skill),
        SymbolKind::Workflow => tr!(kind_workflow),
        SymbolKind::Loadout => tr!(kind_loadout),
        SymbolKind::Profile => tr!(kind_profile),
        SymbolKind::Overlay => tr!(kind_overlay),
    }
}

pub fn skill_kind(kind: SkillKind) -> &'static str {
    match kind {
        SkillKind::Rule => tr!(skill_rule),
        SkillKind::Workflow => tr!(skill_workflow),
        SkillKind::Prompt => tr!(skill_prompt),
        SkillKind::Router => tr!(skill_router),
        SkillKind::Reference => tr!(skill_reference),
        SkillKind::Template => tr!(skill_template),
    }
}

pub fn route_action(action: RouteAction) -> &'static str {
    match action {
        RouteAction::Invoke => tr!(route_invoke),
        RouteAction::Consult => tr!(route_consult),
        RouteAction::TellUser => tr!(route_tell_user),
    }
}

pub fn severity(severity: DiagnosticSeverity) -> &'static str {
    match severity {
        DiagnosticSeverity::Error => tr!(severity_error),
        DiagnosticSeverity::Warning => tr!(severity_warning),
        DiagnosticSeverity::Info => tr!(severity_info),
    }
}

pub fn impact(severity: ImpactSeverity) -> &'static str {
    match severity {
        ImpactSeverity::Falls => tr!(falls),
        ImpactSeverity::Weakened => tr!(weakened),
    }
}

pub fn coverage(coverage: PrincipleCoverage) -> &'static str {
    match coverage {
        PrincipleCoverage::Bundle => tr!(coverage_bundle),
        PrincipleCoverage::Direct => tr!(coverage_direct),
        PrincipleCoverage::Excluded => tr!(coverage_excluded),
        PrincipleCoverage::None => tr!(coverage_none),
    }
}

pub fn evidence(kind: EvidenceKind) -> &'static str {
    match kind {
        EvidenceKind::CommandOutput => tr!(evidence_command_output),
        EvidenceKind::Artifact => tr!(evidence_artifact),
        EvidenceKind::Diff => tr!(evidence_diff),
        EvidenceKind::Verdict => tr!(evidence_verdict),
        EvidenceKind::Measurement => tr!(evidence_measurement),
    }
}

pub fn guard_mode(mode: GuardMode) -> &'static str {
    match mode {
        GuardMode::Block => tr!(guard_block),
        GuardMode::Warn => tr!(guard_warn),
        GuardMode::Audit => tr!(guard_audit),
    }
}

pub fn overlay_mode(mode: OverlayMode) -> &'static str {
    match mode {
        OverlayMode::AsIs => tr!(overlay_as_is),
        OverlayMode::Patched => tr!(overlay_patched),
        OverlayMode::TenetOverlay => tr!(overlay_tenet),
    }
}

pub fn grade(grade: RatingGrade) -> &'static str {
    match grade {
        RatingGrade::A => tr!(grade_a),
        RatingGrade::B => tr!(grade_b),
        RatingGrade::C => tr!(grade_c),
        RatingGrade::D => tr!(grade_d),
    }
}

pub fn quick_fix(kind: &QuickFixKind) -> String {
    match kind {
        QuickFixKind::ReplaceAvoidTerm { preferred } => {
            format!(tr!(fix_replace_term_fmt), preferred = preferred)
        }
        QuickFixKind::AddFalsifier => tr!(fix_add_falsifier).into(),
        QuickFixKind::Generic => tr!(apply_fix).into(),
    }
}

pub fn diagnostic_message(code: &DiagnosticCode) -> String {
    match code {
        DiagnosticCode::SyntaxError { detail } => format!(tr!(diag_syntax_fmt), detail = detail),
        DiagnosticCode::DuplicateSymbol { symbol } => {
            format!(tr!(diag_duplicate_fmt), symbol = symbol)
        }
        DiagnosticCode::UnresolvedSymbol { symbol } => {
            format!(tr!(diag_unresolved_fmt), symbol = symbol)
        }
        DiagnosticCode::WrongSymbolKind {
            symbol,
            expected,
            actual,
        } => format!(
            tr!(diag_wrong_kind_fmt),
            symbol = symbol,
            expected = expected,
            actual = actual
        ),
        DiagnosticCode::CycleDetected { symbols } => {
            format!(tr!(diag_cycle_fmt), symbols = symbols.join(" -> "))
        }
        DiagnosticCode::UngroundedPrinciple { symbol } => {
            format!(tr!(diag_ungrounded_fmt), symbol = symbol)
        }
        DiagnosticCode::MissingFalsifier { symbol } => {
            format!(tr!(diag_missing_falsifier_fmt), symbol = symbol)
        }
        DiagnosticCode::GlossaryAvoidTerm { avoided, preferred } => format!(
            tr!(diag_avoid_term_fmt),
            preferred = preferred,
            avoided = avoided
        ),
        DiagnosticCode::MissingAttachment { path } => {
            format!(tr!(diag_missing_attachment_fmt), path = path)
        }
        DiagnosticCode::InvalidSkillKindField { kind, field } => format!(
            tr!(diag_invalid_field_fmt),
            kind = skill_kind(*kind).to_lowercase(),
            field = field
        ),
        DiagnosticCode::BudgetExceeded {
            profile_id,
            actual_tokens,
            limit_tokens,
        } => format!(
            tr!(diag_budget_fmt),
            profile = profile_id,
            actual = actual_tokens,
            limit = limit_tokens
        ),
    }
}

pub fn rating_reason(reason: &RatingReason) -> String {
    match reason {
        RatingReason::ConcisePrompt => tr!(reason_concise_prompt).into(),
        RatingReason::HasClearTrigger => tr!(reason_clear_trigger).into(),
        RatingReason::MissingTrigger => tr!(reason_missing_trigger).into(),
        RatingReason::GroundedPrinciples { count } => {
            format!(tr!(reason_grounded_fmt), count = count)
        }
        RatingReason::UngroundedPrincipleCount { count } => {
            format!(tr!(reason_ungrounded_fmt), count = count)
        }
        RatingReason::HasOutcomeGates { count } => format!(tr!(reason_outcomes_fmt), count = count),
        RatingReason::MissingOutcomeGates => tr!(reason_missing_outcomes).into(),
        RatingReason::OrderedPhases { count } => format!(tr!(reason_phases_fmt), count = count),
        RatingReason::PhasesWithExitGates { covered, total } => {
            format!(tr!(reason_exit_gates_fmt), covered = covered, total = total)
        }
        RatingReason::MissingPhases => tr!(no_phases).into(),
        RatingReason::TypedRoutes { count } => format!(tr!(reason_routes_fmt), count = count),
        RatingReason::MissingRoutes => tr!(no_routes).into(),
        RatingReason::VerifiedAttachments { verified, total } => format!(
            tr!(reason_attachments_fmt),
            verified = verified,
            total = total
        ),
        RatingReason::MissingAttachments { count } => {
            format!(tr!(reason_missing_attachments_fmt), count = count)
        }
        RatingReason::HasVerbatimBody => tr!(reason_verbatim_body).into(),
        RatingReason::MissingVerbatimBody => tr!(reason_missing_body).into(),
        RatingReason::ExcessiveCeremony => tr!(reason_ceremony).into(),
        RatingReason::HighBodyTokens { tokens } => {
            format!(tr!(reason_high_body_fmt), tokens = tokens)
        }
    }
}
