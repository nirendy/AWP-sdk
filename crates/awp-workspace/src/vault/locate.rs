use std::ops::Range;

struct Line<'a> {
    start: usize,
    indent: usize,
    text: &'a str,
}

fn lines(content: &str) -> Vec<Line<'_>> {
    let mut start = 0;
    let mut lines = Vec::new();
    for raw in content.split_inclusive('\n') {
        let text = raw.trim();
        if !text.is_empty() && !text.starts_with('#') && text != "---" {
            let indent = raw.len() - raw.trim_start().len();
            lines.push(Line {
                start: start + indent,
                indent,
                text,
            });
        }
        start += raw.len();
    }
    lines
}

pub(super) fn items(content: &str, section: &str, count: usize) -> Vec<Range<usize>> {
    block_items(&lines(content), section)
        .filter(|items| items.len() == count)
        .unwrap_or_else(|| vec![0..content.len(); count])
}

fn block_items(lines: &[Line<'_>], section: &str) -> Option<Vec<Range<usize>>> {
    let header = lines.iter().position(|line| {
        line.indent == 0
            && line
                .text
                .strip_prefix(section)
                .is_some_and(|rest| rest.starts_with(':'))
    });
    let body = &lines[header.map_or(0, |index| index + 1)..];
    let first = body.first()?;
    let listed = first.text.starts_with('-');
    let mut items: Vec<Range<usize>> = Vec::new();
    for line in body {
        let sibling = line.indent == first.indent;
        if line.indent < first.indent || (sibling && listed != line.text.starts_with('-')) {
            break;
        }
        let end = line.start + line.text.len();
        match items.last_mut() {
            Some(item) if !sibling => item.end = end,
            _ => items.push(line.start..end),
        }
    }
    Some(items)
}
