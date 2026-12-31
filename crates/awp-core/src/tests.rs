use crate::*;

#[test]
fn canonical_ids_preserve_word_boundaries_and_reject_other_kinds() {
    let module = ModuleId::new("base");
    let id = PremiseId::canonical(&module, "BoundedAttention");
    assert_eq!(id.as_str(), "base#premise:bounded-attention");
    assert_eq!(
        kebab_slug("  HTTPClient__v2-Fallback "),
        "http-client-v2-fallback"
    );
    assert_eq!(
        PrincipleId::from_canonical(id.as_str()),
        Err(InvalidId::Entity(SymbolKind::Principle))
    );
    assert!(PremiseId::from_symbol(&module, " --- ").is_err());
    let dotted = PremiseId::canonical(&module, "İstanbul");
    assert_eq!(PremiseId::from_canonical(dotted.as_str()), Ok(dotted));
}

#[test]
fn a_tenet_name_with_two_kinds_in_one_module_needs_its_kind() {
    let module = ModuleId::new("base");
    let premise = AnyEntityId::from(PremiseId::canonical(&module, "Check"));
    let principle = AnyEntityId::from(PrincipleId::canonical(&module, "Check"));
    let distant = AnyEntityId::from(VisionId::canonical(&ModuleId::new("other"), "Check"));
    let all = [&premise, &principle, &distant];
    for name in ["Check", "base.Check"] {
        let symbol = name.to_owned();
        assert_eq!(
            resolve_tenet(all.into_iter(), &module, name),
            Err(DiagnosticCode::DuplicateSymbol { symbol })
        );
    }
    for (name, expected) in [
        ("principle:Check", &principle),
        ("premise:base.Check", &premise),
        ("vision:Check", &distant),
        (principle.as_str(), &principle),
    ] {
        assert_eq!(
            resolve_tenet(all.into_iter(), &module, name).as_ref(),
            Ok(expected)
        );
    }
    assert_eq!(
        resolve_tenet([&premise, &distant].into_iter(), &module, "Check"),
        Ok(premise.clone())
    );
}

#[test]
fn multiline_spans_do_not_claim_the_start_of_the_next_token() {
    let span = source_span();
    assert!(!span.contains_line_col(1, 3));
    assert!(span.contains_line_col(1, 4));
    assert!(span.contains_line_col(2, 1));
    assert!(!span.contains_line_col(2, 0));
    assert!(span.contains_line_col(3, 1));
    assert!(!span.contains_line_col(3, 2));
    assert!(span.contains_byte(3));
    assert!(!span.contains_byte(10));
}

#[test]
fn nested_bundle_defaults_respect_skill_drops_and_stay_in_their_loadout() {
    let module = ModuleId::new("sample");
    let [shared, local, removed, unrelated] =
        ["Shared", "Local", "Removed", "Unrelated"].map(|symbol| principle(&module, symbol));
    let outer = BundleId::canonical(&module, "Outer");
    let inner = BundleId::canonical(&module, "Inner");
    let mut skill = rule(&module, "Check");
    skill.use_principles.push(local.id.clone());
    skill.drop_principles.push(removed.id.clone());
    let skill_id = skill.id.clone();
    let loadout_id = LoadoutId::canonical(&module, "Review");
    let bundle = |id, symbol: &str, nested, principles| Bundle {
        id,
        module: module.clone(),
        symbol: symbol.into(),
        principles,
        bundles: vec![nested],
        outcomes: vec![],
        span: source_span(),
    };
    let snapshot = WorkspaceSnapshot {
        bundles: vec![
            bundle(
                outer.clone(),
                "Outer",
                inner.clone(),
                vec![local.id.clone()],
            ),
            bundle(
                inner,
                "Inner",
                outer.clone(),
                vec![shared.id.clone(), removed.id.clone()],
            ),
        ],
        skills: vec![skill],
        loadouts: vec![Loadout {
            extends: None,
            exclude: Vec::new(),
            inherited: Vec::new(),
            policies: Vec::new(),
            id: loadout_id.clone(),
            symbol: "Review".into(),
            module,
            use_principles: vec![removed.id.clone()],
            use_bundles: vec![outer],
            skills: vec![skill_id.clone()],
            nested_loadouts: Vec::new(),
            add_ons: Vec::new(),
            span: source_span(),
        }],
        principles: vec![shared, local, removed, unrelated],
        ..Default::default()
    };
    let matrix = snapshot.loadout_matrix(&loadout_id);
    let states: Vec<_> = matrix.iter().map(|row| row.skill_states[0].1).collect();
    assert_eq!(
        states,
        [
            PrincipleCoverage::Bundle,
            PrincipleCoverage::Direct,
            PrincipleCoverage::Excluded,
            PrincipleCoverage::None,
        ]
    );
    assert_eq!(
        snapshot.effective_principles_for_skill(&skill_id),
        [matrix[1].principle_id.clone()]
    );
    assert_eq!(
        snapshot.effective_principles_in_loadout(&skill_id, &loadout_id),
        [
            matrix[0].principle_id.clone(),
            matrix[1].principle_id.clone(),
        ]
    );
}

fn source_span() -> Span {
    Span {
        file: FileId::new("example.awp"),
        start_byte: 3,
        end_byte: 10,
        start_line: 1,
        start_col: 4,
        end_line: 3,
        end_col: 2,
    }
}

fn principle(module: &ModuleId, symbol: &str) -> Principle {
    Principle {
        from_visions: Default::default(),
        from_principles: Default::default(),
        status: Default::default(),
        priority: Default::default(),
        confidence: Default::default(),
        review_by: None,
        review_when: None,
        standalone: false,
        id: PrincipleId::canonical(module, symbol),
        symbol: symbol.into(),
        module: module.clone(),
        rule: String::new(),
        grounding: GroundingMode::All,
        from: vec![],
        prefers: None,
        over: None,
        frame: FramingMode::Balanced,
        reference: None,
        span: source_span(),
    }
}

fn rule(module: &ModuleId, symbol: &str) -> Skill {
    Skill {
        extends: None,
        inherited: Vec::new(),
        id: SkillId::canonical(module, symbol),
        symbol: symbol.into(),
        module: module.clone(),
        kind: SkillKind::Rule,
        title: symbol.into(),
        trigger: String::new(),
        description: None,
        goal: None,
        use_principles: vec![],
        use_bundles: vec![],
        drop_principles: vec![],
        outcomes: vec![],
        phases: vec![],
        routes: vec![],
        escalations: vec![],
        attachments: vec![],
        notes: vec![],
        body: None,
        span: source_span(),
    }
}

#[test]
fn inheritance_settles_a_diamond_once_and_skips_only_cycle_members() {
    let plan = plan_inheritance(&std::collections::BTreeMap::from([
        ("child", vec!["right", "left", "absent", "loop"]),
        ("left", vec!["shared"]),
        ("right", vec!["shared"]),
        ("shared", vec![]),
        ("loop", vec!["tail", "loop"]),
        ("tail", vec!["loop"]),
    ]));
    assert_eq!(plan.order, ["shared", "right", "left", "child"]);
    assert_eq!(
        plan.cycles,
        [vec!["loop", "tail", "loop"], vec!["loop", "loop"]]
    );
}
