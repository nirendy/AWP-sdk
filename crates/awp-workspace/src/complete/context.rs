use awp_core::SymbolKind;

#[derive(Clone, Copy)]
enum Token<'a> {
    Word(&'a str),
    Text,
    Open,
    Close,
    Colon,
    Arrow,
}

pub(super) struct Expected {
    pub owner: SymbolKind,
    pub symbols: &'static [SymbolKind],
    pub keywords: Vec<&'static str>,
}

#[derive(Default)]
pub(super) struct Context<'a> {
    pub module: Option<&'a str>,
    pub prefix: &'a str,
    header: Vec<&'a str>,
    depth: usize,
    field: Option<&'a str>,
    nested: Option<&'a str>,
    values: usize,
    arrow: bool,
}

pub(super) fn declaration(word: &str) -> Option<SymbolKind> {
    use SymbolKind::*;
    [
        Module,
        Premise,
        Principle,
        Outcome,
        Bundle,
        Term,
        Guard,
        Skill,
        Workflow,
        Loadout,
        Profile,
        Overlay,
        Vision,
        Decision,
        SoftwarePatch,
        Project,
    ]
    .into_iter()
    .find(|kind| kind.as_str() == word)
}

use awp_lang::declaration_fields as fields;

fn nested_fields(field: &str) -> &'static [&'static str] {
    match field {
        "phase" => &["exit"],
        "step" => &["title", "skill", "manual", "next"],
        _ => &[],
    }
}

fn choices(kind: SymbolKind, field: &str) -> &'static [&'static str] {
    match (kind, field) {
        (SymbolKind::Premise, "status") => &[
            "accepted",
            "proposed",
            "experimental",
            "deprecated",
            "superseded",
            "falsified",
        ],
        (_, "status") => &[
            "accepted",
            "proposed",
            "experimental",
            "deprecated",
            "superseded",
        ],
        (_, "scope") => &["global", "project", "repo"],
        (_, "frame") => &["positive", "balanced"],
        (_, "evidence") => &[
            "command_output",
            "artifact",
            "diff",
            "verdict",
            "measurement",
        ],
        (SymbolKind::Guard, "mode") => &["block", "warn", "audit"],
        (SymbolKind::Overlay, "mode") => &["as_is", "patched", "tenet_overlay"],
        _ => &[],
    }
}

fn targets(kind: SymbolKind, field: &str) -> &'static [SymbolKind] {
    use SymbolKind::*;
    match (kind, field) {
        (_, "terms" | "related" | "imports") => &[Term],
        (Project, "depends_on" | "related_to") => &[Project],
        (Project, "loadouts") => &[Loadout],
        (Project, "profiles") => &[Profile],
        (Loadout, "policies") => &[Policy],
        (Decision, "upstream") => &[Decision],
        (SoftwarePatch, "bug_premise") => &[Premise],
        (Decision | Guard, "serves" | "tensions") | (Vision | Principle, "from") => {
            &[Premise, Vision, Principle]
        }
        (Workflow, "use") | (_, "drop") => &[Principle],
        (_, "use") => &[Principle, Bundle],
        (_, "prove") => &[Outcome],
        (_, "from") => &[Premise],
        (Skill, "extends") => &[Skill],
        (Loadout, "extends") => &[Loadout],
        (Profile, "extends") => &[Profile],
        (_, "exclude") => &[Skill, Loadout, Policy, Principle, Bundle, Overlay, Guard],
        (Profile, "include") => &[Loadout],
        (_, "include" | "compiles_to") => &[Skill],
        _ => &[],
    }
}

impl<'a> Context<'a> {
    pub fn read(source: &'a str) -> Option<Self> {
        let mut context = Self::default();
        let mut tokens = tokens(source)?;
        if let Some((Token::Word(word), end)) = tokens.last().copied()
            && end == source.len()
        {
            context.prefix = word;
            tokens.pop();
        }
        for (token, _) in tokens {
            context.advance(token);
        }
        Some(context)
    }

    fn owner(&self) -> SymbolKind {
        self.header
            .first()
            .and_then(|word| declaration(word))
            .unwrap_or(SymbolKind::Module)
    }

    fn advance(&mut self, token: Token<'a>) {
        match (self.depth, token) {
            (_, Token::Open) => {
                self.depth += 1;
                self.nested = None;
                if self.depth == 1 {
                    self.field = None;
                }
                self.values = 0;
            }
            (_, Token::Close) => {
                self.depth = self.depth.saturating_sub(1);
                self.nested = None;
                self.values = 1;
                if self.depth == 0 {
                    self.header.clear();
                    self.field = None;
                }
            }
            (0, Token::Word(word)) => {
                self.header.push(word);
                if let ["module", name] = self.header[..] {
                    self.module = Some(name);
                    self.header.clear();
                }
            }
            (0, Token::Colon) => self.header.push(":"),
            (1, Token::Word(word)) if fields(self.owner()).contains(&word) => {
                self.field = Some(word);
                self.values = 0;
                self.arrow = false;
            }
            (2, Token::Word(word))
                if nested_fields(self.field.unwrap_or_default()).contains(&word) =>
            {
                self.nested = Some(word);
                self.values = 0;
            }
            (1, Token::Arrow) => {
                self.arrow = true;
                self.values = 0;
            }
            _ => self.values += 1,
        }
    }

    pub fn expected(&self) -> Expected {
        let owner = self.owner();
        let (symbols, keywords): (&'static [SymbolKind], Vec<&'static str>) = match self.depth {
            0 => self.header_choices(),
            1 => self.field_choices(owner),
            2 => match self.nested {
                Some("skill") if self.values == 0 => (&[SymbolKind::Skill], Vec::new()),
                Some("title" | "next" | "exit") if self.values == 0 => (&[], Vec::new()),
                _ => (&[], nested_fields(self.field.unwrap_or_default()).to_vec()),
            },
            _ => (&[], Vec::new()),
        };
        Expected {
            owner,
            symbols,
            keywords,
        }
    }

    fn header_choices(&self) -> (&'static [SymbolKind], Vec<&'static str>) {
        match self.header[..] {
            [] if self.module.is_none() => (&[], vec!["module"]),
            [] => (
                &[],
                vec![
                    "premise",
                    "decision",
                    "vision",
                    "software_patch",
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
                ],
            ),
            ["principle", _] => (&[], vec!["from"]),
            ["principle", _, "from"] => {
                (targets(SymbolKind::Principle, "from"), vec!["all", "any"])
            }
            ["principle", _, "from", ..] => (targets(SymbolKind::Principle, "from"), Vec::new()),
            ["skill", _, ":"] => (
                &[],
                vec![
                    "rule",
                    "workflow",
                    "prompt",
                    "router",
                    "reference",
                    "template",
                ],
            ),
            _ => (&[], Vec::new()),
        }
    }

    fn field_choices(&self, owner: SymbolKind) -> (&'static [SymbolKind], Vec<&'static str>) {
        let Some(field) = self.field else {
            return (&[], fields(owner));
        };
        if field == "route" && self.arrow {
            match self.values {
                0 => return (&[], vec!["invoke", "consult", "tell_user"]),
                1 => return (&[SymbolKind::Skill], Vec::new()),
                _ => return (&[], fields(owner)),
            }
        }
        let symbols = targets(owner, field);
        if self.values == 0 && field != "standalone" {
            return (symbols, choices(owner, field).to_vec());
        }
        let symbols = if matches!(field, "compiles_to" | "extends") {
            &[]
        } else {
            symbols
        };
        (symbols, fields(owner))
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '.')
}

fn tokens(source: &str) -> Option<Vec<(Token<'_>, usize)>> {
    let mut tokens = Vec::new();
    let mut at = 0;
    while let Some(c) = source[at..].chars().next() {
        let rest = &source[at..];
        let (token, length) = match c {
            '{' => (Token::Open, 1),
            '}' => (Token::Close, 1),
            ':' => (Token::Colon, 1),
            '-' if rest.starts_with("->") => (Token::Arrow, 2),
            '"' => (Token::Text, string(rest)?),
            c if c.is_alphanumeric() || c == '_' => {
                let length = rest
                    .char_indices()
                    .find(|&(offset, c)| !is_word(c) || rest[offset..].starts_with("->"))
                    .map_or(rest.len(), |(offset, _)| offset);
                (Token::Word(&rest[..length]), length)
            }
            _ => {
                at += c.len_utf8();
                continue;
            }
        };
        at += length;
        tokens.push((token, at));
    }
    Some(tokens)
}

fn string(rest: &str) -> Option<usize> {
    if let Some(body) = rest.strip_prefix("\"\"\"") {
        return body.find("\"\"\"").map(|end| end + 6);
    }
    let mut escaped = false;
    for (offset, c) in rest.char_indices().skip(1) {
        match c {
            '\n' => return Some(offset),
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return Some(offset + 1),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use awp_core::{FileId, SourceFile};

    #[test]
    fn every_offered_field_is_accepted_by_the_parser() {
        use SymbolKind::*;
        for kind in [
            Premise,
            Principle,
            Outcome,
            Bundle,
            Term,
            Guard,
            Skill,
            Workflow,
            Loadout,
            Profile,
            Overlay,
            Vision,
            Decision,
            SoftwarePatch,
        ] {
            let header = if kind == Skill { ": rule" } else { "" };
            for field in fields(kind) {
                assert!(awp_lang::keywords().contains(&field));
                let parsed = awp_lang::parse(&SourceFile::local(
                    FileId::new("probe.awp"),
                    "probe.awp",
                    format!("module probe {kind} Item {header} {{ {field}"),
                    1,
                ));
                let detail = format!("{:?}", parsed.diagnostics);
                assert!(
                    !detail.contains("Unexpected field"),
                    "{kind} {field}: {detail}"
                );
            }
        }
    }
}
