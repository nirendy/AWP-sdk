use awp_core::{SourceFile, Span};
use std::ops::Range;

pub(crate) fn byte_at(content: &str, line: usize, col: usize) -> Option<usize> {
    let (line, col) = (line.checked_sub(1)?, col.checked_sub(1)?);
    let mut lines = content.split_inclusive('\n').chain([""]);
    let start: usize = lines.by_ref().take(line).map(str::len).sum();
    let text = lines.next()?.trim_end_matches('\n');
    let within = text
        .char_indices()
        .map(|(offset, _)| offset)
        .chain([text.len()])
        .nth(col)?;
    Some(start + within)
}

pub(crate) fn span(file: &SourceFile, range: Range<usize>) -> Span {
    let place = |offset: usize| {
        let before = &file.content[..offset];
        let line = before.rsplit('\n').next().unwrap_or_default();
        (before.matches('\n').count() + 1, line.chars().count() + 1)
    };
    let (start_line, start_col) = place(range.start);
    let (end_line, end_col) = place(range.end);
    Span {
        file: file.id.clone(),
        start_byte: range.start,
        end_byte: range.end,
        start_line,
        start_col,
        end_line,
        end_col,
    }
}
