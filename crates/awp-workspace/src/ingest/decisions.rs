use super::{markdown_skill::Markdown, read};
use crate::{position::span, vault::Citations};
use awp_core::*;
use serde_yaml_ng::Value;
use std::collections::BTreeMap;

pub(super) fn import(
    documents: &[RuleDocument],
    files: &BTreeMap<&FileId, &SourceFile>,
    citations: &Citations,
    decisions: &mut Vec<Decision>,
    references: &mut Vec<SymbolReference>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for doc in documents
        .iter()
        .filter(|d| d.kind == DocumentKind::Decision)
    {
        let source = files[&doc.id];
        let Some(module) = read::module(&doc.scope) else {
            continue;
        };
        let markdown = Markdown::split(&source.content);
        let Some(range) = markdown.front else {
            if source
                .content
                .lines()
                .next()
                .is_some_and(|s| s.trim() == "---")
            {
                diagnostics.push(read::warning(
                    source,
                    0..0,
                    DiagnosticCode::SyntaxError {
                        detail: "Unclosed decision frontmatter".into(),
                    },
                ));
            }
            continue;
        };
        let front = match serde_yaml_ng::from_str::<Value>(&source.content[range.clone()]) {
            Ok(value) if value.is_mapping() => value,
            Ok(_) => continue,
            Err(error) => {
                diagnostics.push(read::warning(
                    source,
                    range,
                    DiagnosticCode::SyntaxError {
                        detail: error.to_string(),
                    },
                ));
                continue;
            }
        };
        if ![
            "node_id",
            "area",
            "status",
            "summary",
            "tenets",
            "upstream",
            "review_trigger",
            "review_by",
            "confidence",
            "priority",
        ]
        .iter()
        .any(|key| front.get(key).is_some())
        {
            continue;
        }
        let name = read::file_name(&doc.id).trim_end_matches(".md");
        let area = read::text(&front, &["area"]);
        let folder = doc
            .relative_path
            .rsplit_once("/decisions/")
            .and_then(|(_, path)| path.rsplit_once('/').map(|(dir, _)| dir));
        let fallback = area.or(folder).map(|area| format!("{area}-{name}"));
        let symbol = read::text(&front, &["node_id"])
            .or(fallback.as_deref())
            .unwrap_or(name);
        let Ok(id) = DecisionId::from_symbol(&module, symbol) else {
            continue;
        };
        let confidence = read::confidence(&front).unwrap_or_else(|code| {
            diagnostics.push(read::warning(source, range.clone(), code));
            None
        });
        let mut links = |key: &str| {
            let mut links = Vec::new();
            let Some(tenets) = front.get("tenets") else {
                return links;
            };
            for token in read::strings(tenets, key) {
                let end = source.content[range.clone()]
                    .find(&token)
                    .map(|i| range.start + i + token.len())
                    .unwrap_or(range.start);
                let len = token.rsplit(['#', ':']).next().unwrap_or_default().len();
                let at = end.saturating_sub(len).max(range.start)..end;
                if let Some(id) = citations.decision_tenet(&source.id, &token) {
                    references.push(SymbolReference {
                        symbol_id: id.clone(),
                        span: span(source, at),
                    });
                    links.push(id);
                } else {
                    diagnostics.push(read::warning(
                        source,
                        at,
                        DiagnosticCode::UnresolvedSymbol { symbol: token },
                    ));
                }
            }
            links
        };
        let spec = FileId::new(format!(
            "{}.spec.md",
            doc.id.as_str().trim_end_matches(".md")
        ));
        let priority = front.get("priority").and_then(Value::as_u64);
        decisions.push(Decision {
            priority: priority.and_then(|value| u8::try_from(value).ok()),
            confidence,
            review_by: read::text(&front, &["review_by"]).map(Into::into),
            id,
            symbol: symbol.into(),
            module,
            title: doc.title.clone(),
            area: area.unwrap_or_default().into(),
            status: match read::text(&front, &["status"]) {
                Some("proposed" | "draft") => DecisionStatus::Proposed,
                Some("deprecated" | "retired" | "rejected") => DecisionStatus::Deprecated,
                Some("superseded") => DecisionStatus::Superseded,
                Some("accepted") => DecisionStatus::Accepted,
                Some("experimental") => DecisionStatus::Experimental,
                _ => DecisionStatus::Unspecified,
            },
            summary: read::text(&front, &["summary"]).unwrap_or_default().into(),
            review_trigger: read::text(&front, &["review_trigger"]).map(Into::into),
            serves: links("serves"),
            tensions: links("tensions"),
            upstream: read::strings(&front, "upstream"),
            spec_file: files.contains_key(&spec).then_some(spec),
            body_lines: markdown.body.lines().count(),
            span: span(source, range),
        });
    }
}

pub(super) fn upstream_references(
    snapshot: &WorkspaceSnapshot,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<SymbolReference> {
    let mut references = Vec::new();
    for decision in &snapshot.decisions {
        let Some(source) = snapshot.file(&decision.span.file) else {
            continue;
        };
        for name in &decision.upstream {
            let at = source.content[decision.span.start_byte..decision.span.end_byte]
                .find(name)
                .map(|offset| decision.span.start_byte + offset)
                .map_or(
                    decision.span.start_byte..decision.span.start_byte,
                    |start| start..start + name.len(),
                );
            if let Some(other) = snapshot.decision_named(&decision.module, name) {
                references.push(SymbolReference {
                    symbol_id: other.id.clone().into(),
                    span: span(source, at),
                });
            } else {
                diagnostics.push(read::warning(
                    source,
                    at,
                    DiagnosticCode::UnresolvedSymbol {
                        symbol: name.clone(),
                    },
                ));
            }
        }
    }
    references
}
