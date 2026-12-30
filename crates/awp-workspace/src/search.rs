use awp_core::{FileId, SourceId, WorkspaceSnapshot};
use serde::Serialize;
use std::ops::Range;

#[derive(Debug, Clone, Default)]
pub struct ContentSearchQuery {
    pub query: String,
    pub case_sensitive: bool,
    pub source: Option<SourceId>,
    pub path_contains: Option<String>,
    pub glob: Option<String>,
    pub wildcard: bool,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ContentSearchReport {
    pub files: Vec<ContentFileHits>,
    pub total_matches: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContentFileHits {
    pub file: FileId,
    pub source: Option<SourceId>,
    pub hits: Vec<ContentHit>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContentHit {
    pub line: usize,
    pub byte_range: Range<usize>,
    pub snippet: String,
    pub match_offset: usize,
    pub match_len: usize,
}

pub fn search_content(
    snapshot: &WorkspaceSnapshot,
    query: &ContentSearchQuery,
) -> ContentSearchReport {
    let mut report = ContentSearchReport::default();
    if query.query.is_empty() {
        return report;
    }
    let limit = query.limit.unwrap_or(1000);
    let fold = |s: &str| {
        if query.case_sensitive {
            s.to_owned()
        } else {
            s.chars().flat_map(char::to_lowercase).collect()
        }
    };
    let needle = fold(&query.query);
    let filter = query.path_contains.as_deref().map(fold);
    let glob = query.glob.as_deref().map(fold);
    for file in &snapshot.files {
        let source = file.origin.source_id().or_else(|| {
            snapshot
                .remote_sources
                .iter()
                .find(|s| {
                    snapshot.remote_sources.len() == 1
                        || file
                            .id
                            .as_str()
                            .strip_prefix(s.id.as_str())
                            .is_some_and(|rest| rest.starts_with('/'))
                })
                .map(|s| &s.id)
        });
        if query.source.is_some() && query.source.as_ref() != source {
            continue;
        }
        let path = fold(file.id.as_str());
        if filter.as_ref().is_some_and(|f| !path.contains(f))
            || glob.as_ref().is_some_and(|g| !path_matches(&path, g))
        {
            continue;
        }
        let mut hits = Vec::new();
        let mut base = 0;
        for (index, raw) in file.content.split_inclusive('\n').enumerate() {
            let line = raw.trim_end_matches(['\r', '\n']);
            let mut record = |r: Range<usize>| {
                report.total_matches += 1;
                if report.total_matches > limit {
                    report.truncated = true;
                    return;
                }
                let start = line.ceil_char_boundary(r.start.saturating_sub(80));
                let end = line.floor_char_boundary((r.end + 80).min(line.len()));
                hits.push(ContentHit {
                    line: index + 1,
                    byte_range: base + r.start..base + r.end,
                    snippet: line[start..end].into(),
                    match_offset: r.start - start,
                    match_len: r.len(),
                });
            };
            if query.wildcard {
                wildcard_ranges(line, &query.query, query.case_sensitive, &mut record);
            } else if query.case_sensitive {
                for (start, s) in line.match_indices(&needle) {
                    record(start..start + s.len());
                }
            } else {
                let folded = fold(line);
                let mapping = (!line.is_ascii()).then(|| {
                    line.char_indices()
                        .flat_map(|(i, c)| {
                            c.to_lowercase().flat_map(move |ch| {
                                std::iter::repeat_n(i..i + c.len_utf8(), ch.len_utf8())
                            })
                        })
                        .collect::<Vec<_>>()
                });
                for (start, s) in folded.match_indices(&needle) {
                    let end = start + s.len();
                    record(
                        mapping
                            .as_ref()
                            .map_or(start..end, |m| m[start].start..m[end - 1].end),
                    );
                }
            }
            base += raw.len();
        }
        if !hits.is_empty() {
            report.files.push(ContentFileHits {
                file: file.id.clone(),
                source: source.cloned(),
                hits,
            });
        }
    }
    report
}

fn end_positions(
    text: &[(usize, char)],
    pattern: &str,
    sensitive: bool,
    anchored: bool,
) -> Vec<Option<usize>> {
    let n = text.len();
    let mut ends: Vec<_> = (0..=n)
        .map(|i| (!anchored || i == n).then_some(i))
        .collect();
    for token in pattern.chars().rev() {
        if token == '*' {
            for i in (0..n).rev() {
                ends[i] = ends[i + 1].or(ends[i]);
            }
        } else {
            for (i, &(_, c)) in text.iter().enumerate() {
                ends[i] = if token == '?'
                    || token == c
                    || !sensitive && token.to_lowercase().eq(c.to_lowercase())
                {
                    ends[i + 1]
                } else {
                    None
                };
            }
            ends[n] = None;
        }
    }
    ends
}

fn path_matches(path: &str, pattern: &str) -> bool {
    let text: Vec<_> = path.char_indices().collect();
    end_positions(&text, pattern, true, true)[0].is_some()
        || pattern
            .strip_prefix("**/")
            .is_some_and(|rest| end_positions(&text, rest, true, true)[0].is_some())
}

fn wildcard_ranges(
    line: &str,
    pattern: &str,
    sensitive: bool,
    mut record: impl FnMut(Range<usize>),
) {
    let text: Vec<_> = line.char_indices().collect();
    let ends = end_positions(&text, pattern, sensitive, false);
    let mut next = 0;
    for (i, &(start, _)) in text.iter().enumerate() {
        if i >= next
            && let Some(end) = ends[i]
            && end > i
        {
            record(start..text.get(end).map_or(line.len(), |p| p.0));
            next = end;
        }
    }
}
