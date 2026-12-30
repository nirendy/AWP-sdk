use crate::{ingest::Markdown, position::span};
use awp_core::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

type Usages = BTreeMap<TermId, GlossaryUsages>;

struct Index<'a> {
    snapshot: &'a WorkspaceSnapshot,
    usages: Usages,
    words: Vec<String>,
    candidates: Vec<Vec<(&'a Term, bool)>>,
    edges: &'a mut BTreeSet<RelationEdge>,
}

pub(super) fn usages(snapshot: &WorkspaceSnapshot, edges: &mut BTreeSet<RelationEdge>) -> Usages {
    if snapshot.terms.is_empty() {
        return BTreeMap::new();
    }
    let mut words = BTreeMap::<_, Vec<_>>::new();
    for term in &snapshot.terms {
        for (word, avoid) in
            std::iter::once((&term.label, false)).chain(term.avoid.iter().map(|a| (a, true)))
        {
            let entry = words.entry(word.trim().to_lowercase()).or_default();
            if !entry.contains(&(term, avoid)) {
                entry.push((term, avoid));
            }
        }
    }
    let (words, candidates) = words.into_iter().unzip();
    let mut index = Index {
        snapshot,
        usages: snapshot
            .terms
            .iter()
            .map(|t| (t.id.clone(), GlossaryUsages::default()))
            .collect(),
        words,
        candidates,
        edges,
    };
    for term in &snapshot.terms {
        for (names, kind) in [
            (&term.related, RelationKind::Related),
            (&term.imports, RelationKind::Imports),
        ] {
            for name in names {
                let mut candidates: Vec<_> = snapshot
                    .terms
                    .iter()
                    .filter(|t| {
                        if name.contains('#') {
                            return t.id.as_str() == name;
                        }
                        let (module, local) = name
                            .rsplit_once('.')
                            .map_or((None, name.as_str()), |(m, s)| (Some(m), s));
                        module.is_none_or(|m| t.module.as_str() == m)
                            && (kebab_slug(&t.symbol) == kebab_slug(local)
                                || t.label.eq_ignore_ascii_case(local))
                    })
                    .collect();
                if candidates.iter().any(|t| t.module == term.module) {
                    candidates.retain(|t| t.module == term.module);
                }
                for target in &candidates {
                    if target.id == term.id {
                        continue;
                    }
                    let usage = GlossaryUsage {
                        source: Some(term.id.clone().into()),
                        span: term.span.clone(),
                        text: name.clone(),
                    };
                    if candidates.len() == 1 {
                        index.link(&target.id, kind, usage)
                    } else {
                        index
                            .usages
                            .get_mut(&target.id)
                            .unwrap()
                            .unclear_matches
                            .push(usage)
                    }
                }
            }
        }
    }
    index.collect();
    for groups in index.usages.values_mut() {
        for hits in [
            &mut groups.explicit_links,
            &mut groups.preferred_mentions,
            &mut groups.avoided_hits,
            &mut groups.unclear_matches,
        ] {
            hits.sort_by(|a, b| {
                (&a.span.file, a.span.start_byte, &a.source, &a.text).cmp(&(
                    &b.span.file,
                    b.span.start_byte,
                    &b.source,
                    &b.text,
                ))
            });
            hits.dedup();
        }
    }
    index.usages
}

impl Index<'_> {
    fn link(&mut self, id: &TermId, kind: RelationKind, usage: GlossaryUsage) {
        if let Some(source) = &usage.source {
            let to = AnyEntityId::from(id.clone());
            if *source == to {
                return;
            }
            self.edges.insert(RelationEdge {
                from: source.clone(),
                kind,
                to,
            });
        }
        if let Some(groups) = self.usages.get_mut(id) {
            groups.explicit_links.push(usage)
        }
    }

    fn collect(&mut self) {
        let s = self.snapshot;
        let mut declarations = Vec::<(AnyEntityId, &Span)>::new();
        macro_rules! records {
            ($items:ident,$item:ident,$texts:expr) => {
                for $item in &s.$items {
                    let id = AnyEntityId::from($item.id.clone());
                    let location = &$item.span;
                    declarations.push((id.clone(), location));
                    let mut taken = Vec::new();
                    for text in $texts {
                        self.scan(Some(id.clone()), (location, &mut taken), text);
                    }
                }
            };
        }
        records!(visions, v, [&v.statement]);
        records!(premises, p, [&p.statement]);
        records!(
            principles,
            p,
            std::iter::once(&p.rule).chain(&p.prefers).chain(&p.over)
        );
        records!(guards, g, [&g.prevents]);
        records!(
            decisions,
            d,
            std::iter::once(&d.summary)
                .chain(d.span.file.as_str().ends_with(".awp").then_some(&d.title))
        );
        records!(
            skills,
            k,
            std::iter::once(&k.trigger)
                .chain((k.title != k.symbol).then_some(&k.title))
                .chain(&k.description)
                .chain(&k.goal)
                .chain(&k.body)
                .chain(&k.escalations)
                .chain(
                    k.phases
                        .iter()
                        .flat_map(|p| std::iter::once(&p.instruction).chain(&p.exit_gate))
                )
                .chain(
                    k.notes
                        .iter()
                        .flat_map(|n| std::iter::once(&n.title).chain(&n.lines))
                )
                .chain(k.routes.iter().map(|r| &r.when))
        );
        records!(
            workflows,
            w,
            (w.title != w.symbol)
                .then_some(&w.title)
                .into_iter()
                .chain(&w.goal)
                .chain(
                    w.steps
                        .iter()
                        .flat_map(|step| std::iter::once(&step.title).chain(&step.note))
                )
        );
        for reference in &s.references {
            let AnyEntityId::Term(id) = &reference.symbol_id else {
                continue;
            };
            let at = &reference.span;
            if s.terms.iter().any(|t| {
                t.id == *id && t.span.file == at.file && t.span.contains_byte(at.start_byte)
            }) {
                continue;
            }
            let source = declarations
                .iter()
                .find(|(_, d)| d.file == at.file && d.contains_byte(at.start_byte))
                .map(|(id, _)| id.clone());
            self.link(
                id,
                RelationKind::Glossary,
                GlossaryUsage {
                    source,
                    span: at.clone(),
                    text: id.to_string(),
                },
            );
        }
        for doc in &s.documents {
            if !doc.id.as_str().ends_with(".md") || doc.kind == DocumentKind::SkillMarkdown {
                continue;
            }
            let Some(file) = s.file(&doc.id) else {
                continue;
            };
            let source = declarations
                .iter()
                .find(|(_, d)| d.file == doc.id)
                .map(|(id, _)| id.clone());
            let body = Markdown::split(&file.content).body;
            let offset = file.content.trim_end().len() - body.len();
            let location = span(file, offset..offset + body.len());
            self.scan(source, (&location, &mut Vec::new()), body);
        }
    }

    fn scan(
        &mut self,
        source: Option<AnyEntityId>,
        (location, taken): (&Span, &mut Vec<Range<usize>>),
        text: &str,
    ) {
        if text.is_empty() {
            return;
        }
        let s = self.snapshot;
        let file = s.file(&location.file);
        let raw = file.and_then(|f| f.content.get(location.start_byte..location.end_byte));
        let place = raw.and_then(|raw| own_place(raw, text, taken));
        taken.extend(place.clone());
        let offset = place.map(|place| location.start_byte + place.start);
        let usage = |range: Range<usize>| GlossaryUsage {
            source: source.clone(),
            span: match (file, offset) {
                (Some(f), Some(n)) => span(f, n + range.start..n + range.end),
                _ => location.clone(),
            },
            text: text[range].into(),
        };
        let mut explicit = Vec::new();
        if text.contains("#term:") {
            for term in &s.terms {
                for (start, id) in text.match_indices(term.id.as_str()) {
                    let end = start + id.len();
                    let part = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.');
                    if text[..start].ends_with(part)
                        || text[end..]
                            .starts_with(|c: char| c.is_alphanumeric() || matches!(c, '-' | '_'))
                    {
                        continue;
                    }
                    self.link(&term.id, RelationKind::Glossary, usage(start..end));
                    explicit.push(start..end);
                }
            }
        }
        for (n, range) in awp_lang::whole_word_ranges(text, &self.words) {
            if explicit.iter().any(|r| r.contains(&range.start)) {
                continue;
            }
            let visible: Vec<_> = self.candidates[n]
                .iter()
                .filter(|(term, _)| {
                    s.file(&term.span.file).is_none_or(|t| {
                        matches!(t.scope, Scope::Global | Scope::Workspace)
                            || file.is_some_and(|f| f.scope == t.scope)
                    })
                })
                .collect();
            for (term, avoid) in &visible {
                let groups = self.usages.get_mut(&term.id).unwrap();
                let group = if visible.len() > 1 {
                    &mut groups.unclear_matches
                } else if *avoid {
                    &mut groups.avoided_hits
                } else {
                    &mut groups.preferred_mentions
                };
                group.push(usage(range.clone()));
            }
        }
    }
}

fn is_whole_value(raw: &str, place: &Range<usize>) -> bool {
    let (before, after) = (&raw[..place.start], &raw[place.end..]);
    let is_quoted = |quote: char| before.ends_with(quote) && after.starts_with(quote);
    let is_plain = [": ", "- "].iter().any(|start| before.ends_with(start))
        && (after.is_empty() || after.starts_with(['\r', '\n', ',', '}', ']']));
    is_quoted('"') || is_quoted('\'') || is_plain
}

fn own_place(raw: &str, text: &str, taken: &[Range<usize>]) -> Option<Range<usize>> {
    let places = raw.match_indices(text);
    let places = places.map(|(start, _)| start..start + text.len());
    let is_free = |place: &Range<usize>| {
        let mut taken = taken.iter();
        taken.all(|other| place.end <= other.start || other.end <= place.start)
    };
    let mut free = places.filter(is_free).peekable();
    let first = free.peek().cloned();
    free.find(|place| is_whole_value(raw, place)).or(first)
}
