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
            if let Some(file) = files.get(&info.span.file) {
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
                        span: seed_span(file, &item.span, &item.symbol),
                        scope: file.map(|file| file.scope.clone()).unwrap_or_default(),
                    });
                    resolver.register(info)
                });
                snapshot.$items.sort_by(|a, b| a.id.cmp(&b.id));
            };
        }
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
                                span: seed_span(file, &item.span, &item.slug),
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
            self.diagnostics.push(error(
                &info.span,
                DiagnosticCode::DuplicateSymbol {
                    symbol: info.symbol,
                },
            ));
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
            self.diagnostics.push(error(
                &info.span,
                DiagnosticCode::DuplicateSymbol {
                    symbol: info.symbol.clone(),
                },
            ));
        }
        self.symbols.insert(info.id.clone(), info);
        true
    }

    pub fn declare(&mut self, item: &Declaration, scope: &Scope) -> bool {
        let summary = [
            "statement",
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
                SymbolKind::Skill | SymbolKind::Workflow => item.fields.text("title"),
                _ => None,
            },
            id: item.id.clone(),
            kind: item.id.kind(),
            module: item.module.clone(),
            symbol: item.name.text.clone(),
            summary,
            span: item.name.span.clone(),
            scope: scope.clone(),
        })
    }

    fn lookup(
        &mut self,
        local: &ModuleId,
        name: &Token,
        kinds: &[SymbolKind],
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
        let mut matches = candidates.iter().filter(|id| kinds.contains(&id.kind()));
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
        match id {
            AnyEntityId::Vision(_)
            | AnyEntityId::Decision(_)
            | AnyEntityId::Module(_)
            | AnyEntityId::Project(_)
            | AnyEntityId::Adviser(_) => {
                unreachable!()
            }
            AnyEntityId::Premise(id) => snapshot.premises.push(Premise {
                priority: fields.priority,
                confidence: fields.confidence,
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
            AnyEntityId::Principle(id) => snapshot.principles.push(Principle {
                from_visions: Default::default(),
                from_principles: Default::default(),
                status: fields.status.unwrap_or_default(),
                priority: fields.priority,
                confidence: fields.confidence,
                review_when: fields.text("review_when"),
                standalone: fields.values.contains_key("standalone"),
                id,
                symbol,
                span,
                rule: fields.text("rule").unwrap(),
                grounding: fields.grounding.unwrap_or(GroundingMode::All),
                from: ids!("from", Premise),
                prefers: fields.text("prefers"),
                over: fields.text("over"),
                frame: fields.frame.unwrap_or(FramingMode::Balanced),
                reference: fields.text("ref"),
                module,
            }),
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
                related: Default::default(),
                imports: Default::default(),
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
                let serves: Vec<_> = ids!("serves", Principle);
                let tensions: Vec<_> = ids!("tensions", Principle);
                snapshot.guards.push(Guard {
                    status: fields.status.unwrap_or_default(),
                    confidence: fields.confidence,
                    review_when: fields.text("review_when"),
                    baseline: fields.text("baseline"),
                    serves_tenets: serves.iter().cloned().map(Into::into).collect(),
                    tensions_tenets: tensions.iter().cloned().map(Into::into).collect(),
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
