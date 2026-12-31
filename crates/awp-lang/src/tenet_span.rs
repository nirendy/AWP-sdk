use awp_core::rule_offset;
use std::ops::Range;

pub(crate) fn tenet_range(content: &str, rule: &str, name: &str) -> Option<Range<usize>> {
    let id = rule_offset(content, rule)?;
    let key = content[..id].rfind("id")?;
    let column = column(content, key);
    let block = block(content, id, column);
    let value = value(
        content,
        &block,
        tenets_key(content, &block, column)?,
        column,
    );
    let is_part =
        |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '#' | '/' | '@');
    let text = &content[value.clone()];
    let place = text.match_indices(name).map(|(at, _)| at).find(|&at| {
        !text[..at].ends_with(is_part) && !text[at + name.len()..].starts_with(is_part)
    })?;
    let symbol = name.rsplit([':', '.']).next().unwrap_or(name);
    let end = value.start + place + name.len();
    Some(end - symbol.len()..end)
}

fn column(content: &str, at: usize) -> usize {
    let line = content[..at].rfind('\n').map_or(0, |end| end + 1);
    let is_quoted = content[..at].ends_with(['"', '\'']);
    at - line - usize::from(is_quoted)
}

fn lines(content: &str, from: usize) -> impl Iterator<Item = (usize, &str)> {
    let mut start = from;
    content[from..].split_inclusive('\n').map(move |line| {
        let at = start;
        start += line.len();
        (at, line)
    })
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn block(content: &str, id: usize, column: usize) -> Range<usize> {
    let before = lines(content, 0).take_while(|(start, _)| *start <= id);
    let items = before.filter(|(_, line)| line.trim_start().starts_with('-'));
    let item = items.filter(|(_, line)| indent(line) < column).last();
    let Some((start, first)) = item else {
        let start = content[..id].rfind('{').unwrap_or(id);
        return start..content.len();
    };
    let mut rest = lines(content, start).skip(1);
    let end = rest.find(|(_, line)| !line.trim().is_empty() && indent(line) <= indent(first));
    start..end.map_or(content.len(), |(end, _)| end)
}

fn quoted(text: &str) -> usize {
    let quote = text.chars().next().unwrap_or('"');
    let mut is_escaped = false;
    for (at, c) in text.char_indices().skip(1) {
        if c == quote && !is_escaped {
            return at + 1;
        }
        is_escaped = quote == '"' && c == '\\' && !is_escaped;
    }
    text.len()
}

fn tenets_key(content: &str, block: &Range<usize>, expected: usize) -> Option<usize> {
    let mut at = block.start;
    let mut depth = 0_usize;
    let mut before = '\n';
    while let Some(c) = content[at..block.end].chars().next() {
        let starts = matches!(before, '\n' | '-' | '{' | '[' | ',' | ':');
        let is_quote = starts && matches!(c, '"' | '\'');
        let length = match is_quote {
            true => quoted(&content[at..block.end]),
            false => c.len_utf8(),
        };
        let word = match is_quote {
            true => content.get(at + 1..at + length - 1).unwrap_or_default(),
            false => content[at..block.end]
                .split([':', ' ', '\n'])
                .next()
                .unwrap_or_default(),
        };
        let end = at + word.len() + 2 * usize::from(is_quote);
        let is_key = word == "tenets" && content[end..block.end].trim_start().starts_with(':');
        let is_placed = match before {
            '{' | ',' => depth > 0,
            '\n' | '-' => column(content, at) == expected,
            _ => false,
        };
        if is_key && is_placed {
            let colon = content[end..].find(':')?;
            return Some(end + colon + 1);
        }
        match c {
            '{' | '[' => depth += 1,
            '}' if depth == 1 && content[block.start..].starts_with('{') => return None,
            '}' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if c == '#' && content[..at].ends_with([' ', '\n']) {
            at += content[at..block.end].find('\n').unwrap_or(block.end - at);
            continue;
        }
        at += length;
        if c == '\n' || !c.is_whitespace() {
            before = c;
        }
    }
    None
}

fn value(content: &str, block: &Range<usize>, from: usize, column: usize) -> Range<usize> {
    let line_end = content[from..block.end]
        .find('\n')
        .map_or(block.end, |end| from + end);
    let first = content[from..line_end].trim();
    if first.starts_with('[') {
        let end = content[from..block.end].find(']');
        return from..end.map_or(block.end, |end| from + end);
    }
    if !first.is_empty() && !first.starts_with('#') {
        let end = content[from..line_end].find([',', '}']);
        return from..end.map_or(line_end, |end| from + end);
    }
    let mut rest = lines(content, line_end).skip(1);
    let end = rest.find(|(start, line)| {
        let text = line.trim();
        let is_item = text.starts_with('-') && indent(line) >= column;
        *start < block.end && !text.is_empty() && indent(line) <= column && !is_item
    });
    from..end.map_or(block.end, |(end, _)| end.min(block.end))
}
