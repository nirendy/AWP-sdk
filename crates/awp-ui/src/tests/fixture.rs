use awp_core::*;

pub fn span(start: usize, end: usize) -> Span {
    Span {
        file: FileId::new("sample.awp"),
        start_byte: start,
        end_byte: end,
        start_line: 1,
        start_col: start + 1,
        end_line: 1,
        end_col: end + 1,
    }
}

pub fn module() -> ModuleId {
    ModuleId::new("sample")
}

pub fn premise(symbol: &str) -> Premise {
    Premise {
        priority: Default::default(),
        confidence: Default::default(),
        review_by: None,
        review_when: None,
        id: PremiseId::canonical(&module(), symbol),
        symbol: symbol.into(),
        module: module(),
        statement: symbol.into(),
        when_false: None,
        status: PremiseStatus::Accepted,
        owner: None,
        span: span(0, 1),
    }
}

pub fn principle(symbol: &str, grounding: GroundingMode, from: &[&str]) -> Principle {
    Principle {
        from_visions: Default::default(),
        from_principles: Default::default(),
        status: Default::default(),
        priority: Default::default(),
        confidence: Default::default(),
        review_by: None,
        review_when: None,
        standalone: false,
        id: PrincipleId::canonical(&module(), symbol),
        symbol: symbol.into(),
        module: module(),
        rule: symbol.into(),
        grounding,
        from: from
            .iter()
            .map(|symbol| PremiseId::canonical(&module(), symbol))
            .collect(),
        prefers: None,
        over: None,
        frame: FramingMode::Balanced,
        reference: None,
        span: span(0, 1),
    }
}

pub fn outcome(symbol: &str) -> Outcome {
    Outcome {
        id: OutcomeId::canonical(&module(), symbol),
        symbol: symbol.into(),
        module: module(),
        check: symbol.into(),
        evidence: EvidenceKind::Diff,
        span: span(0, 1),
    }
}

pub fn bundle(symbol: &str, principles: &[&str], bundles: &[&str], outcomes: &[&str]) -> Bundle {
    Bundle {
        id: BundleId::canonical(&module(), symbol),
        symbol: symbol.into(),
        module: module(),
        principles: principles
            .iter()
            .map(|symbol| PrincipleId::canonical(&module(), symbol))
            .collect(),
        bundles: bundles
            .iter()
            .map(|symbol| BundleId::canonical(&module(), symbol))
            .collect(),
        outcomes: outcomes
            .iter()
            .map(|symbol| OutcomeId::canonical(&module(), symbol))
            .collect(),
        span: span(0, 1),
    }
}

pub fn snapshot() -> WorkspaceSnapshot {
    WorkspaceSnapshot {
        premises: vec![premise("Low"), premise("High"), premise("Unused")],
        principles: vec![
            principle("First", GroundingMode::Any, &["High", "Low"]),
            principle("Second", GroundingMode::All, &["Low"]),
            principle("Third", GroundingMode::All, &["High"]),
        ],
        outcomes: vec![outcome("Seen"), outcome("Shared")],
        bundles: vec![
            bundle("Inner", &["Second"], &["Outer"], &["Seen"]),
            bundle("Outer", &["First"], &["Inner"], &["Shared"]),
        ],
        falsifications: vec![FalsificationReport {
            ready_to_retire: vec![],
            premise_id: PremiseId::canonical(&module(), "Low"),
            falls_count: 1,
            weakened_count: 1,
            items: vec![
                impact("Second", ImpactSeverity::Falls),
                impact("First", ImpactSeverity::Weakened),
            ],
        }],
        ..Default::default()
    }
}

fn impact(symbol: &str, severity: ImpactSeverity) -> ImpactedItem {
    ImpactedItem {
        kind: SymbolKind::Principle,
        id: PrincipleId::canonical(&module(), symbol).into(),
        label: symbol.into(),
        severity,
        path: Vec::new(),
    }
}
