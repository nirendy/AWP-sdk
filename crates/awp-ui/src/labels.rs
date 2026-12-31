use crate::lineage_select::LaneKey;
use crate::view_filter::slug;
use crate::{tr, tr_delivery, tr_relations, tr_remote, tr_views};
use awp_core::{
    AddOnKind, ApprovalGroup, DecisionStatus, Diagnostic, DiagnosticCode, DiagnosticSeverity,
    DocumentKind, EvidenceKind, GuardMode, ImpactSeverity, LoadTrigger, OverlapDecision,
    OverlayMode, PremiseStatus, PrincipleCoverage, PublishBlockReason, PublishMode, PublishWarning,
    QuickFixKind, RatingGrade, RatingReason, RelationKind, RemoteKind, RouteAction, Scope,
    SkillKind, SurfaceFindingKind, SurfaceOrigin, SymbolKind, SyncState, WorkspaceSnapshot,
};

pub fn symbol_kind(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Vision => tr_views!(kind_vision),
        SymbolKind::Decision => tr_views!(kind_decision),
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
        SymbolKind::Project => tr!(kind_project),
        SymbolKind::Policy => tr_relations!(policy),
        SymbolKind::SoftwarePatch => tr_relations!(software_patch),
        SymbolKind::Adviser => tr!(kind_adviser),
    }
}

pub fn symbol_kinds(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Vision => tr_views!(visions),
        SymbolKind::Decision => tr_views!(decisions),
        SymbolKind::Module => tr_views!(modules),
        SymbolKind::Premise => tr!(premises),
        SymbolKind::Principle => tr!(principles),
        SymbolKind::Outcome => tr!(outcomes),
        SymbolKind::Bundle => tr!(bundles),
        SymbolKind::Term => tr!(glossary),
        SymbolKind::Guard => tr!(guards),
        SymbolKind::Skill => tr!(skills),
        SymbolKind::Workflow => tr!(workflows),
        SymbolKind::Loadout => tr!(loadouts),
        SymbolKind::Profile => tr!(profiles),
        SymbolKind::Overlay => tr!(overlays),
        SymbolKind::Project => tr_remote!(scope_projects),
        SymbolKind::Policy => tr_relations!(policies),
        SymbolKind::SoftwarePatch => tr_relations!(software_patches),
        SymbolKind::Adviser => tr_remote!(scope_advisers),
    }
}

pub fn tenet_status(status: PremiseStatus) -> &'static str {
    match status {
        PremiseStatus::Accepted => tr_views!(status_accepted),
        PremiseStatus::Experimental => tr_views!(status_experimental),
        PremiseStatus::Unspecified => tr_views!(status_unspecified),
        PremiseStatus::Proposed => tr_views!(status_proposed),
        PremiseStatus::Superseded => tr_views!(status_superseded),
        PremiseStatus::Falsified => tr_relations!(status_falsified),
        PremiseStatus::Deprecated => tr_views!(status_deprecated),
    }
}

pub fn decision_status(status: DecisionStatus) -> &'static str {
    match status {
        DecisionStatus::Unspecified => tr_views!(status_unspecified),
        DecisionStatus::Experimental => tr_views!(status_experimental),
        DecisionStatus::Accepted => tr_views!(status_accepted),
        DecisionStatus::Proposed => tr_views!(status_proposed),
        DecisionStatus::Deprecated => tr_views!(status_deprecated),
        DecisionStatus::Superseded => tr_views!(status_superseded),
    }
}

pub fn add_on_kind(kind: AddOnKind) -> &'static str {
    match kind {
        AddOnKind::Skill => tr!(skills),
        AddOnKind::Hook => tr_views!(hooks),
        AddOnKind::Instruction => tr_views!(instructions),
        AddOnKind::Mcp => tr_views!(mcp_servers),
        AddOnKind::Subagent => tr_views!(subagents),
        AddOnKind::Patch => tr_views!(patches),
    }
}

pub(crate) fn tenet_rank(
    status: PremiseStatus,
    (priority, confidence): (Option<u8>, Option<u8>),
) -> Option<String> {
    let mut parts = Vec::new();
    if status != PremiseStatus::Accepted {
        parts.push(tenet_status(status).to_owned());
    }
    parts.extend(priority.map(|value| format!(tr_views!(priority_fmt), value = value)));
    parts.extend(confidence.map(|value| format!(tr_views!(confidence_fmt), value = value)));
    (!parts.is_empty()).then(|| parts.join(" · "))
}

pub(crate) fn lane((owner, module): &LaneKey, snapshot: &WorkspaceSnapshot) -> String {
    let mut parts = vec![scope(owner, Some(snapshot))];
    parts.extend(module.as_ref().map(ToString::to_string));
    parts.join(" · ")
}

pub fn document_kind(kind: DocumentKind) -> &'static str {
    match kind {
        DocumentKind::StandingRule => tr_remote!(document_standing),
        DocumentKind::WorkflowDoc => tr_remote!(document_workflow),
        DocumentKind::Rubric => tr_remote!(document_rubric),
        DocumentKind::Soul => tr_remote!(document_soul),
        DocumentKind::SkillMarkdown => tr_remote!(document_skill),
        DocumentKind::PatchSeries => tr_remote!(document_patches),
        DocumentKind::Budget => tr_remote!(document_budget),
        DocumentKind::WorkflowGraphSource => tr_views!(document_graph),
        DocumentKind::PatchDiff => tr_views!(document_patch),
        DocumentKind::PatchReadme => tr_views!(document_rationale),
        DocumentKind::Decision => tr_views!(kind_decision),
        DocumentKind::DecisionSpec => tr_views!(document_decision_spec),
        DocumentKind::ProjectSpec => tr_views!(document_spec),
        DocumentKind::ProjectEntity => tr!(kind_project),
        DocumentKind::Overview => tr_views!(document_overview),
        DocumentKind::Verification => tr_views!(document_checks),
        DocumentKind::RetiredSkills => tr_views!(document_retired),
        DocumentKind::AddOnContract => tr_views!(document_contract),
        DocumentKind::AddOnInteractions => tr_views!(document_interactions),
        DocumentKind::SkillCoverage => tr_views!(document_coverage),
        DocumentKind::CatalogManifest => tr_remote!(document_catalog),
    }
}

pub fn remote_kind(kind: RemoteKind) -> &'static str {
    match kind {
        RemoteKind::Local => tr_remote!(remote_local),
        RemoteKind::SilverBullet => tr_remote!(remote_silverbullet),
        RemoteKind::GitRepo => tr_remote!(remote_git),
    }
}

pub fn sync_state(state: &SyncState) -> &'static str {
    match state {
        SyncState::Idle => tr_remote!(state_idle),
        SyncState::Syncing => tr_remote!(state_syncing),
        SyncState::Connected => tr_remote!(state_connected),
        SyncState::Offline { .. } => tr_remote!(state_offline),
    }
}

pub fn publish_block(reason: &PublishBlockReason) -> String {
    match reason {
        PublishBlockReason::ReadOnlyPath { file } => {
            format!(tr_remote!(publish_locked_fmt), file = file)
        }
        PublishBlockReason::InvalidPath { file } => {
            format!(tr_remote!(publish_invalid_fmt), file = file)
        }
        PublishBlockReason::MissingRevision { file } => {
            format!(tr_remote!(publish_revision_fmt), file = file)
        }
        PublishBlockReason::DetachedDraft { file } => {
            format!(tr_remote!(publish_detached_fmt), file = file)
        }
        PublishBlockReason::NoChanges => tr_remote!(publish_nothing).to_owned(),
    }
}

pub fn publish_warning(warning: &PublishWarning) -> String {
    match warning {
        PublishWarning::MissingRevision { file } => {
            format!(tr_remote!(publish_unversioned_fmt), file = file)
        }
        PublishWarning::StaleCache { source_id } => {
            format!(tr_remote!(publish_stale_fmt), source = source_id)
        }
        PublishWarning::DetachedDraft { file } => {
            format!(tr_remote!(publish_replaces_fmt), path = file)
        }
        PublishWarning::CheckSkipped => tr_remote!(publish_check_skipped).to_owned(),
    }
}

pub fn publish_mode(mode: PublishMode) -> &'static str {
    match mode {
        PublishMode::LocalWrite => tr_remote!(publish_local),
        PublishMode::VaultCommit => tr_remote!(publish_vault),
        PublishMode::GitPullRequest => tr_remote!(publish_pull_request),
    }
}

pub fn publish_confirmation(mode: PublishMode) -> &'static str {
    match mode {
        PublishMode::LocalWrite => tr_remote!(confirm_local),
        PublishMode::VaultCommit => tr_remote!(confirm_vault),
        PublishMode::GitPullRequest => tr_remote!(confirm_pull_request),
    }
}

pub fn scope(scope: &Scope, snapshot: Option<&WorkspaceSnapshot>) -> String {
    let (kind, id, name) = match scope {
        Scope::Workspace => return tr_remote!(scope_workspace).into(),
        Scope::Global => return tr_remote!(scope_global).into(),
        Scope::Project(id) => (
            SymbolKind::Project,
            id.as_str(),
            snapshot.and_then(|all| Some(all.project(id)?.name.as_str())),
        ),
        Scope::Adviser(id) => (
            SymbolKind::Adviser,
            id.as_str(),
            snapshot.and_then(|all| Some(all.adviser(id)?.name.as_str())),
        ),
        Scope::Loadout(id) => (
            SymbolKind::Loadout,
            id.as_str(),
            snapshot.and_then(|all| Some(all.symbol(&id.clone().into())?.label())),
        ),
    };
    format!(
        tr_remote!(scope_named_fmt),
        kind = symbol_kind(kind),
        name = name.unwrap_or_else(|| slug(id))
    )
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

pub fn guard_mode(mode: &GuardMode) -> &str {
    match mode {
        GuardMode::Block => tr!(guard_block),
        GuardMode::Warn => tr!(guard_warn),
        GuardMode::Audit => tr!(guard_audit),
        GuardMode::Ratchet => tr_delivery!(ratchet),
        GuardMode::Unspecified => tenet_status(PremiseStatus::Unspecified),
        GuardMode::Custom(mode) => mode,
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

pub fn diagnostic(diagnostic: &Diagnostic) -> String {
    match (&diagnostic.code, diagnostic.severity) {
        (DiagnosticCode::SyntaxError { detail }, DiagnosticSeverity::Warning) => detail.clone(),
        (code, _) => diagnostic_message(code),
    }
}

fn diagnostic_message(code: &DiagnosticCode) -> String {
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
        DiagnosticCode::UnspecifiedStatus { symbol } => {
            format!(tr_views!(diag_status_fmt), symbol = symbol)
        }
        DiagnosticCode::UnapprovedGrounding { symbol, parents } => format!(
            tr_views!(diag_grounding_fmt),
            symbol = symbol,
            parents = parents.join(", ")
        ),
        DiagnosticCode::NoApprovedRules { symbol } => {
            format!(tr_views!(diag_no_approved_rules_fmt), symbol = symbol)
        }
        DiagnosticCode::MissingFalsifier { symbol } => {
            format!(tr!(diag_missing_falsifier_fmt), symbol = symbol)
        }
        DiagnosticCode::GlossaryAvoidTerm {
            avoided, preferred, ..
        } => format!(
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

pub fn approval_group(group: ApprovalGroup) -> &'static str {
    match group {
        ApprovalGroup::InForce => tr_relations!(group_in_force),
        ApprovalGroup::WaitingForRuling => tr_relations!(group_waiting),
        ApprovalGroup::NoStatus => tr_relations!(group_no_status),
        ApprovalGroup::Retired => tr_relations!(group_retired),
    }
}

pub fn relation_kind(kind: RelationKind) -> &'static str {
    match kind {
        RelationKind::CompilesTo => tr_relations!(relation_compiles),
        RelationKind::DecisionUpstream => tr_relations!(relation_upstream),
        RelationKind::Drops => tr_relations!(relation_drops),
        RelationKind::From | RelationKind::FromPrinciple | RelationKind::FromVision => {
            tr_relations!(relation_grounded)
        }
        RelationKind::Includes => tr_relations!(relation_includes),
        RelationKind::Proves => tr_relations!(relation_proves),
        RelationKind::Routes => tr_relations!(relation_routes),
        RelationKind::Serves | RelationKind::DecisionServes => tr_relations!(relation_serves),
        RelationKind::Tensions | RelationKind::DecisionTensions => {
            tr_relations!(relation_strains)
        }
        RelationKind::Uses => tr_relations!(relation_uses),
        RelationKind::BugPremise => tr_relations!(relation_bug),
        RelationKind::Binds => tr_relations!(relation_binds),
        RelationKind::Related => tr_relations!(relation_related),
        RelationKind::Imports => tr_relations!(relation_imports),
        RelationKind::Glossary => tr_relations!(relation_term),
        RelationKind::BelongsTo => tr_relations!(relation_belongs),
        RelationKind::Extends => tr_relations!(relation_extends),
    }
}

pub fn surface_origin(origin: SurfaceOrigin) -> &'static str {
    match origin {
        SurfaceOrigin::Authored => tr_relations!(origin_authored),
        SurfaceOrigin::Built => tr_relations!(origin_built),
        SurfaceOrigin::Runtime => tr_relations!(origin_runtime),
    }
}

pub fn load_trigger(trigger: LoadTrigger) -> &'static str {
    match trigger {
        LoadTrigger::AlwaysOn => tr_relations!(trigger_always),
        LoadTrigger::OnDemand => tr_relations!(trigger_demand),
        LoadTrigger::Hook => tr_relations!(trigger_hook),
        LoadTrigger::Manual => tr_relations!(trigger_manual),
    }
}

pub fn surface_finding(kind: SurfaceFindingKind) -> &'static str {
    match kind {
        SurfaceFindingKind::MultiWriterCollision => tr_relations!(finding_collision),
        SurfaceFindingKind::ExactCopyWithoutSharedOrigin => tr_relations!(finding_copy),
        SurfaceFindingKind::BuiltVsSourceDrift => tr_relations!(finding_drift),
        SurfaceFindingKind::UnreachedSurface => tr_relations!(finding_unreached),
        SurfaceFindingKind::OverlapCandidate => tr_relations!(finding_overlap),
    }
}

pub fn overlap_decision(decision: &OverlapDecision) -> String {
    match decision {
        OverlapDecision::KeepOneOwner { owner } => {
            format!(tr_relations!(kept_fmt), owner = owner)
        }
        OverlapDecision::IntendedCopy => tr_relations!(intended_copy).to_owned(),
        OverlapDecision::NotTheSame => tr_relations!(not_same).to_owned(),
        OverlapDecision::Later => tr_relations!(later).to_owned(),
    }
}

pub fn hidden(count: usize) -> String {
    let view = tr_delivery!(view_as);
    let show = tr_delivery!(show_all);
    match count {
        1 => format!(
            tr_delivery!(hidden_one_fmt),
            count = count,
            view = view,
            show = show
        ),
        _ => format!(
            tr_delivery!(hidden_many_fmt),
            count = count,
            view = view,
            show = show
        ),
    }
}
