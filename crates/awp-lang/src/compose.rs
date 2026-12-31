use crate::{
    diagnostics::{error, warning},
    glossary::subspan,
    lexer::Kind,
    parser::Fields,
    resolve::Resolver,
    tenet_span::tenet_range,
};
use awp_core::*;
use std::collections::BTreeMap;

const EXCLUDABLE: &[SymbolKind] = &[
    SymbolKind::Skill,
    SymbolKind::Loadout,
    SymbolKind::Policy,
    SymbolKind::Principle,
    SymbolKind::Bundle,
    SymbolKind::Overlay,
    SymbolKind::Guard,
];

pub(crate) fn excluded(
    resolver: &mut Resolver,
    policies: &[PolicyProjection],
    module: &ModuleId,
    fields: &Fields,
) -> Vec<String> {
    let mut ids = Vec::new();
    for token in fields.list("exclude") {
        let id = if token.kind == Kind::Text {
            Some(token.text.clone())
        } else if !resolver.declares(module, &token.text)
            && let Ok(id) = resolve_policy(policies, module, &token.text)
        {
            resolver.references.push(SymbolReference {
                symbol_id: id.clone().into(),
                span: token.name_span(),
            });
            Some(id.to_string())
        } else {
            resolver
                .lookup(module, token, EXCLUDABLE)
                .map(|id| id.to_string())
        };
        ids.extend(id);
    }
    ids
}

pub(crate) fn inheritance(snapshot: &mut WorkspaceSnapshot) {
    let mut found = Vec::new();
    macro_rules! compose {
        ($items:ident, $compose:ident) => {
            for cycle in $compose(&mut snapshot.$items) {
                let items: Vec<_> = cycle
                    .iter()
                    .filter_map(|id| snapshot.$items.iter().find(|item| &item.id == id))
                    .collect();
                if let Some(first) = items.first() {
                    let symbols = items.iter().map(|item| item.symbol.clone()).collect();
                    found.push(problem(
                        &first.span,
                        DiagnosticCode::CycleDetected { symbols },
                    ));
                }
            }
        };
    }
    compose!(skills, compose_skills);
    compose!(loadouts, compose_loadouts);
    compose!(profiles, compose_profiles);
    snapshot.diagnostics.extend(found);
    crate::check::inherited_fields(snapshot);
    for skill in snapshot.skills.iter().filter(|item| item.extends.is_some()) {
        let id = AnyEntityId::from(skill.id.clone());
        if let Some(info) = snapshot.symbols.iter_mut().find(|info| info.id == id) {
            info.display_name = Some(skill.title.clone());
            if info.summary == info.symbol {
                info.summary.clone_from(&skill.trigger);
            }
        }
    }
}

pub(crate) fn exclusions(snapshot: &mut WorkspaceSnapshot) {
    let is_known = |id: &str| {
        let add_ons = snapshot.loadouts.iter().map(|item| &item.add_ons);
        let add_ons = add_ons.chain(snapshot.profiles.iter().map(|item| &item.add_ons));
        snapshot.symbols.iter().any(|info| info.id.as_str() == id)
            || snapshot.catalog_add_on(id).is_some()
            || add_ons.flatten().any(|known| known == id)
            || id.rsplit_once('/').is_some_and(|(policy, rule)| {
                let mut policies = snapshot.policies.iter();
                policies.any(|item| {
                    item.id.as_str() == policy && item.rules.iter().any(|known| known.id == rule)
                })
            })
    };
    let loadouts = snapshot.loadouts.iter().map(|l| (&l.span, &l.exclude));
    let profiles = snapshot.profiles.iter().map(|p| (&p.span, &p.exclude));
    let unknown: Vec<_> = loadouts
        .chain(profiles)
        .flat_map(|(span, ids)| ids.iter().map(move |id| (span, id)))
        .filter(|(_, id)| !is_known(id))
        .map(|(span, id)| {
            problem(
                span,
                DiagnosticCode::UnresolvedSymbol { symbol: id.clone() },
            )
        })
        .collect();
    snapshot.diagnostics.extend(unknown);
}

fn problem(span: &Span, code: DiagnosticCode) -> Diagnostic {
    if span.file.as_str().ends_with(".awp") {
        error(span, code)
    } else {
        warning(span, code)
    }
}

pub(crate) fn policy_tenets(
    snapshot: &mut WorkspaceSnapshot,
    symbols: &BTreeMap<AnyEntityId, SymbolInfo>,
) {
    let files: BTreeMap<_, _> = snapshot.files.iter().map(|file| (&file.id, file)).collect();
    let owners: BTreeMap<_, _> = snapshot
        .policies
        .iter()
        .map(|policy| (policy.id.clone(), policy.rules_file.clone()))
        .collect();
    let mut references = Vec::new();
    let mut diagnostics = Vec::new();
    for policy in &mut snapshot.policies {
        for rule in &mut policy.rules {
            rule.resolved_tenets.clear();
            let owner = rule.origin.as_ref().unwrap_or(&policy.id);
            let (module, _) = owner.as_str().split_once('#').unwrap();
            let module = ModuleId::new(module);
            let source = owners.get(owner).and_then(|id| files.get(id));
            for name in &rule.tenets {
                let place = source.map(|file| tenet_span(file, &rule.id, name));
                match resolve_tenet(symbols.keys(), &module, name) {
                    Ok(id) => {
                        if rule.origin.is_none()
                            && !name.contains('#')
                            && let Some(span) = place.filter(|span| span.start_byte < span.end_byte)
                        {
                            references.push(SymbolReference {
                                symbol_id: id.clone(),
                                span,
                            });
                        }
                        if !rule.resolved_tenets.contains(&id) {
                            rule.resolved_tenets.push(id);
                        }
                    }
                    Err(code) if rule.origin.is_none() => {
                        diagnostics.extend(place.map(|span| warning(&span, code)));
                    }
                    Err(_) => {}
                }
            }
        }
    }
    snapshot.references.extend(references);
    snapshot.diagnostics.extend(diagnostics);
}

fn tenet_span(file: &SourceFile, rule: &str, name: &str) -> Span {
    let content = &file.content;
    let start = rule_offset(content, rule).unwrap_or_default();
    let range = tenet_range(content, rule, name).unwrap_or(start..start);
    let whole = Span {
        file: file.id.clone(),
        start_byte: 0,
        end_byte: content.len(),
        start_line: 1,
        start_col: 1,
        end_line: 1,
        end_col: 1,
    };
    subspan(&whole, content, range.start, range.end)
}
