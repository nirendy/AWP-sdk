use crate::{diagnostics::error, parser::Fields};
use awp_core::*;

pub(super) fn declaration(
    id: ProjectId,
    name: String,
    span: Span,
    fields: &Fields,
    bound_loadouts: Vec<LoadoutId>,
) -> Project {
    Project {
        slug: id.as_str().split_once("#project:").unwrap().1.into(),
        scope: Scope::Project(id.clone()),
        id,
        name,
        span,
        bound_loadouts,
        depends_on: fields.strings("depends_on"),
        related_to: fields.strings("related_to"),
        repositories: fields.strings("repositories"),
        bound_profiles: fields.strings("profiles"),
        description: fields.text("description").unwrap_or_default(),
        category: None,
        status: None,
        bound_add_ons: Vec::new(),
        entity_file: None,
        overview_file: None,
        adapter: None,
        has_decisions: false,
        has_specs: false,
        dispatcher: None,
        workflow_files: Vec::new(),
        has_tenets: false,
        has_glossary: false,
        has_guards: false,
        has_budgets: false,
    }
}

pub(super) fn bindings(
    snapshot: &WorkspaceSnapshot,
    module: &ModuleId,
    fields: &Fields,
    diagnostics: &mut Vec<Diagnostic>,
    references: &mut Vec<SymbolReference>,
) -> Vec<PolicyId> {
    fields
        .list("policies")
        .iter()
        .filter_map(
            |token| match resolve_policy(&snapshot.policies, module, &token.text) {
                Ok(id) => {
                    references.push(SymbolReference {
                        symbol_id: id.clone().into(),
                        span: token.span.clone(),
                    });
                    Some(id)
                }
                Err(code) => {
                    diagnostics.push(error(&token.span, code));
                    None
                }
            },
        )
        .collect()
}

pub(super) fn references(
    id: &ProjectId,
    fields: &Fields,
    symbols: &std::collections::BTreeMap<AnyEntityId, SymbolInfo>,
    references: &mut Vec<SymbolReference>,
) {
    let projects = symbols.keys().filter_map(|id| {
        if let AnyEntityId::Project(id) = id {
            Some(id)
        } else {
            None
        }
    });
    for token in fields
        .list("depends_on")
        .iter()
        .chain(fields.list("related_to"))
    {
        if let Some(target) = id.resolve(projects.clone(), &token.text) {
            let mut span = token.span.clone();
            if span.start_line != span.end_line {
                continue;
            }
            let quoted = usize::from(token.kind == crate::lexer::Kind::Text);
            span.end_byte -= quoted;
            span.end_col -= quoted;
            let name = token.text.rsplit(['.', ':']).next().unwrap();
            span.start_byte = span.end_byte - name.len();
            span.start_col = span.end_col - name.chars().count();
            references.push(SymbolReference {
                symbol_id: target.clone().into(),
                span,
            });
        }
    }
}

pub(super) fn policy_symbol(policy: &PolicyProjection) -> SymbolInfo {
    let (module, name) = policy.id.as_str().split_once("#policy:").unwrap();
    SymbolInfo {
        display_name: Some(policy.title.clone()),
        kind: SymbolKind::Policy,
        id: policy.id.clone().into(),
        module: ModuleId::new(module),
        symbol: name.into(),
        summary: policy.title.clone(),
        span: Some(Span {
            file: policy.file.clone(),
            start_byte: 0,
            end_byte: 0,
            start_line: 1,
            end_line: 1,
            start_col: 1,
            end_col: 1,
        }),
        scope: policy.scope.clone(),
    }
}
