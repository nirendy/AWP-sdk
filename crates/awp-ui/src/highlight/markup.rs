use super::Token;
use std::ops::Range;

pub(super) type Tokens = Vec<(Range<usize>, Token)>;

struct Tape<'a> {
    source: &'a str,
    at: usize,
    tokens: Tokens,
}

impl<'a> Tape<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            at: 0,
            tokens: Tokens::new(),
        }
    }

    fn rest(&self) -> &'a str {
        &self.source[self.at..]
    }

    fn push(&mut self, length: usize, token: Token) {
        if length == 0 {
            return;
        }
        let end = self.at + length;
        match self.tokens.last_mut() {
            Some((range, last)) if *last == token => range.end = end,
            _ => self.tokens.push((self.at..end, token)),
        }
        self.at = end;
    }
}

fn line_length(rest: &str) -> usize {
    rest.find('\n').map_or(rest.len(), |end| end + 1)
}

fn visible_length(rest: &str) -> usize {
    rest.find(['\n', '\r']).unwrap_or(rest.len())
}

fn blank_length(rest: &str) -> usize {
    rest.find(|c: char| !matches!(c, ' ' | '\t'))
        .unwrap_or(rest.len())
}

fn quoted_length(rest: &str, quote: char) -> usize {
    let mut escaped = false;
    for (index, c) in rest.char_indices().skip(1) {
        if c == quote && !escaped {
            return index + 1;
        }
        escaped = quote == '"' && c == '\\' && !escaped;
    }
    visible_length(rest)
}

fn ends_word(rest: &str) -> bool {
    rest.chars().next().is_none_or(char::is_whitespace)
}

fn names_value(rest: &str) -> bool {
    rest[blank_length(rest)..]
        .strip_prefix(':')
        .is_some_and(|after| ends_word(after) || after.starts_with(['"', '\'', '{', '[']))
}

fn plain_length(rest: &str, in_flow: bool) -> usize {
    let mut spaced = false;
    for (index, c) in rest.char_indices() {
        let ends = match c {
            '\n' | '\r' => true,
            ':' => ends_word(&rest[index + 1..]),
            '#' => spaced,
            ',' | '[' | ']' | '{' | '}' => in_flow,
            _ => false,
        };
        if ends {
            return rest[..index].trim_end().len();
        }
        spaced = c.is_whitespace();
    }
    rest.trim_end().len()
}

fn scalar(text: &str) -> Token {
    let links = text.contains([':', '#', '/']) && !text.contains(char::is_whitespace);
    if matches!(text, "true" | "false" | "null" | "~") {
        Token::Kind
    } else if text.parse::<f64>().is_ok() {
        Token::Number
    } else if links {
        Token::Symbol
    } else {
        Token::Plain
    }
}

fn opens_block(rest: &str) -> bool {
    rest.starts_with(['|', '>'])
        && rest[1..visible_length(rest)]
            .split('#')
            .next()
            .is_some_and(|marks| marks.chars().all(|c| "+-0123456789 \t".contains(c)))
}

pub(super) fn yaml(source: &str) -> Tokens {
    let mut tape = Tape::new(source);
    let mut depth = 0_usize;
    while !tape.rest().is_empty() {
        let indent = blank_length(tape.rest());
        tape.push(indent, Token::Plain);
        if depth == 0 {
            let rest = tape.rest();
            let body = visible_length(rest);
            if matches!(&rest[..body], "---" | "...") {
                tape.push(body, Token::Punctuation);
            }
            while tape.rest().starts_with('-') && ends_word(&tape.rest()[1..]) {
                tape.push(1, Token::Punctuation);
                tape.push(blank_length(tape.rest()), Token::Plain);
            }
        }
        if yaml_line(&mut tape, &mut depth) {
            yaml_block(&mut tape, indent);
        }
    }
    tape.tokens
}

fn yaml_block(tape: &mut Tape<'_>, parent: usize) {
    while !tape.rest().is_empty() {
        let rest = tape.rest();
        let line = line_length(rest);
        if !rest[..line].trim().is_empty() && blank_length(rest) <= parent {
            return;
        }
        tape.push(line, Token::Text);
    }
}

fn yaml_line(tape: &mut Tape<'_>, depth: &mut usize) -> bool {
    let mut block = false;
    let mut spaced = true;
    while let Some(c) = tape.rest().chars().next() {
        let rest = tape.rest();
        let was_spaced = std::mem::replace(&mut spaced, c.is_whitespace());
        match c {
            '\n' => {
                tape.push(1, Token::Plain);
                return block;
            }
            '#' if was_spaced => tape.push(visible_length(rest), Token::Comment),
            _ if c.is_whitespace() => tape.push(c.len_utf8(), Token::Plain),
            '"' | '\'' => {
                let length = quoted_length(rest, c);
                let named = names_value(&rest[length..]);
                let token = if named { Token::Keyword } else { Token::Text };
                tape.push(length, token);
            }
            '{' | '[' => {
                *depth += 1;
                tape.push(1, Token::Punctuation);
            }
            '}' | ']' => {
                *depth = depth.saturating_sub(1);
                tape.push(1, Token::Punctuation);
            }
            ',' | ':' => tape.push(1, Token::Punctuation),
            '&' | '*' | '!' => {
                let length = rest.find(char::is_whitespace).unwrap_or(rest.len());
                tape.push(length, Token::Arrow);
            }
            '|' | '>' if *depth == 0 && opens_block(rest) => {
                block = true;
                tape.push(1, Token::Punctuation);
            }
            _ => {
                let length = plain_length(rest, *depth > 0).max(c.len_utf8());
                let text = &rest[..length];
                let token = if !names_value(&rest[length..]) {
                    scalar(text)
                } else if text.contains([':', '#']) {
                    Token::Symbol
                } else {
                    Token::Keyword
                };
                tape.push(length, token);
            }
        }
    }
    block
}

pub(super) fn markdown(source: &str) -> Tokens {
    let mut tape = Tape::new(source);
    if let Some(length) = front_matter(source) {
        tape.tokens = yaml(&source[..length]);
        tape.at = length;
    }
    let mut fence = None;
    while !tape.rest().is_empty() {
        let rest = tape.rest();
        let line = &rest[..line_length(rest)];
        let text = line.trim_start();
        let mark = ["```", "~~~"]
            .into_iter()
            .find(|mark| text.starts_with(mark));
        if let Some(open) = fence {
            if mark == Some(open) {
                fence = None;
            }
            tape.push(line.len(), Token::Text);
        } else if mark.is_some() {
            fence = mark;
            tape.push(line.len(), Token::Text);
        } else if is_heading(line) {
            tape.push(line.len(), Token::Keyword);
        } else {
            let end = tape.at + line.len();
            tape.push(line.len() - text.len(), Token::Plain);
            tape.push(marker_length(text), Token::Punctuation);
            prose(&mut tape, end);
        }
    }
    tape.tokens
}

fn front_matter(source: &str) -> Option<usize> {
    let mut length = 0;
    for (index, line) in source.split_inclusive('\n').enumerate() {
        length += line.len();
        match (index, line.trim_end() == "---") {
            (0, false) => return None,
            (0, true) | (_, false) => {}
            (_, true) => return Some(length),
        }
    }
    None
}

fn is_heading(line: &str) -> bool {
    let level = line.bytes().take_while(|&byte| byte == b'#').count();
    (1..=6).contains(&level) && ends_word(&line[level..])
}

fn marker_length(text: &str) -> usize {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let length = if digits > 0 && text[digits..].starts_with(['.', ')']) {
        digits + 1
    } else {
        usize::from(text.starts_with(['-', '*', '+', '>', '|']))
    };
    if length > 0 && ends_word(&text[length..]) {
        length
    } else {
        0
    }
}

fn prose(tape: &mut Tape<'_>, end: usize) {
    while tape.at < end {
        let rest = &tape.source[tape.at..end];
        let marked = [("`", Token::Text), ("**", Token::Kind), ("*", Token::Kind)]
            .into_iter()
            .find_map(|(mark, token)| {
                let body = rest.strip_prefix(mark)?;
                let close = body.find(mark).filter(|&close| close > 0)?;
                Some((close + mark.len() * 2, token))
            });
        if let Some((length, token)) = marked {
            tape.push(length, token);
        } else if let Some((label, target)) = link(rest) {
            tape.push(label, Token::Symbol);
            tape.push(target, Token::Arrow);
        } else if rest.starts_with("<!--") {
            let length = rest.find("-->").map_or(rest.len(), |close| close + 3);
            tape.push(length, Token::Comment);
        } else {
            let first = rest.chars().next().map_or(1, char::len_utf8);
            let length = rest[first..]
                .find(['`', '*', '[', '<'])
                .map_or(rest.len(), |next| first + next);
            tape.push(length, Token::Plain);
        }
    }
}

fn link(rest: &str) -> Option<(usize, usize)> {
    let label = rest.strip_prefix('[')?.find(']')? + 2;
    let target = rest[label..].strip_prefix('(')?.find(')')? + 2;
    Some((label, target))
}
