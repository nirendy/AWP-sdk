use crate::theme::{SyntaxPalette, Theme};
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId};
use std::ops::Range;

mod markup;

const FONT_SIZE: f32 = 13.0;

const DECLARATIONS: [&str; 15] = [
    "vision",
    "decision",
    "software_patch",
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

const FIELDS: [&str; 70] = [
    "target_software",
    "why",
    "until",
    "scope",
    "bug_premise",
    "summary",
    "review_trigger",
    "depends_on",
    "related_to",
    "loadouts",
    "profiles",
    "repositories",
    "policies",
    "review_by",
    "area",
    "related",
    "imports",
    "terms",
    "statement",
    "when_false",
    "priority",
    "confidence",
    "review_when",
    "standalone",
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
    "baseline",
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
    "extends",
    "exclude",
    "upstream",
    "pin",
    "path",
    "drops",
    "because",
    "compiles_to",
];

const VALUES: [&str; 33] = [
    "global",
    "project",
    "repo",
    "superseded",
    "falsified",
    "all",
    "any",
    "accepted",
    "proposed",
    "experimental",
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
    "ratchet",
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
    Comment,
    Plain,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HighlightKind {
    #[default]
    Awp,
    Yaml,
    Markdown,
}

impl HighlightKind {
    fn tokenize(self, source: &str) -> markup::Tokens {
        match self {
            Self::Awp => tokenize(source),
            Self::Yaml => markup::yaml(source),
            Self::Markdown => markup::markdown(source),
        }
    }
}

pub fn highlight_kind_for_path(path: &str) -> HighlightKind {
    let extension = path.rsplit_once('.').map_or("", |(_, extension)| extension);
    match extension.to_ascii_lowercase().as_str() {
        "yaml" | "yml" | "json" => HighlightKind::Yaml,
        "md" | "markdown" => HighlightKind::Markdown,
        _ => HighlightKind::Awp,
    }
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
            Token::Punctuation | Token::Comment => palette.punctuation,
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

pub(crate) fn highlighted(source: &str, kind: HighlightKind, theme: &Theme) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    job.keep_trailing_whitespace = true;
    for (range, token) in kind.tokenize(source) {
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
                highlighted(
                    source,
                    HighlightKind::Awp,
                    &crate::theme_for(Default::default())
                )
                .text,
                source
            );
        }
    }

    #[test]
    fn yaml_and_markdown_cover_every_byte_even_in_broken_drafts() {
        let whole = [
            "---", "a: \"é", "b: |", "  ☃", "- 'x'", "{[", "```", "# é", "**", "[l](", "<!--", "&",
            "\"\\", "---", "",
        ]
        .join("\r\n");
        for kind in [HighlightKind::Yaml, HighlightKind::Markdown] {
            for (start, _) in whole.char_indices() {
                for end in (start..=whole.len()).filter(|&end| whole.is_char_boundary(end)) {
                    let source = &whole[start..end];
                    let mut covered = 0;
                    for (range, _) in kind.tokenize(source) {
                        assert_eq!(range.start, covered, "{kind:?} {source:?}");
                        assert!(
                            source
                                .get(range.clone())
                                .is_some_and(|text| !text.is_empty())
                        );
                        covered = range.end;
                    }
                    assert_eq!(covered, source.len(), "{kind:?} {source:?}");
                }
            }
        }
    }

    fn marked(kind: HighlightKind, source: &str) -> Vec<(&str, Token)> {
        kind.tokenize(source)
            .into_iter()
            .map(|(range, token)| (source[range].trim(), token))
            .filter(|(text, _)| !text.is_empty())
            .collect()
    }

    #[test]
    fn yaml_separates_keys_links_text_and_comments() {
        use Token::*;
        let source = [
            "imports:·{·core:·../a.yaml·}",
            "-·premise:1:",
            "····text:·|",
            "······Notes:·fade.·#·kept",
            "····from:·[core#premise:2,·2]",
            "····on:·true·#·why",
            "\"key\":·\"a:·b\"",
        ]
        .join("\n")
        .replace('·', " ");
        let marked = marked(HighlightKind::Yaml, &source);
        let marked: Vec<_> = marked
            .into_iter()
            .filter(|(_, token)| *token != Punctuation)
            .map(|(text, token)| (text.replace(' ', "·"), token))
            .collect();
        let expected = [
            ("imports", Keyword),
            ("core", Keyword),
            ("../a.yaml", Symbol),
            ("premise:1", Symbol),
            ("text", Keyword),
            ("Notes:·fade.·#·kept", Text),
            ("from", Keyword),
            ("core#premise:2", Symbol),
            ("2", Number),
            ("on", Keyword),
            ("true", Kind),
            ("#·why", Comment),
            ("\"key\"", Keyword),
            ("\"a:·b\"", Text),
        ];
        assert_eq!(
            marked,
            expected.map(|(text, token)| (text.to_owned(), token))
        );
    }

    #[test]
    fn markdown_separates_front_matter_headings_code_and_links() {
        use Token::*;
        let source = [
            "---",
            "name:·plan",
            "---",
            "#·Plan",
            "-·see·**all**·`x`·[a](b.md)",
            "```",
            "#·code",
            "```",
        ]
        .join("\n")
        .replace('·', " ");
        let marked: Vec<_> = marked(HighlightKind::Markdown, &source)
            .into_iter()
            .filter(|(_, token)| *token != Punctuation)
            .map(|(text, token)| (text.replace(' ', "·"), token))
            .collect();
        let expected = [
            ("name", Keyword),
            ("plan", Plain),
            ("#·Plan", Keyword),
            ("see", Plain),
            ("**all**", Kind),
            ("`x`", Text),
            ("[a]", Symbol),
            ("(b.md)", Arrow),
            ("```\n#·code\n```", Text),
        ];
        assert_eq!(
            marked,
            expected.map(|(text, token)| (text.to_owned(), token))
        );
        for (path, kind) in [
            ("a/tenets.yaml", HighlightKind::Yaml),
            ("a/workflow.json", HighlightKind::Yaml),
            ("a/SKILL.md", HighlightKind::Markdown),
            ("a/rules.awp", HighlightKind::Awp),
        ] {
            assert_eq!(highlight_kind_for_path(path), kind);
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
