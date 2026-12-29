use crate::theme::{SyntaxPalette, Theme};
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId};
use std::ops::Range;

const FONT_SIZE: f32 = 13.0;

const DECLARATIONS: [&str; 12] = [
    "module",
    "premise",
    "principle",
    "outcome",
    "bundle",
    "term",
    "guard",
    "skill",
    "workflow",
    "loadout",
    "profile",
    "overlay",
];

const FIELDS: [&str; 45] = [
    "statement",
    "when_false",
    "status",
    "owner",
    "from",
    "rule",
    "prefers",
    "over",
    "frame",
    "ref",
    "check",
    "evidence",
    "use",
    "prove",
    "label",
    "definition",
    "avoid",
    "prevents",
    "mode",
    "runs_at",
    "serves",
    "tensions",
    "title",
    "trigger",
    "description",
    "goal",
    "drop",
    "phase",
    "exit",
    "route",
    "escalate",
    "attach",
    "note",
    "body",
    "step",
    "next",
    "include",
    "harness",
    "always_on_budget",
    "upstream",
    "pin",
    "path",
    "drops",
    "because",
    "compiles_to",
];

const VALUES: [&str; 26] = [
    "all",
    "any",
    "accepted",
    "proposed",
    "deprecated",
    "positive",
    "balanced",
    "command_output",
    "artifact",
    "diff",
    "verdict",
    "measurement",
    "block",
    "warn",
    "audit",
    "prompt",
    "router",
    "reference",
    "template",
    "invoke",
    "consult",
    "tell_user",
    "manual",
    "as_is",
    "patched",
    "tenet_overlay",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token {
    Keyword,
    Kind,
    Symbol,
    Text,
    Number,
    Arrow,
    Punctuation,
    Plain,
}

impl Token {
    fn color(self, palette: &SyntaxPalette) -> Color32 {
        match self {
            Token::Keyword => palette.keyword,
            Token::Kind => palette.kind,
            Token::Symbol => palette.symbol,
            Token::Text => palette.string,
            Token::Number => palette.number,
            Token::Arrow => palette.arrow,
            Token::Punctuation => palette.punctuation,
            Token::Plain => palette.plain,
        }
    }
}

fn text_length(rest: &str) -> usize {
    if let Some(body) = rest.strip_prefix("\"\"\"") {
        return body.find("\"\"\"").map_or(rest.len(), |end| end + 6);
    }
    let mut escaped = false;
    for (index, c) in rest.char_indices().skip(1) {
        match c {
            '\n' | '\r' => return index,
            '"' if !escaped => return index + 1,
            _ => escaped = c == '\\' && !escaped,
        }
    }
    rest.len()
}

fn word_length(rest: &str) -> usize {
    rest.char_indices()
        .find(|&(index, c)| {
            !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
                || rest[index..].starts_with("->")
        })
        .map_or(rest.len(), |(index, _)| index)
}

fn tokenize(source: &str) -> Vec<(Range<usize>, Token)> {
    let mut tokens = Vec::new();
    let mut at = 0;
    let mut depth = 0_usize;
    let mut names_symbol = false;
    let mut names_kind = false;
    while let Some(c) = source[at..].chars().next() {
        let rest = &source[at..];
        let (length, token) = if c.is_whitespace() {
            let length = rest
                .find(|c: char| !c.is_whitespace())
                .unwrap_or(rest.len());
            (length, Token::Plain)
        } else if c == '"' {
            (text_length(rest), Token::Text)
        } else if rest.starts_with("->") {
            (2, Token::Arrow)
        } else if c.is_alphanumeric() || c == '_' {
            let length = word_length(rest);
            let word = &rest[..length];
            let token = if names_symbol {
                Token::Symbol
            } else if names_kind || VALUES.contains(&word) {
                Token::Kind
            } else if DECLARATIONS.contains(&word) || FIELDS.contains(&word) {
                Token::Keyword
            } else if word.bytes().all(|byte| byte.is_ascii_digit()) {
                Token::Number
            } else {
                Token::Symbol
            };
            names_symbol = depth == 0 && token == Token::Keyword && DECLARATIONS.contains(&word);
            names_kind = false;
            (length, token)
        } else {
            match c {
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                _ => {}
            }
            names_symbol = false;
            names_kind = c == ':';
            let known = matches!(c, '{' | '}' | ':' | ',');
            let token = if known {
                Token::Punctuation
            } else {
                Token::Plain
            };
            (c.len_utf8(), token)
        };
        tokens.push((at..at + length, token));
        at += length;
    }
    tokens
}

pub(crate) fn highlighted(source: &str, theme: &Theme) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    job.keep_trailing_whitespace = true;
    for (range, token) in tokenize(source) {
        let format = TextFormat::simple(FontId::monospace(FONT_SIZE), token.color(&theme.syntax));
        job.append(&source[range], 0.0, format);
    }
    if source.is_empty() {
        let format = TextFormat::simple(FontId::monospace(FONT_SIZE), theme.text);
        job.append("", 0.0, format);
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classified(source: &str) -> Vec<(&str, Token)> {
        tokenize(source)
            .into_iter()
            .filter(|(range, _)| !source[range.clone()].trim().is_empty())
            .map(|(range, token)| (&source[range], token))
            .collect()
    }

    #[test]
    fn highlighting_covers_every_byte_even_in_broken_source() {
        let declaration = ["module", "base\n\nskill", "Check", ":", "rule", "{\n"].join(" ");
        let symbols = ["\"a\\\"b\"", "->", "->x", "é_2", "@", "☃", "\r\n\t}}{"].join(" ");
        for source in [
            "",
            &declaration,
            "body\"\"\"é→\n\"text\"",
            "\"open\\",
            &symbols,
        ] {
            let mut end = 0;
            for (range, _) in tokenize(source) {
                assert_eq!(range.start, end, "{source:?}");
                assert!(range.end > range.start);
                end = range.end;
            }
            assert_eq!(end, source.len(), "{source:?}");
            assert_eq!(
                highlighted(source, &crate::theme_for(Default::default())).text,
                source
            );
        }
    }

    #[test]
    fn context_decides_between_names_kinds_and_keywords() {
        use Token::*;
        assert_eq!(
            classified(
                &[
                    "skill",
                    "rule",
                    ":",
                    "workflow",
                    "{",
                    "phase",
                    "1",
                    "scope-in",
                    "{",
                    "\"x\"",
                    "}",
                    "route",
                    "\"y\"->invoke",
                    "base.Check",
                    "}",
                ]
                .join(" ")
            ),
            [
                ("skill", Keyword),
                ("rule", Symbol),
                (":", Punctuation),
                ("workflow", Kind),
                ("{", Punctuation),
                ("phase", Keyword),
                ("1", Number),
                ("scope-in", Symbol),
                ("{", Punctuation),
                ("\"x\"", Text),
                ("}", Punctuation),
                ("route", Keyword),
                ("\"y\"", Text),
                ("->", Arrow),
                ("invoke", Kind),
                ("base.Check", Symbol),
                ("}", Punctuation),
            ]
        );
        assert_eq!(
            classified("body\"\"\"a\"b\"\nskill\"\"\"rule"),
            [
                ("body", Keyword),
                ("\"\"\"a\"b\"\nskill\"\"\"", Text),
                ("rule", Keyword)
            ]
        );
    }
}
