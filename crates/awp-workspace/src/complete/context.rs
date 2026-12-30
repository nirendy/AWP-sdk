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
        Module, Premise, Principle, Outcome, Bundle, Term, Guard, Skill, Workflow, Loadout,
        Profile, Overlay,
    ]
    .into_iter()
    .find(|kind| kind.as_str() == word)
}

pub(super) fn fields(kind: SymbolKind) -> &'static [&'static str] {
    use SymbolKind::*;
    match kind {
        Module | Project | Adviser | Vision | Decision => &[],
        Premise => &[
            "statement",
            "when_false",
            "status",
            "priority",
            "confidence",
            "review_when",
            "owner",
        ],
        Principle => &[
            "rule",
            "prefers",
            "over",
            "frame",
            "ref",
            "standalone",
            "status",
            "priority",
            "confidence",
            "review_when",
        ],
        Outcome => &["check", "evidence"],
        Bundle => &["use", "prove"],
        Term => &["definition", "label", "avoid"],
        Guard => &["prevents", "mode", "runs_at", "check", "serves", "tensions"],
        Skill => &[
            "trigger",
            "title",
            "description",
            "goal",
            "use",
            "drop",
            "prove",
            "phase",
            "route",
            "escalate",
            "attach",
            "note",
            "body",
        ],
        Workflow => &["step", "title", "goal", "use", "from"],
        Loadout => &["include", "use"],
        Profile => &["harness", "include", "always_on_budget"],
        Overlay => &["upstream", "pin", "path", "mode", "compiles_to", "drops"],
    }
}

fn nested_fields(field: &str) -> &'static [&'static str] {
    match field {
        "phase" => &["exit"],
        "step" => &["title", "skill", "manual", "next"],
        _ => &[],
    }
}

fn choices(kind: SymbolKind, field: &str) -> &'static [&'static str] {
    match (kind, field) {
        (_, "status") => &["accepted", "proposed", "experimental", "deprecated"],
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
        (Workflow, "use") | (_, "drop" | "serves" | "tensions") => &[Principle],
        (_, "use") => &[Principle, Bundle],
        (_, "prove") => &[Outcome],
        (_, "from") => &[Premise],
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
            ["principle", _, "from"] => (&[SymbolKind::Premise], vec!["all", "any"]),
            ["principle", _, "from", ..] => (&[SymbolKind::Premise], Vec::new()),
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
            return (&[], fields(owner).to_vec());
        };
        if field == "route" && self.arrow {
            match self.values {
                0 => return (&[], vec!["invoke", "consult", "tell_user"]),
                1 => return (&[SymbolKind::Skill], Vec::new()),
                _ => return (&[], fields(owner).to_vec()),
            }
        }
        let symbols = targets(owner, field);
        if self.values == 0 && field != "standalone" {
            return (symbols, choices(owner, field).to_vec());
        }
        let symbols = if field == "compiles_to" { &[] } else { symbols };
        (symbols, fields(owner).to_vec())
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
            Premise, Principle, Outcome, Bundle, Term, Guard, Skill, Workflow, Loadout, Profile,
            Overlay,
        ] {
            let header = if kind == Skill { ": rule" } else { "" };
            for field in fields(kind) {
                assert!(awp_lang::keywords().contains(field));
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
