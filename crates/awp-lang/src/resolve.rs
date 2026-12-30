use crate::{
    diagnostics::error,
    lexer::Token,
    parser::{Declaration, Fields},
};
use awp_core::*;
use std::collections::{BTreeMap, BTreeSet};

const USE_KINDS: &[SymbolKind] = &[SymbolKind::Principle, SymbolKind::Bundle];

#[derive(Default)]
pub(crate) struct Resolver {
    index: BTreeMap<(ModuleId, String), Vec<AnyEntityId>>,
    pub symbols: BTreeMap<AnyEntityId, SymbolInfo>,
    pub references: Vec<SymbolReference>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Resolver {
    pub fn seeded(snapshot: &mut WorkspaceSnapshot) -> Self {
        let mut resolver = Self::default();
        let files: BTreeMap<_, _> = snapshot.files.iter().map(|file| (&file.id, file)).collect();
        let mut existing: BTreeMap<_, _> = snapshot
            .symbols
            .drain(..)
            .map(|s| (s.id.clone(), s))
            .collect();
        for info in existing.values_mut() {
            let file = info.span.as_ref().and_then(|span| files.get(&span.file));
            if let Some(file) = file {
                info.scope = file.scope.clone();
            }
        }
        macro_rules! seed {
            (@label $item:ident, $field:ident) => { Some($item.$field.clone()) };
            (@label $item:ident) => { None };
            ($items:ident, $summary:ident $(, $label:ident)?) => {
                snapshot.$items.retain(|item| {
                    let id = AnyEntityId::from(item.id.clone());
                    let file = files.get(&item.span.file).copied();
                    let info = existing.remove(&id).unwrap_or_else(|| SymbolInfo {
                        display_name: seed!(@label item $(, $label)?),
                        kind: id.kind(),
                        id,
                        symbol: item.symbol.clone(),
                        module: item.module.clone(),
                        summary: item.$summary.clone(),
                        span: Some(seed_span(file, &item.span, &item.symbol)),
                        scope: file.map(|file| file.scope.clone()).unwrap_or_default(),
                    });
                    resolver.register(info)
                });
                snapshot.$items.sort_by(|a, b| a.id.cmp(&b.id));
            };
        }
        let mut patches = std::mem::take(&mut snapshot.software_patches);
        patches.retain(|patch| {
            let (module, slug) = patch.id.as_str().split_once('#').unwrap();
            let symbol = slug.trim_start_matches("software_patch:");
            resolver.register(SymbolInfo {
                display_name: Some(patch.name.clone()),
                kind: SymbolKind::SoftwarePatch,
                id: patch.id.clone().into(),
                module: ModuleId::new(module),
                symbol: symbol.into(),
                summary: patch.why.clone(),
                span: patch.span.as_ref().map(|span| {
                    let file = files.get(&span.file).copied();
                    seed_span(file, span, symbol)
                }),
                scope: snapshot.patch_owner(patch),
            })
        });
        snapshot.software_patches = patches;
        snapshot
            .policies
            .retain(|policy| resolver.register(crate::project::policy_symbol(policy)));
        seed!(visions, statement);
        seed!(decisions, summary, title);
        seed!(premises, statement);
        seed!(principles, rule);
        seed!(outcomes, check);
        seed!(bundles, symbol);
        seed!(terms, definition, label);
        seed!(guards, prevents);
        seed!(skills, title, title);
        seed!(workflows, title, title);
        seed!(loadouts, symbol);
        seed!(profiles, symbol);
        seed!(overlays, upstream);
        macro_rules! catalog {
            ($items:ident) => {
                for item in &snapshot.$items {
                    existing
                        .entry(item.id.clone().into())
                        .or_insert_with_key(|id| {
                            let file = files.get(&item.span.file).copied();
                            SymbolInfo {
                                display_name: Some(item.name.clone()),
                                id: id.clone(),
                                kind: id.kind(),
                                symbol: item.slug.clone(),
                                module: ModuleId::new(id.as_str().split_once('#').unwrap().0),
                                summary: item.name.clone(),
                                span: Some(seed_span(file, &item.span, &item.slug)),
                                scope: file.map_or(&item.scope, |file| &file.scope).clone(),
                            }
                        });
                }
            };
        }
        catalog!(projects);
        catalog!(advisers);
        for info in existing.into_values() {
            resolver.register(info);
        }
        resolver
    }

    fn register(&mut self, info: SymbolInfo) -> bool {
        if self.symbols.contains_key(&info.id) {
            self.report_duplicate(&info);
            return false;
        }
        let slug = kebab_slug(&info.symbol);
        let alias = info
            .id
            .as_str()
            .rsplit_once(':')
            .map(|(_, canonical)| canonical)
            .filter(|&canonical| canonical != slug);
        let mut ambiguous = false;
        for name in std::iter::once(slug.as_str()).chain(alias) {
            let candidates = self
                .index
                .entry((info.module.clone(), name.into()))
                .or_default();
            ambiguous |= USE_KINDS.contains(&info.kind)
                && candidates.iter().any(|id| USE_KINDS.contains(&id.kind()));
            candidates.push(info.id.clone());
        }
        if ambiguous {
            self.report_duplicate(&info);
        }
        self.symbols.insert(info.id.clone(), info);
        true
    }

    fn report_duplicate(&mut self, info: &SymbolInfo) {
        let symbol = info.symbol.clone();
        let duplicate = DiagnosticCode::DuplicateSymbol { symbol };
        let found = info.span.as_ref().map(|span| error(span, duplicate));
        self.diagnostics.extend(found);
    }

    pub fn declare(&mut self, item: &Declaration, scope: &Scope) -> bool {
        let summary = [
            "statement",
            "why",
            "summary",
            "rule",
            "check",
            "definition",
            "prevents",
            "trigger",
            "goal",
            "title",
            "upstream",
        ]
        .into_iter()
        .find_map(|key| item.fields.text(key))
        .unwrap_or_else(|| item.name.text.clone());
        self.register(SymbolInfo {
            display_name: match item.id.kind() {
                SymbolKind::Term => item.fields.text("label"),
                SymbolKind::Project
                | SymbolKind::Decision
                | SymbolKind::Skill
                | SymbolKind::Workflow => item.fields.text("title"),
                _ => None,
            },
            id: item.id.clone(),
            kind: item.id.kind(),
            module: item.module.clone(),
            symbol: item.name.text.clone(),
            summary,
            span: Some(item.name.span.clone()),
            scope: scope.clone(),
        })
    }

    fn lookup(
        &mut self,
        local: &ModuleId,
        name: &Token,
        kinds: &[SymbolKind],
    ) -> Option<AnyEntityId> {
        self.lookup_preferred(local, name, kinds, None)
    }

    fn lookup_preferred(
        &mut self,
        local: &ModuleId,
        name: &Token,
        kinds: &[SymbolKind],
        preferred: Option<SymbolKind>,
    ) -> Option<AnyEntityId> {
        let (module, symbol) = name
            .text
            .rsplit_once('.')
            .map(|(module, symbol)| (ModuleId::new(module), symbol))
            .unwrap_or_else(|| (local.clone(), &name.text));
        let span = name.name_span();
        let key = (module, kebab_slug(symbol));
        let Some(candidates) = self.index.get(&key) else {
            self.diagnostics.push(error(
                &span,
                DiagnosticCode::UnresolvedSymbol {
                    symbol: name.text.clone(),
                },
            ));
            return None;
        };
        let preferred = preferred.filter(|kind| candidates.iter().any(|id| id.kind() == *kind));
        let mut matches = candidates.iter().filter(|id| {
            kinds.contains(&id.kind()) && preferred.is_none_or(|kind| id.kind() == kind)
        });
        let Some(id) = matches.next() else {
            self.diagnostics.push(error(
                &span,
                DiagnosticCode::WrongSymbolKind {
                    symbol: name.text.clone(),
                    expected: kinds[0],
                    actual: candidates[0].kind(),
                },
            ));
            return None;
        };
        if matches.next().is_some() {
            self.diagnostics.push(error(
                &span,
                DiagnosticCode::DuplicateSymbol {
                    symbol: name.text.clone(),
                },
            ));
            return None;
        }
        self.references.push(SymbolReference {
            symbol_id: id.clone(),
            span,
        });
        Some(id.clone())
    }

    fn skill(&mut self, module: &ModuleId, token: &Token) -> Option<SkillId> {
        match self.lookup(module, token, &[SymbolKind::Skill])? {
            AnyEntityId::Skill(id) => Some(id),
            _ => unreachable!(),
        }
    }

    fn uses(&mut self, module: &ModuleId, fields: &Fields) -> (Vec<PrincipleId>, Vec<BundleId>) {
        let mut principles = Vec::new();
        let mut bundles = Vec::new();
        for name in fields.list("use") {
            match self.lookup(module, name, USE_KINDS) {
                Some(AnyEntityId::Principle(id)) => principles.push(id),
                Some(AnyEntityId::Bundle(id)) => bundles.push(id),
                _ => {}
            }
        }
        (principles, bundles)
    }

    fn steps(&mut self, module: &ModuleId, fields: Fields) -> Vec<WorkflowStep> {
        let names: BTreeSet<_> = fields.steps.iter().map(|s| s.step.symbol.clone()).collect();
        fields
            .steps
            .into_iter()
            .map(|pending| {
                let mut step = pending.step;
                step.skill = pending.skill.and_then(|token| self.skill(module, &token));
                for target in pending.next {
                    if !names.contains(&target.text) {
                        self.diagnostics.push(error(
                            &target.span,
                            DiagnosticCode::UnresolvedSymbol {
                                symbol: target.text,
                            },
                        ));
                    }
                }
                step
            })
            .collect()
    }

    pub fn resolve(&mut self, snapshot: &mut WorkspaceSnapshot, item: Declaration) {
        let Declaration {
            id,
            module,
            name,
            span,
            fields,
        } = item;
        let symbol = name.text;
        let title = || fields.text("title").unwrap_or_else(|| symbol.clone());
        macro_rules! ids {
            ($key:literal, $kind:ident) => {
                fields
                    .list($key)
                    .iter()
                    .filter_map(|token| {
                        match self.lookup(&module, token, &[SymbolKind::$kind])? {
                            AnyEntityId::$kind(id) => Some(id),
                            _ => unreachable!(),
                        }
                    })
                    .collect()
            };
        }
        for token in fields.list("terms") {
            self.lookup(&module, token, &[SymbolKind::Term]);
        }
        let preferred = match id.kind() {
            SymbolKind::Principle => Some(SymbolKind::Premise),
            SymbolKind::Guard => Some(SymbolKind::Principle),
            _ => None,
        };
        let mut tenets = |key: &str| {
            fields
                .list(key)
                .iter()
                .filter_map(|token| {
                    self.lookup_preferred(
                        &module,
                        token,
                        &[
                            SymbolKind::Premise,
                            SymbolKind::Vision,
                            SymbolKind::Principle,
                        ],
                        preferred,
                    )
                })
                .collect::<Vec<_>>()
        };
        match id {
            AnyEntityId::Vision(id) => {
                snapshot.vision_parents.insert(id.clone(), tenets("from"));
                snapshot.visions.push(Vision {
                    id,
                    module,
                    symbol,
                    span,
                    statement: fields.text("statement").unwrap(),
                    owner: fields.text("owner"),
                    priority: fields.priority,
                    confidence: fields.confidence,
                    review_by: fields.text("review_by"),
                    review_when: fields.text("review_when"),
                    status: fields.status.unwrap_or_default(),
                });
            }
            AnyEntityId::Decision(id) => {
                let status = match fields.status.unwrap_or_default() {
                    PremiseStatus::Accepted => DecisionStatus::Accepted,
                    PremiseStatus::Proposed => DecisionStatus::Proposed,
                    PremiseStatus::Experimental => DecisionStatus::Experimental,
                    PremiseStatus::Superseded => DecisionStatus::Superseded,
                    PremiseStatus::Deprecated => DecisionStatus::Deprecated,
                    _ => DecisionStatus::Unspecified,
                };
                snapshot.decisions.push(Decision {
                    id,
                    span,
                    title: title(),
                    symbol,
                    area: fields.text("area").unwrap_or_default(),
                    summary: fields.text("summary").unwrap_or_default(),
                    status,
                    priority: fields.priority,
                    confidence: fields.confidence,
                    review_by: fields.text("review_by"),
                    review_trigger: fields.text("review_trigger"),
                    serves: tenets("serves"),
                    tensions: tenets("tensions"),
                    upstream: fields
                        .list("upstream")
                        .iter()
                        .filter_map(|token| {
                            self.lookup(&module, token, &[SymbolKind::Decision])
                                .map(|id| id.to_string())
                        })
                        .collect(),
                    spec_file: None,
                    body_lines: 0,
                    module,
                });
            }
            AnyEntityId::SoftwarePatch(id) => {
                let bug_premise = fields.list("bug_premise").first().and_then(|token| {
                    match self.lookup(&module, token, &[SymbolKind::Premise])? {
                        AnyEntityId::Premise(id) => Some(id),
                        _ => unreachable!(),
                    }
                });
                let info = self.symbols.get_mut(&id.clone().into());
                let info = info.expect("declared patch");
                let inherited = match &info.scope {
                    Scope::Project(project) => SoftwarePatchScope::Project {
                        project: project.clone(),
                    },
                    _ => SoftwarePatchScope::Global,
                };
                let patch = SoftwarePatch {
                    id,
                    name: symbol,
                    target_software: fields.text("target_software").unwrap(),
                    why: fields.text("why").unwrap(),
                    until: fields.text("until"),
                    bug_premise,
                    priority: fields.priority,
                    confidence: fields.confidence,
                    review_by: fields.text("review_by"),
                    status: fields.status.unwrap_or_default(),
                    scope: fields.patch_scope.unwrap_or(inherited),
                    file: Some(span.file.clone()),
                    span: Some(span),
                };
                info.scope = snapshot.patch_owner(&patch);
                snapshot.software_patches.push(patch);
            }
            AnyEntityId::Project(id) => {
                crate::project::references(&id, &fields, &self.symbols, &mut self.references);
                snapshot.projects.push(crate::project::declaration(
                    id,
                    title(),
                    span,
                    &fields,
                    ids!("loadouts", Loadout),
                ));
            }
            AnyEntityId::Module(_) | AnyEntityId::Policy(_) | AnyEntityId::Adviser(_) => {
                unreachable!()
            }
            AnyEntityId::Premise(id) => snapshot.premises.push(Premise {
                priority: fields.priority,
                confidence: fields.confidence,
                review_by: fields.text("review_by"),
                review_when: fields.text("review_when"),
                id,
                module,
                symbol,
                span,
                statement: fields.text("statement").unwrap(),
                when_false: fields.text("when_false"),
                status: fields.status.unwrap_or_default(),
                owner: fields.text("owner"),
            }),
            AnyEntityId::Principle(id) => {
                let mut from = Vec::new();
                let mut from_visions = Vec::new();
                let mut from_principles = Vec::new();
                for parent in tenets("from") {
                    match parent {
                        AnyEntityId::Premise(id) => from.push(id),
                        AnyEntityId::Vision(id) => from_visions.push(id),
                        AnyEntityId::Principle(id) => from_principles.push(id),
                        _ => unreachable!(),
                    }
                }
                snapshot.principles.push(Principle {
                    from_visions,
                    from_principles,
                    status: fields.status.unwrap_or_default(),
                    priority: fields.priority,
                    confidence: fields.confidence,
                    review_by: fields.text("review_by"),
                    review_when: fields.text("review_when"),
                    standalone: fields.values.contains_key("standalone"),
                    id,
                    symbol,
                    span,
                    rule: fields.text("rule").unwrap(),
                    grounding: fields.grounding.unwrap_or(GroundingMode::All),
                    from,
                    prefers: fields.text("prefers"),
                    over: fields.text("over"),
                    frame: fields.frame.unwrap_or(FramingMode::Balanced),
                    reference: fields.text("ref"),
                    module,
                });
            }
            AnyEntityId::Outcome(id) => snapshot.outcomes.push(Outcome {
                id,
                symbol,
                module,
                span,
                check: fields.text("check").unwrap(),
                evidence: fields.evidence.unwrap(),
            }),
            AnyEntityId::Bundle(id) => {
                let (principles, bundles) = self.uses(&module, &fields);
                snapshot.bundles.push(Bundle {
                    id,
                    symbol,
                    span,
                    principles,
                    bundles,
                    outcomes: ids!("prove", Outcome),
                    module,
                });
            }
            AnyEntityId::Term(id) => snapshot.terms.push(Term {
                related: fields.strings("related"),
                imports: fields.strings("imports"),
                status: Default::default(),
                id,
                module,
                span,
                label: fields.text("label").unwrap_or_else(|| symbol.clone()),
                definition: fields.text("definition").unwrap(),
                avoid: fields.strings("avoid"),
                symbol,
            }),
            AnyEntityId::Guard(id) => {
                let serves_tenets = tenets("serves");
                let tensions_tenets = tenets("tensions");
                let principles = |ids: &[AnyEntityId]| {
                    ids.iter()
                        .filter_map(|id| match id {
                            AnyEntityId::Principle(id) => Some(id.clone()),
                            _ => None,
                        })
                        .collect()
                };
                let serves = principles(&serves_tenets);
                let tensions = principles(&tensions_tenets);
                snapshot.guards.push(Guard {
                    priority: fields.priority,
                    status: fields.status.unwrap_or_default(),
                    confidence: fields.confidence,
                    review_by: fields.text("review_by"),
                    review_when: fields.text("review_when"),
                    baseline: fields.text("baseline"),
                    serves_tenets,
                    tensions_tenets,
                    id,
                    symbol,
                    span,
                    prevents: fields.text("prevents").unwrap(),
                    mode: fields.guard_mode.clone().unwrap(),
                    runs_at: fields.text("runs_at").unwrap(),
                    check: fields.text("check"),
                    serves,
                    tensions,
                    module,
                });
            }
            AnyEntityId::Skill(id) => {
                let kind = fields.skill_kind.unwrap();
                let (use_principles, use_bundles) = self.uses(&module, &fields);
                let attachments = fields
                    .list("attach")
                    .iter()
                    .map(|token| Attachment {
                        path: token.text.clone(),
                        exists: false,
                        sha256: None,
                        span: token.span.clone(),
                    })
                    .collect();
                snapshot.skills.push(Skill {
                    id,
                    span,
                    kind,
                    title: title(),
                    symbol,
                    trigger: fields.text("trigger").unwrap_or_default(),
                    description: fields.text("description"),
                    goal: fields.text("goal"),
                    use_principles,
                    use_bundles,
                    drop_principles: ids!("drop", Principle),
                    outcomes: ids!("prove", Outcome),
                    escalations: fields.strings("escalate"),
                    attachments,
                    body: fields.text("body"),
                    phases: fields.phases,
                    routes: fields
                        .routes
                        .into_iter()
                        .filter_map(|route| {
                            Some(Route {
                                when: route.when,
                                action: route.action,
                                span: route.span,
                                target: self.skill(&module, &route.target)?,
                            })
                        })
                        .collect(),
                    notes: fields.notes,
                    module,
                });
            }
            AnyEntityId::Workflow(id) => snapshot.workflows.push(Workflow {
                group: None,
                kind: None,
                backing_doc: None,
                triggers: Default::default(),
                loadout: Default::default(),
                edges: Default::default(),
                id,
                span,
                title: title(),
                symbol,
                goal: fields.text("goal"),
                principles: ids!("use", Principle),
                premises: ids!("from", Premise),
                steps: self.steps(&module, fields),
                module,
            }),
            AnyEntityId::Loadout(id) => {
                let (use_principles, use_bundles) = self.uses(&module, &fields);
                snapshot.loadouts.push(Loadout {
                    policies: crate::project::bindings(
                        snapshot,
                        &module,
                        &fields,
                        &mut self.diagnostics,
                        &mut self.references,
                    ),
                    id,
                    span,
                    symbol,
                    use_principles,
                    use_bundles,
                    skills: ids!("include", Skill),
                    nested_loadouts: Vec::new(),
                    add_ons: Vec::new(),
                    module,
                });
            }
            AnyEntityId::Profile(id) => snapshot.profiles.push(Profile {
                id,
                span,
                symbol,
                harnesses: fields.strings("harness"),
                always_on_budget: fields.budget,
                add_ons: Vec::new(),
                loadouts: ids!("include", Loadout),
                module,
            }),
            AnyEntityId::Overlay(id) => {
                if let Some(target) = self.skill(&module, &fields.list("compiles_to")[0]) {
                    snapshot.overlays.push(Overlay {
                        id,
                        span,
                        symbol,
                        module,
                        target,
                        upstream: fields.text("upstream").unwrap(),
                        pin: fields.text("pin").unwrap(),
                        path: fields.text("path").unwrap(),
                        mode: fields.overlay_mode.unwrap(),
                        drops: fields.drops,
                    });
                }
            }
        }
    }
}

fn seed_span(file: Option<&SourceFile>, span: &Span, symbol: &str) -> Span {
    if let Some(file) = file
        && let Some(raw) = file.content.get(span.start_byte..span.end_byte)
        && let Some(start) = raw.find(symbol)
    {
        return crate::glossary::subspan(span, raw, start, start + symbol.len());
    }
    span.clone()
}
