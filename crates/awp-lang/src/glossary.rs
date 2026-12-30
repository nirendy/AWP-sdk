use crate::lexer::unescape;
use awp_core::*;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn subspan(span: &Span, raw: &str, start: usize, end: usize) -> Span {
    let position = |offset| {
        let prefix = &raw[..offset];
        let lines = prefix.matches('\n').count();
        let column = match prefix.rsplit_once('\n') {
            Some((_, last)) => last.chars().count() + 1,
            None => span.start_col + prefix.chars().count(),
        };
        (span.start_line + lines, column)
    };
    let (start_line, start_col) = position(start);
    let (end_line, end_col) = position(end);
    Span {
        file: span.file.clone(),
        start_byte: span.start_byte + start,
        end_byte: span.start_byte + end,
        start_line,
        start_col,
        end_line,
        end_col,
    }
}

struct Folded {
    text: String,
    offsets: Vec<usize>,
}

impl Folded {
    fn new(chars: impl Iterator<Item = (usize, char)>, end: usize) -> Self {
        let mut text = String::new();
        let mut offsets = Vec::new();
        for (offset, c) in chars {
            text.extend(c.to_lowercase());
            offsets.resize(text.len(), offset);
        }
        offsets.push(end);
        Self { text, offsets }
    }

    fn literal(raw: &str) -> Self {
        if raw.starts_with("\"\"\"") {
            let inner = &raw[3..raw.len() - 3];
            Self::new(inner.char_indices().map(|(i, c)| (i + 3, c)), raw.len() - 3)
        } else {
            let inner = &raw[1..raw.len() - 1];
            Self::new(unescape(inner).map(|(i, c)| (i + 1, c)), raw.len() - 1)
        }
    }

    fn is_whole(&self, start: usize, end: usize) -> bool {
        let word = |c: char| c == '_' || c.is_alphanumeric();
        !self.text[..start].ends_with(word)
            && !self.text[end..].starts_with(word)
            && (start == 0 || self.offsets[start] != self.offsets[start - 1])
            && self.offsets[end - 1] != self.offsets[end]
    }
}

#[derive(Default)]
pub(crate) struct Prose {
    literals: Vec<Span>,
    imported: Vec<Span>,
}

impl Prose {
    pub fn add(&mut self, spans: Vec<Span>) {
        self.literals.extend(spans);
    }

    pub fn seeded(snapshot: &WorkspaceSnapshot) -> Self {
        let mut prose = Self::default();
        let files: BTreeMap<_, _> = snapshot.files.iter().map(|file| (&file.id, file)).collect();
        let mut include = |span: &Span, text: &str| {
            if !text.is_empty()
                && let Some(file) = files.get(&span.file)
                && let Some(raw) = file.content.get(span.start_byte..span.end_byte)
                && let Some(start) = raw.find(text)
            {
                prose
                    .imported
                    .push(subspan(span, raw, start, start + text.len()));
            }
        };
        for principle in &snapshot.principles {
            include(&principle.span, &principle.rule);
            if let Some(prefers) = &principle.prefers {
                include(&principle.span, prefers);
            }
            if principle.frame == FramingMode::Balanced
                && let Some(over) = &principle.over
            {
                include(&principle.span, over);
            }
        }
        for skill in &snapshot.skills {
            include(&skill.span, &skill.title);
            include(&skill.span, &skill.trigger);
            for text in skill
                .description
                .iter()
                .chain(&skill.goal)
                .chain(&skill.body)
                .chain(&skill.escalations)
            {
                include(&skill.span, text);
            }
            for route in &skill.routes {
                include(&route.span, &route.when);
            }
            for note in &skill.notes {
                include(&note.span, &note.title);
                for line in &note.lines {
                    include(&note.span, line);
                }
            }
            for phase in &skill.phases {
                include(&phase.span, &phase.instruction);
                if let Some(exit) = &phase.exit_gate {
                    include(&phase.span, exit);
                }
            }
        }
        for flow in &snapshot.workflows {
            if !flow.span.file.as_str().ends_with(".awp") {
                continue;
            }
            include(&flow.span, &flow.title);
            if let Some(goal) = &flow.goal {
                include(&flow.span, goal);
            }
            for step in &flow.steps {
                include(&step.span, &step.title);
            }
        }
        prose
    }

    pub fn lint(self, snapshot: &WorkspaceSnapshot) -> Vec<Diagnostic> {
        let files: BTreeMap<_, _> = snapshot.files.iter().map(|file| (&file.id, file)).collect();
        let mut shared = BTreeSet::new();
        let mut scoped = BTreeMap::new();
        let mut shared_labels = BTreeSet::new();
        let mut scoped_labels = BTreeMap::<_, BTreeSet<String>>::new();
        for term in &snapshot.terms {
            if term.status.as_deref().is_some_and(|s| {
                matches!(
                    s.trim().to_ascii_lowercase().as_str(),
                    "proposed"
                        | "draft"
                        | "candidate"
                        | "deprecated"
                        | "retired"
                        | "superseded"
                        | "withdrawn"
                )
            }) {
                continue;
            }
            let scope = files
                .get(&term.span.file)
                .map(|file| &file.scope)
                .unwrap_or(&Scope::Workspace);
            let labels = match scope {
                Scope::Global | Scope::Workspace => &mut shared_labels,
                _ => scoped_labels.entry(scope).or_default(),
            };
            labels.insert(term.label.to_lowercase());
            let terms = match scope {
                Scope::Global | Scope::Workspace => &mut shared,
                _ => scoped.entry(scope).or_default(),
            };
            terms.extend(
                term.avoid
                    .iter()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| (s.to_lowercase(), s, &term.label, &term.id)),
            );
        }
        let mut diagnostics = Vec::new();
        let empty = BTreeSet::new();
        let literals = self.literals.iter().map(|span| (span, true));
        let imported = self.imported.iter().map(|span| (span, false));
        for (span, quoted) in literals.chain(imported) {
            let Some(file) = files.get(&span.file) else {
                continue;
            };
            let local = scoped.get(&file.scope).unwrap_or(&empty);
            if shared.is_empty() && local.is_empty() {
                continue;
            }
            let raw = &file.content[span.start_byte..span.end_byte];
            let escape = quoted && !raw.starts_with("\"\"\"");
            let folded = if quoted {
                Folded::literal(raw)
            } else {
                Folded::new(raw.char_indices(), raw.len())
            };
            for (pattern, avoided, preferred, term_id) in shared.union(local) {
                if shared_labels.contains(pattern)
                    || scoped_labels
                        .get(&file.scope)
                        .is_some_and(|labels| labels.contains(pattern))
                {
                    continue;
                }
                for (start, _) in folded.text.match_indices(pattern) {
                    let end = start + pattern.len();
                    if !folded.is_whole(start, end) {
                        continue;
                    }
                    let span = subspan(span, raw, folded.offsets[start], folded.offsets[end]);
                    diagnostics.push(Diagnostic {
                        code: DiagnosticCode::GlossaryAvoidTerm {
                            term_id: (*term_id).clone(),
                            avoided: (*avoided).clone(),
                            preferred: (*preferred).clone(),
                        },
                        severity: DiagnosticSeverity::Warning,
                        quick_fix: Some(QuickFix {
                            span: span.clone(),
                            replacement: if escape {
                                preferred
                                    .replace('\\', "\\\\")
                                    .replace('"', "\\\"")
                                    .replace('\n', "\\n")
                                    .replace('\t', "\\t")
                            } else {
                                (*preferred).clone()
                            },
                            kind: QuickFixKind::ReplaceAvoidTerm {
                                preferred: (*preferred).clone(),
                            },
                        }),
                        span,
                    });
                }
            }
        }
        diagnostics
    }
}

pub fn whole_word_ranges(text: &str, words: &[String]) -> Vec<(usize, std::ops::Range<usize>)> {
    let folded = Folded::new(text.char_indices(), text.len());
    let mut matches = Vec::new();
    for (index, word) in words.iter().enumerate() {
        if word.is_empty() {
            continue;
        }
        for (start, _) in folded.text.match_indices(word) {
            let end = start + word.len();
            if folded.is_whole(start, end) {
                matches.push((index, folded.offsets[start]..folded.offsets[end]));
            }
        }
    }
    matches
}
