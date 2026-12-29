mod citations;
mod locate;
mod modules;
mod record;

use crate::{load::is_imported, position::span};
use awp_core::*;
use citations::{Citations, Cited};
use record::Record;
use serde_yaml_ng::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    path::Path,
};

const TERM_KEY: &str = "term";
const GUARD_KEY: &str = "id";

pub(crate) fn is_record(relative: &Path) -> bool {
    let named = |name: &str| {
        let mut parts = relative.iter().rev();
        let file = parts.next().and_then(|part| part.to_str());
        file.and_then(|file| file.strip_suffix(".yaml").or(file.strip_suffix(".yml")))
            .is_some_and(|stem| {
                stem == name
                    || (name != "guards" && parts.next().is_some_and(|directory| directory == name))
            })
    };
    ["tenets", "glossary", "guards"].into_iter().any(named)
}

pub(crate) fn soften_ungrounded(snapshot: &mut WorkspaceSnapshot) {
    for diagnostic in &mut snapshot.diagnostics {
        if diagnostic.severity == DiagnosticSeverity::Error
            && matches!(diagnostic.code, DiagnosticCode::UngroundedPrinciple { .. })
            && is_imported(&diagnostic.span.file)
        {
            diagnostic.severity = DiagnosticSeverity::Warning;
            snapshot.stats.error_count -= 1;
            snapshot.stats.warning_count += 1;
        }
    }
}

struct Document<'a> {
    source: &'a SourceFile,
    module: ModuleId,
    root: Value,
}

impl Document<'_> {
    fn records(&self, section: &str, key: &str) -> Vec<Record<'_>> {
        Record::all(&self.root, &self.source.content, section, key)
    }

    fn finding(&self, range: Range<usize>, code: DiagnosticCode) -> Diagnostic {
        Diagnostic {
            code,
            severity: DiagnosticSeverity::Warning,
            span: span(self.source, range),
            quick_fix: None,
        }
    }

    fn incomplete(&self, record: &Record<'_>, field: &str) -> Diagnostic {
        self.finding(
            record.range.clone(),
            DiagnosticCode::SyntaxError {
                detail: format!("Skipped {:?}. It needs {field}.", record.key),
            },
        )
    }
}

pub(crate) fn import(seed: &mut WorkspaceSnapshot) {
    let sources: Vec<_> = seed
        .files
        .iter()
        .filter(|source| is_imported(&source.id))
        .collect();
    let mut modules = modules::names(sources.iter().map(|source| &source.id));
    let mut documents = Vec::new();
    for source in sources {
        match serde_yaml_ng::from_str(&source.content) {
            Ok(root) => documents.extend(modules.remove(&source.id).map(|module| Document {
                source,
                module,
                root,
            })),
            Err(error) => seed.diagnostics.push(unreadable(source, &error)),
        }
    }
    let citations = Citations::new(&documents);
    let mut out = Import::default();
    for document in &documents {
        out.tenets(document, &citations);
        out.terms(document);
        out.guards(document, &citations);
    }
    seed.premises.extend(out.premises);
    seed.principles.extend(out.principles);
    seed.terms.extend(out.terms);
    seed.guards.extend(out.guards);
    seed.references.extend(out.references);
    seed.diagnostics.extend(out.diagnostics);
}

fn unreadable(source: &SourceFile, error: &serde_yaml_ng::Error) -> Diagnostic {
    let at = error
        .location()
        .map_or(0, |location| location.index())
        .min(source.content.len());
    let start = (0..=at)
        .rev()
        .find(|&offset| source.content.is_char_boundary(offset))
        .unwrap_or_default();
    Diagnostic {
        code: DiagnosticCode::SyntaxError {
            detail: error.to_string(),
        },
        severity: DiagnosticSeverity::Error,
        span: span(source, start..start),
        quick_fix: None,
    }
}

#[derive(Default)]
struct Import {
    premises: Vec<Premise>,
    principles: Vec<Principle>,
    terms: Vec<Term>,
    guards: Vec<Guard>,
    references: Vec<SymbolReference>,
    diagnostics: Vec<Diagnostic>,
}

impl Import {
    fn tenets(&mut self, document: &Document<'_>, citations: &Citations) {
        for record in document.records("tenets", GUARD_KEY) {
            let Some(id) = citations::tenet_id(&document.module, &record) else {
                continue;
            };
            let Some(statement) = record.text(&["text", "statement", "rule"]) else {
                self.diagnostics.push(document.incomplete(&record, "text"));
                continue;
            };
            let symbol = citations::slug(record.key).to_owned();
            let span = span(document.source, record.range.clone());
            let module = document.module.clone();
            match id {
                AnyEntityId::Premise(id) => self.premises.push(Premise {
                    id,
                    symbol,
                    module,
                    statement,
                    when_false: record.text(&["when_false", "review_when"]),
                    status: match record.text(&["status"]).as_deref() {
                        Some("proposed") => PremiseStatus::Proposed,
                        Some(status) if citations::is_withdrawn(status) => {
                            PremiseStatus::Deprecated
                        }
                        _ => PremiseStatus::Accepted,
                    },
                    owner: record.text(&["owner"]),
                    span,
                }),
                AnyEntityId::Principle(id) => {
                    for citation in record.list(citations::PARENTS) {
                        self.cite(document, &record, citations, citation);
                    }
                    self.principles.push(Principle {
                        from: citations.premises(&document.source.id, record.key),
                        id,
                        symbol,
                        module,
                        rule: statement,
                        grounding: match record.text(&["grounding"]).as_deref() {
                            Some("any") => GroundingMode::Any,
                            _ => GroundingMode::All,
                        },
                        prefers: record.text(&["prefers"]),
                        over: record.text(&["over"]),
                        frame: FramingMode::Balanced,
                        reference: None,
                        span,
                    });
                }
                _ => {}
            }
        }
    }

    fn cite(
        &mut self,
        document: &Document<'_>,
        record: &Record<'_>,
        citations: &Citations,
        citation: &str,
    ) -> Option<AnyEntityId> {
        let content = &document.source.content;
        let start = record.range.start;
        let key = start + content[record.range.clone()].find('\n').unwrap_or_default();
        let range = content[key..record.range.end]
            .match_indices(citation)
            .map(|(offset, _)| key + offset + citation.len())
            .find(|&end| !content[end..].starts_with(|c: char| c == '-' || c.is_alphanumeric()))
            .map_or(record.range.clone(), |end| {
                end - citations::slug(citation).len()..end
            });
        match citations.resolve(&document.source.id, citation) {
            Some(Cited { id, .. }) => {
                self.references.push(SymbolReference {
                    symbol_id: id.clone(),
                    span: span(document.source, range),
                });
                Some(id.clone())
            }
            None => {
                self.diagnostics.push(document.finding(
                    range,
                    DiagnosticCode::UnresolvedSymbol {
                        symbol: citation.to_owned(),
                    },
                ));
                None
            }
        }
    }

    fn terms(&mut self, document: &Document<'_>) {
        for record in document.records("terms", TERM_KEY) {
            let Ok(id) = TermId::from_symbol(&document.module, record.key) else {
                self.diagnostics
                    .push(document.incomplete(&record, TERM_KEY));
                continue;
            };
            let Some(definition) = record.text(&["definition"]) else {
                self.diagnostics
                    .push(document.incomplete(&record, "definition"));
                continue;
            };
            self.terms.push(Term {
                id,
                symbol: record.key.to_owned(),
                module: document.module.clone(),
                label: record.key.to_owned(),
                definition,
                avoid: record
                    .list(&["avoid"])
                    .into_iter()
                    .map(Into::into)
                    .collect(),
                span: span(document.source, record.range),
            });
        }
    }

    fn guards(&mut self, document: &Document<'_>, citations: &Citations) {
        for record in document.records("guards", GUARD_KEY) {
            let Ok(id) = GuardId::from_symbol(&document.module, record.key) else {
                self.diagnostics
                    .push(document.incomplete(&record, GUARD_KEY));
                continue;
            };
            let Some(prevents) = record.text(&["prevents"]) else {
                self.diagnostics
                    .push(document.incomplete(&record, "prevents"));
                continue;
            };
            let serves = self.principles_cited(document, &record, citations, "serves");
            let tensions = self.principles_cited(document, &record, citations, "tensions");
            self.guards.push(Guard {
                id,
                symbol: record.key.to_owned(),
                module: document.module.clone(),
                prevents,
                mode: match record.text(&["mode"]).as_deref() {
                    Some("block" | "enforce" | "ratchet") => GuardMode::Block,
                    Some("audit") => GuardMode::Audit,
                    _ => GuardMode::Warn,
                },
                runs_at: record.list(&["runs_at"]).join(", "),
                check: record.text(&["check"]),
                serves,
                tensions,
                span: span(document.source, record.range),
            });
        }
    }

    fn principles_cited(
        &mut self,
        document: &Document<'_>,
        record: &Record<'_>,
        citations: &Citations,
        relation: &str,
    ) -> Vec<PrincipleId> {
        let cited = record
            .value
            .get("tenets")
            .and_then(|tenets| tenets.get(relation))
            .map(record::strings)
            .unwrap_or_default();
        let mut principles = Vec::new();
        for citation in cited {
            match self.cite(document, record, citations, citation) {
                Some(AnyEntityId::Principle(id)) => principles.push(id),
                Some(other) => self.diagnostics.push(document.finding(
                    record.range.clone(),
                    DiagnosticCode::WrongSymbolKind {
                        symbol: citation.to_owned(),
                        expected: SymbolKind::Principle,
                        actual: other.kind(),
                    },
                )),
                None => {}
            }
        }
        principles
    }
}

type Index<T> = BTreeMap<FileId, T>;
type Visited = BTreeSet<(FileId, String)>;
