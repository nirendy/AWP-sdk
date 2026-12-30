use crate::diagnostics::syntax;
use awp_core::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Word,
    Text,
    Open,
    Close,
    Colon,
    ListOpen,
    ListClose,
    Arrow,
    End,
}

#[derive(Debug)]
pub(crate) struct Token {
    pub kind: Kind,
    pub text: String,
    pub span: Span,
}

impl Token {
    pub fn name_span(&self) -> Span {
        let mut span = self.span.clone();
        if let Some((_, symbol)) = self.text.rsplit_once('.') {
            span.start_byte = span.end_byte - symbol.len();
            span.start_col = span.end_col - symbol.chars().count();
        }
        span
    }
}

pub(crate) fn through(start: &Span, end: &Span) -> Span {
    Span {
        end_byte: end.end_byte,
        end_line: end.end_line,
        end_col: end.end_col,
        ..start.clone()
    }
}

pub(crate) fn lex(file: &SourceFile) -> (Vec<Token>, Vec<Diagnostic>) {
    let mut scanner = Scanner {
        source: &file.content,
        position: Span {
            file: file.id.clone(),
            start_byte: 0,
            end_byte: 0,
            start_line: 1,
            end_line: 1,
            start_col: 1,
            end_col: 1,
        },
        diagnostics: Vec::new(),
    };
    let mut tokens = Vec::new();
    while let Some(c) = scanner.rest().chars().next() {
        let start = scanner.mark();
        scanner.advance(c);
        let kind = match c {
            ',' => continue,
            c if c.is_whitespace() => continue,
            '{' => Kind::Open,
            '}' => Kind::Close,
            ':' => Kind::Colon,
            '[' => Kind::ListOpen,
            ']' => Kind::ListClose,
            '-' if scanner.rest().starts_with('>') => {
                scanner.advance('>');
                Kind::Arrow
            }
            '"' => {
                if let Some(text) = scanner.string(&start) {
                    tokens.push(Token {
                        kind: Kind::Text,
                        text,
                        span: through(&start, &scanner.position),
                    });
                }
                continue;
            }
            c if c.is_alphanumeric() || c == '_' => {
                while let Some(c) = scanner.rest().chars().next() {
                    if !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
                        || scanner.rest().starts_with("->")
                    {
                        break;
                    }
                    scanner.advance(c);
                }
                Kind::Word
            }
            _ => {
                scanner.diagnostics.push(syntax(
                    &through(&start, &scanner.position),
                    format!("Unexpected character {c:?}"),
                ));
                continue;
            }
        };
        let span = through(&start, &scanner.position);
        let text = file.content[span.start_byte..span.end_byte].to_owned();
        tokens.push(Token { kind, text, span });
    }
    tokens.push(Token {
        kind: Kind::End,
        text: String::new(),
        span: scanner.mark(),
    });
    (tokens, scanner.diagnostics)
}

struct Scanner<'a> {
    source: &'a str,
    position: Span,
    diagnostics: Vec<Diagnostic>,
}

impl Scanner<'_> {
    fn mark(&self) -> Span {
        Span {
            start_byte: self.position.end_byte,
            start_line: self.position.end_line,
            start_col: self.position.end_col,
            ..self.position.clone()
        }
    }

    fn rest(&self) -> &str {
        &self.source[self.position.end_byte..]
    }

    fn advance(&mut self, c: char) {
        self.position.end_byte += c.len_utf8();
        if c == '\n' {
            self.position.end_line += 1;
            self.position.end_col = 1;
        } else {
            self.position.end_col += 1;
        }
    }

    fn string(&mut self, start: &Span) -> Option<String> {
        let triple = self.rest().starts_with("\"\"");
        if triple {
            self.advance('"');
            self.advance('"');
        }
        let begin = self.position.end_byte;
        while let Some(c) = self.rest().chars().next() {
            if c == '"' && (!triple || self.rest().starts_with("\"\"\"")) {
                let raw = &self.source[begin..self.position.end_byte];
                self.advance('"');
                if triple {
                    self.advance('"');
                    self.advance('"');
                    return Some(dedent(raw));
                }
                return Some(unescape(raw).map(|(_, c)| c).collect());
            }
            if !triple && matches!(c, '\r' | '\n') {
                break;
            }
            self.advance(c);
            if !triple && c == '\\' {
                let Some(escaped) = self.rest().chars().next() else {
                    break;
                };
                if matches!(escaped, '\n' | '\r') {
                    break;
                }
                self.advance(escaped);
                if !matches!(escaped, 'n' | 't' | '\\' | '"') {
                    self.diagnostics.push(syntax(
                        &through(start, &self.position),
                        format!("Unknown escape \\{escaped}"),
                    ));
                }
            }
        }
        self.diagnostics.push(syntax(
            &through(start, &self.position),
            "Unterminated string",
        ));
        None
    }
}

pub(crate) fn unescape(raw: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut chars = raw.char_indices();
    std::iter::from_fn(move || {
        let (offset, c) = chars.next()?;
        let value = if c == '\\' {
            match chars.next()?.1 {
                'n' => '\n',
                't' => '\t',
                other => other,
            }
        } else {
            c
        };
        Some((offset, value))
    })
}

fn dedent(raw: &str) -> String {
    let Some(block) = raw.strip_prefix("\r\n").or_else(|| raw.strip_prefix('\n')) else {
        return raw.into();
    };
    let block = match block.rsplit_once('\n') {
        Some((content, tail)) if tail.trim().is_empty() => {
            content.strip_suffix('\r').unwrap_or(content)
        }
        None if block.trim().is_empty() => return String::new(),
        _ => block,
    };
    let indentation = |line: &str| line.len() - line.trim_start_matches([' ', '\t']).len();
    let common = block
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(indentation)
        .min()
        .unwrap_or(0);
    block
        .split_inclusive('\n')
        .map(|line| &line[common.min(indentation(line))..])
        .collect()
}
