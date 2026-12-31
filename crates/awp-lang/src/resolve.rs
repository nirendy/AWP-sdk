mod records;
mod seed;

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

    pub fn lookup(
        &mut self,
        local: &ModuleId,
        name: &Token,
        kinds: &[SymbolKind],
    ) -> Option<AnyEntityId> {
        self.lookup_preferred(local, name, kinds, None)
    }

    pub fn declares(&self, module: &ModuleId, name: &str) -> bool {
        self.index.contains_key(&(module.clone(), kebab_slug(name)))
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
}
