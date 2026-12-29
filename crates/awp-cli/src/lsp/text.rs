use awp_core::{SourceFile, Span};
use serde_json::{Value, json};

fn line(source: &SourceFile, index: usize) -> &str {
    let line = source.content.split('\n').nth(index).unwrap_or_default();
    line.strip_suffix('\r').unwrap_or(line)
}

fn position(source: &SourceFile, line_number: usize, col: usize) -> Value {
    let row = line_number - 1;
    let units: usize = line(source, row)
        .chars()
        .take(col - 1)
        .map(char::len_utf16)
        .sum();
    json!({"line": row, "character": units})
}

pub(super) fn range(source: &SourceFile, span: &Span) -> Value {
    json!({
        "start": position(source, span.start_line, span.start_col),
        "end": position(source, span.end_line, span.end_col),
    })
}

fn integer(value: &Value) -> Option<usize> {
    let value = u32::try_from(value.as_u64()?).ok()?;
    usize::try_from(value).ok()
}

pub(super) fn line_col(source: &SourceFile, position: &Value) -> Option<(usize, usize)> {
    let row = integer(&position["line"])?;
    let units = integer(&position["character"])?;
    let mut seen = 0;
    let characters = line(source, row)
        .chars()
        .take_while(|c| {
            seen += c.len_utf16();
            seen <= units
        })
        .count();
    Some((row.checked_add(1)?, characters.checked_add(1)?))
}

pub(super) fn word_range(source: &SourceFile, line_number: usize, col: usize) -> Value {
    let before: Vec<char> = line(source, line_number - 1)
        .chars()
        .take(col - 1)
        .collect();
    let length = before
        .iter()
        .rev()
        .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
        .count();
    json!({
        "start": position(source, line_number, col - length),
        "end": position(source, line_number, col),
    })
}
