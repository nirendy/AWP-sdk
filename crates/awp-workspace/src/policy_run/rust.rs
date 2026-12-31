use awp_core::RustStyleRule;
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Comment,
    Word,
    Literal,
    Mark,
}

struct Token<'a> {
    kind: Kind,
    text: &'a str,
    start: usize,
}

#[derive(Default)]
pub(super) struct Outline {
    pub items: Vec<PublicItem>,
    pub modules: Vec<ModuleFile>,
    pub nameless: Vec<usize>,
}

pub(super) struct ModuleFile {
    pub inside: Vec<String>,
    pub name: String,
    pub path: Option<String>,
}

pub(super) struct PublicItem {
    pub module: Vec<String>,
    pub name: String,
    pub start: usize,
}

struct Scanner<'a> {
    source: &'a str,
    at: usize,
}

impl<'a> Scanner<'a> {
    fn rest(&self) -> &'a str {
        &self.source[self.at..]
    }

    fn peek(&self, ahead: usize) -> Option<char> {
        self.rest().chars().nth(ahead)
    }

    fn skip_while(&mut self, keep: impl Fn(char) -> bool) {
        let rest = self.rest();
        self.at += rest.find(|c| !keep(c)).unwrap_or(rest.len());
    }

    fn skip_past(&mut self, end: &str) {
        let rest = self.rest();
        self.at += rest.find(end).map_or(rest.len(), |place| place + end.len());
    }

    fn block_comment(&mut self) {
        let mut depth = 0;
        while !self.rest().is_empty() {
            let rest = self.rest();
            if rest.starts_with("/*") {
                depth += 1;
                self.at += 2;
            } else if rest.starts_with("*/") {
                depth -= 1;
                self.at += 2;
                if depth == 0 {
                    return;
                }
            } else {
                self.at += rest.chars().next().map_or(0, char::len_utf8);
            }
        }
    }

    fn quoted(&mut self, quote: char) {
        self.at += 1;
        let mut is_escaped = false;
        for (offset, c) in self.rest().char_indices() {
            if c == quote && !is_escaped {
                self.at += offset + 1;
                return;
            }
            is_escaped = c == '\\' && !is_escaped;
        }
        self.at = self.source.len();
    }

    fn word(&mut self) -> Kind {
        let start = self.at;
        self.skip_while(is_word);
        let prefix = &self.source[start..self.at];
        let rest = self.rest();
        let hashes = rest.len() - rest.trim_start_matches('#').len();
        if matches!(prefix, "r" | "br" | "cr") && rest[hashes..].starts_with('"') {
            self.at += hashes + 1;
            self.skip_past(&format!("\"{}", "#".repeat(hashes)));
            return Kind::Literal;
        }
        if prefix == "r" && hashes == 1 && rest[1..].starts_with(is_word) {
            self.at += 1;
            self.skip_while(is_word);
            return Kind::Word;
        }
        match rest.chars().next() {
            Some('"') if matches!(prefix, "b" | "c") => self.quoted('"'),
            Some('\'') if prefix == "b" => self.quoted('\''),
            _ if prefix.starts_with(|c: char| c.is_ascii_digit()) => {}
            _ => return Kind::Word,
        }
        Kind::Literal
    }

    fn next(&mut self) -> Option<Token<'a>> {
        self.skip_while(char::is_whitespace);
        let start = self.at;
        let first = self.peek(0)?;
        let kind = if self.rest().starts_with("//") {
            self.skip_while(|c| c != '\n');
            Kind::Comment
        } else if self.rest().starts_with("/*") {
            self.block_comment();
            Kind::Comment
        } else if first == '"' {
            self.quoted('"');
            Kind::Literal
        } else if first == '\'' {
            if self.peek(1) == Some('\\') || self.peek(2) == Some('\'') {
                self.quoted('\'');
            } else {
                self.at += 1;
                self.skip_while(is_word);
            }
            Kind::Literal
        } else if is_word(first) {
            self.word()
        } else {
            self.at += first.len_utf8();
            Kind::Mark
        };
        Some(Token {
            kind,
            text: &self.source[start..self.at],
            start,
        })
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn tokens(source: &str) -> Vec<Token<'_>> {
    let mut scanner = Scanner { source, at: 0 };
    if source.starts_with("#!") && !source[2..].trim_start().starts_with('[') {
        scanner.skip_while(|c| c != '\n');
    }
    std::iter::from_fn(|| scanner.next()).collect()
}

pub(super) fn style_problems(
    source: &str,
    forbid: &[RustStyleRule],
) -> Vec<(RustStyleRule, usize)> {
    let tokens = tokens(source);
    let mut found = Vec::new();
    if forbid.contains(&RustStyleRule::Comments) {
        let comments = tokens.iter().filter(|token| token.kind == Kind::Comment);
        found.extend(comments.map(|token| (RustStyleRule::Comments, token.start)));
    }
    if forbid.contains(&RustStyleRule::LintOverrides) {
        let code = code(tokens);
        let overrides = attributes(&code).into_iter().filter_map(|range| {
            let attribute = &code[range];
            is_lint_override(attribute).then(|| (RustStyleRule::LintOverrides, attribute[0].start))
        });
        found.extend(overrides);
    }
    found.sort_by_key(|(_, start)| *start);
    found
}

fn code(tokens: Vec<Token<'_>>) -> Vec<Token<'_>> {
    let kept = tokens.into_iter();
    kept.filter(|token| token.kind != Kind::Comment).collect()
}

fn attributes(code: &[Token<'_>]) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut at = 0;
    while at < code.len() {
        let is_inner = code.get(at + 1).is_some_and(|token| token.text == "!");
        let open = at + 1 + usize::from(is_inner);
        if code[at].text != "#" || code.get(open).is_none_or(|token| token.text != "[") {
            at += 1;
            continue;
        }
        let mut depth = 0;
        let mut end = open;
        while let Some(token) = code.get(end) {
            depth += i32::from(token.text == "[") - i32::from(token.text == "]");
            end += 1;
            if depth == 0 {
                break;
            }
        }
        ranges.push(open..end);
        at = end;
    }
    ranges
}

fn is_lint_override(attribute: &[Token<'_>]) -> bool {
    let text = |place: usize| attribute.get(place).map_or("", |token| bare(token.text));
    let is_conditional = text(1) == "cfg_attr";
    (1..attribute.len()).any(|place| {
        let starts = place == 1 || (is_conditional && text(place - 1) == ",");
        let is_lint = matches!(text(place), "allow" | "expect") && text(place + 1) == "(";
        let is_format = [":", ":", "skip"]
            .iter()
            .enumerate()
            .all(|(offset, part)| text(place + 1 + offset) == *part);
        starts && (is_lint || (text(place) == "rustfmt" && is_format))
    })
}

pub(super) fn outline(source: &str) -> Outline {
    let code = code(tokens(source));
    let text = |place: usize| code.get(place).map_or("", |token| token.text);
    let mut outline = Outline::default();
    let mut blocks: Vec<Option<&str>> = Vec::new();
    let mut module = None;
    let mut path = None;
    for (place, token) in code.iter().enumerate() {
        let inside = || {
            let named = blocks.iter().flatten();
            named.map(|name| bare(name).to_owned()).collect()
        };
        match token.text {
            "{" => {
                blocks.push(module.take());
                path = None;
            }
            "}" => {
                blocks.pop();
            }
            ";" => {
                if let Some(name) = module.take() {
                    outline.modules.push(ModuleFile {
                        inside: inside(),
                        name: bare(name).to_owned(),
                        path: path.take(),
                    });
                }
                path = None;
            }
            "path"
                if text(place + 1) == "=" && matches!(text(place.wrapping_sub(1)), "[" | ",") =>
            {
                path = literal(text(place + 2));
            }
            "mod" if token.kind == Kind::Word => {
                let name = code.get(place + 1).filter(|next| next.kind == Kind::Word);
                module = name.map(|name| name.text);
            }
            "pub" if token.kind == Kind::Word && blocks.iter().all(Option::is_some) => {
                let Some(name) = item_name(place + 1, text) else {
                    continue;
                };
                match code.get(name) {
                    Some(found) if found.kind == Kind::Word => outline.items.push(PublicItem {
                        module: inside(),
                        name: bare(found.text).to_owned(),
                        start: found.start,
                    }),
                    Some(found) if found.text == "$" || text(name - 1) == "fn" => {}
                    _ => outline.nameless.push(token.start),
                }
            }
            _ => {}
        }
    }
    outline
}

fn bare(name: &str) -> &str {
    name.strip_prefix("r#").unwrap_or(name)
}

fn literal(text: &str) -> Option<String> {
    let text = text.trim_start_matches('r').trim_matches('#');
    let text = text.strip_prefix('"')?.strip_suffix('"')?;
    Some(text.to_owned())
}

fn item_name<'a>(mut place: usize, text: impl Fn(usize) -> &'a str) -> Option<usize> {
    loop {
        let is_function = matches!(text(place + 1), "fn" | "unsafe" | "extern" | "async");
        match text(place) {
            "unsafe" | "async" | "safe" | "auto" => place += 1,
            "const" if is_function => place += 1,
            "extern" => place += 1 + usize::from(text(place + 1).starts_with('"')),
            "static" if text(place + 1) == "mut" => return Some(place + 2),
            "struct" | "enum" | "trait" | "type" | "fn" | "const" | "static" | "union" | "mod" => {
                return Some(place + 1);
            }
            _ => return None,
        }
    }
}
