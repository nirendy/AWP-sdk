mod citations;
mod locate;
mod modules;
mod record;
mod software;
pub(crate) use software::is_patch_file;

use crate::{
    ingest::{confidence, holds_records, yaml},
    position::span,
};
use awp_core::*;
pub(crate) use citations::Citations;
use citations::Cited;
use record::Record;
pub(crate) use record::strings;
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
                    || (name == "tenets" && matches!(stem, "base-tenets" | "proposed-tenets"))
                    || (name != "guards" && parts.next().is_some_and(|directory| directory == name))
            })
    };
    is_patch_file(relative) || ["tenets", "glossary", "guards"].into_iter().any(named)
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

pub(crate) fn import(seed: &mut WorkspaceSnapshot) -> Citations {
    let documented: BTreeSet<_> = seed.documents.iter().map(|item| &item.id).collect();
    let sources: Vec<_> = seed
        .files
        .iter()
        .filter(|source| !documented.contains(&source.id) && holds_records(source))
        .collect();
    let mut modules = modules::names(&sources);
    let mut documents = Vec::new();
    for source in sources {
        if let Some(root) = yaml(source, &mut seed.diagnostics)
            && let Some(module) = modules.remove(&source.id)
        {
            documents.push(Document {
                source,
                module,
                root,
            });
        }
    }
    let citations = Citations::new(&documents);
    let mut out = Import::default();
    for document in &documents {
        if is_patch_file(document.source.id.as_str().as_ref()) {
            software::import(
                document,
                &citations,
                &mut seed.software_patches,
                &mut out.diagnostics,
            );
            continue;
        }
        out.tenets(document, &citations);
        out.terms(document);
        out.guards(document, &citations);
    }
    seed.visions.extend(out.visions);
    seed.vision_parents.extend(out.vision_parents);
    seed.direct_premises.extend(out.direct_premises);
    seed.premises.extend(out.premises);
    seed.principles.extend(out.principles);
    seed.terms.extend(out.terms);
    seed.guards.extend(out.guards);
    seed.references.extend(out.references);
    seed.diagnostics.extend(out.diagnostics);
    citations
}

#[derive(Default)]
struct Import {
    visions: Vec<Vision>,
    direct_premises: BTreeMap<PrincipleId, Vec<PremiseId>>,
    vision_parents: BTreeMap<VisionId, Vec<AnyEntityId>>,
    premises: Vec<Premise>,
    principles: Vec<Principle>,
    terms: Vec<Term>,
    guards: Vec<Guard>,
    references: Vec<SymbolReference>,
    diagnostics: Vec<Diagnostic>,
}

impl Record<'_> {
    fn number(&self, key: &str) -> Option<u8> {
        self.value.get(key)?.as_u64()?.try_into().ok()
    }

    fn enforcement(&self, key: &str) -> Option<String> {
        let value = self
            .value
            .get(key)
            .or_else(|| self.value.get("enforcement")?.get(key))?;
        match value {
            Value::Number(n) => Some(n.to_string()),
            Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
            _ => None,
        }
    }

    fn status(&self) -> PremiseStatus {
        match self.text(&["status"]).as_deref() {
            Some("superseded") => PremiseStatus::Superseded,
            Some("falsified") => PremiseStatus::Falsified,
            Some("accepted") => PremiseStatus::Accepted,
            Some("experimental") => PremiseStatus::Experimental,
            Some("proposed") => PremiseStatus::Proposed,
            Some(status) if citations::is_withdrawn(status) => PremiseStatus::Deprecated,
            _ => PremiseStatus::Unspecified,
        }
    }
}

impl Import {
    fn confidence(&mut self, document: &Document<'_>, record: &Record<'_>) -> Option<u8> {
        confidence(record.value).unwrap_or_else(|code| {
            let range = record.range.clone();
            self.diagnostics.push(document.finding(range, code));
            None
        })
    }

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
            let priority = record.number("priority");
            let confidence = self.confidence(document, &record);
            let status = record.status();
            let mut parents = || {
                record
                    .list(citations::PARENTS)
                    .into_iter()
                    .filter_map(|citation| self.cite(document, &record, citations, citation))
                    .collect::<Vec<_>>()
            };
            match id {
                AnyEntityId::Vision(id) => {
                    let parents = parents();
                    if !parents.is_empty() {
                        self.vision_parents.insert(id.clone(), parents);
                    }
                    self.visions.push(Vision {
                        id,
                        symbol,
                        module,
                        statement,
                        review_by: record.text(&["review_by"]),
                        review_when: record.text(&["review_when"]),
                        status,
                        priority,
                        confidence,
                        owner: record.text(&["owner"]),
                        span,
                    });
                }
                AnyEntityId::Premise(id) => self.premises.push(Premise {
                    priority,
                    confidence,
                    id,
                    symbol,
                    module,
                    statement,
                    when_false: record.text(&["when_false", "review_when"]),
                    review_by: record.text(&["review_by"]),
                    review_when: record.text(&["review_when"]),
                    status,
                    owner: record.text(&["owner"]),
                    span,
                }),
                AnyEntityId::Principle(id) => {
                    let parents = parents();
                    let direct = parents
                        .iter()
                        .filter_map(|parent| match parent {
                            AnyEntityId::Premise(id) => Some(id.clone()),
                            _ => None,
                        })
                        .collect();
                    self.direct_premises.insert(id.clone(), direct);
                    self.principles.push(Principle {
                        from_visions: parents
                            .iter()
                            .filter_map(|id| match id {
                                AnyEntityId::Vision(id) => Some(id.clone()),
                                _ => None,
                            })
                            .collect(),
                        from_principles: principles(&parents),
                        priority,
                        confidence,
                        review_by: record.text(&["review_by"]),
                        review_when: record.text(&["review_when"]),
                        standalone: record
                            .value
                            .get("standalone")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                        status,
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
                related: record
                    .list(&["related"])
                    .into_iter()
                    .map(Into::into)
                    .collect(),
                imports: record
                    .list(&["imports"])
                    .into_iter()
                    .map(Into::into)
                    .collect(),
                status: record.text(&["status"]),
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
            let serves_tenets = self.tenets_cited(document, &record, citations, "serves");
            let tensions_tenets = self.tenets_cited(document, &record, citations, "tensions");
            let confidence = self.confidence(document, &record);
            self.guards.push(Guard {
                id,
                symbol: record.key.to_owned(),
                module: document.module.clone(),
                prevents,
                mode: record
                    .enforcement("mode")
                    .or_else(|| record.text(&["enforcement"]))
                    .unwrap_or_default()
                    .into(),
                status: record.status(),
                baseline: record.enforcement("baseline"),
                review_by: record.text(&["review_by"]),
                review_when: record.text(&["review_when"]),
                priority: record.number("priority"),
                confidence,
                runs_at: record.list(&["runs_at"]).join(", "),
                check: record.text(&["check"]),
                serves: principles(&serves_tenets),
                tensions: principles(&tensions_tenets),
                serves_tenets,
                tensions_tenets,
                span: span(document.source, record.range),
            });
        }
    }

    fn tenets_cited(
        &mut self,
        document: &Document<'_>,
        record: &Record<'_>,
        citations: &Citations,
        relation: &str,
    ) -> Vec<AnyEntityId> {
        let cited = record
            .value
            .get("tenets")
            .and_then(|tenets| tenets.get(relation))
            .map(strings)
            .unwrap_or_default();
        cited
            .into_iter()
            .filter_map(|citation| self.cite(document, record, citations, citation))
            .collect()
    }
}

fn principles(ids: &[AnyEntityId]) -> Vec<PrincipleId> {
    ids.iter()
        .filter_map(|id| match id {
            AnyEntityId::Principle(id) => Some(id.clone()),
            _ => None,
        })
        .collect()
}

type Index<T> = BTreeMap<FileId, T>;
type Visited = BTreeSet<(FileId, String)>;
