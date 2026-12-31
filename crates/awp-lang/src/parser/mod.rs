mod fields;

pub fn declaration_fields(kind: SymbolKind) -> Vec<&'static str> {
    let (required, optional) = fields::schema(kind);
    [required, optional].concat()
}

use crate::{
    ParsedFile,
    diagnostics::syntax,
    lexer::{Kind, Token, lex, through},
};
use awp_core::*;
use serde::de::{DeserializeOwned, value::StrDeserializer};
use std::{collections::BTreeMap, vec::IntoIter};

pub fn keywords() -> &'static [&'static str] {
    &[
        "module",
        "vision",
        "decision",
        "software_patch",
        "target_software",
        "why",
        "until",
        "scope",
        "global",
        "project",
        "depends_on",
        "related_to",
        "loadouts",
        "profiles",
        "repositories",
        "policies",
        "repo",
        "bug_premise",
        "summary",
        "review_trigger",
        "review_by",
        "superseded",
        "falsified",
        "area",
        "related",
        "imports",
        "terms",
        "premise",
        "statement",
        "when_false",
        "status",
        "priority",
        "confidence",
        "review_when",
        "experimental",
        "standalone",
        "accepted",
        "proposed",
        "deprecated",
        "owner",
        "principle",
        "from",
        "all",
        "any",
        "rule",
        "prefers",
        "over",
        "frame",
        "positive",
        "balanced",
        "ref",
        "outcome",
        "check",
        "evidence",
        "command_output",
        "artifact",
        "diff",
        "verdict",
        "measurement",
        "bundle",
        "use",
        "prove",
        "term",
        "label",
        "definition",
        "avoid",
        "guard",
        "prevents",
        "mode",
        "ratchet",
        "baseline",
        "block",
        "warn",
        "audit",
        "runs_at",
        "serves",
        "tensions",
        "skill",
        "workflow",
        "prompt",
        "router",
        "reference",
        "template",
        "title",
        "trigger",
        "description",
        "goal",
        "drop",
        "phase",
        "exit",
        "route",
        "invoke",
        "consult",
        "tell_user",
        "escalate",
        "attach",
        "note",
        "body",
        "step",
        "manual",
        "next",
        "loadout",
        "include",
        "extends",
        "exclude",
        "profile",
        "harness",
        "always_on_budget",
        "overlay",
        "upstream",
        "pin",
        "path",
        "as_is",
        "patched",
        "tenet_overlay",
        "drops",
        "because",
        "compiles_to",
    ]
}

pub(crate) struct Declaration {
    pub id: AnyEntityId,
    pub module: ModuleId,
    pub name: Token,
    pub span: Span,
    pub fields: Fields,
}

#[derive(Default)]
pub(crate) struct Fields {
    pub values: BTreeMap<String, Vec<Token>>,
    pub patch_scope: Option<SoftwarePatchScope>,
    pub grounding: Option<GroundingMode>,
    pub status: Option<PremiseStatus>,
    pub priority: Option<u8>,
    pub confidence: Option<u8>,
    pub frame: Option<FramingMode>,
    pub evidence: Option<EvidenceKind>,
    pub guard_mode: Option<GuardMode>,
    pub skill_kind: Option<SkillKind>,
    pub overlay_mode: Option<OverlayMode>,
    pub budget: Option<usize>,
    pub phases: Vec<Phase>,
    pub routes: Vec<PendingRoute>,
    pub notes: Vec<SkillNote>,
    pub steps: Vec<PendingStep>,
    pub drops: Vec<IntentionalDrop>,
    pub prose: Vec<Span>,
}

impl Fields {
    pub fn list(&self, key: &str) -> &[Token] {
        self.values.get(key).map(Vec::as_slice).unwrap_or_default()
    }

    pub fn text(&self, key: &str) -> Option<String> {
        self.list(key).first().map(|token| token.text.clone())
    }

    pub fn strings(&self, key: &str) -> Vec<String> {
        self.list(key)
            .iter()
            .map(|token| token.text.clone())
            .collect()
    }
}

pub(crate) struct PendingRoute {
    pub when: String,
    pub action: RouteAction,
    pub target: Token,
    pub span: Span,
}

pub(crate) struct PendingStep {
    pub step: WorkflowStep,
    pub skill: Option<Token>,
    pub next: Vec<Token>,
}

type Parse<T> = Result<T, ()>;

pub(crate) fn parse_file(file: &SourceFile) -> (ParsedFile, Vec<Declaration>) {
    let (tokens, diagnostics) = lex(file);
    let mut parser = Parser {
        previous: tokens[0].span.clone(),
        tokens: tokens.into_iter(),
        diagnostics,
    };
    let module = parser.module().ok();
    let mut declarations = Vec::new();
    if let Some(module) = &module {
        while !parser.at(Kind::End) {
            match parser.declaration(module) {
                Ok(declaration) => declarations.push(declaration),
                Err(()) => parser.recover(),
            }
        }
    }
    let parsed = ParsedFile {
        file: file.id.clone(),
        module,
        diagnostics: parser.diagnostics,
    };
    (parsed, declarations)
}

struct Parser {
    previous: Span,
    tokens: IntoIter<Token>,
    diagnostics: Vec<Diagnostic>,
}

fn choice<T: DeserializeOwned>(word: &str) -> Option<T> {
    T::deserialize(StrDeserializer::<serde::de::value::Error>::new(word)).ok()
}

impl Parser {
    fn current(&self) -> &Token {
        &self.tokens.as_slice()[0]
    }

    fn at(&self, kind: Kind) -> bool {
        self.current().kind == kind
    }

    fn bump(&mut self) -> Token {
        let token = self.tokens.next().unwrap();
        self.previous = token.span.clone();
        token
    }

    fn fail<T>(&mut self, detail: impl Into<String>) -> Parse<T> {
        self.diagnostics.push(syntax(&self.current().span, detail));
        Err(())
    }

    fn take(&mut self, kind: Kind, label: &str) -> Parse<Token> {
        if self.at(kind) {
            Ok(self.bump())
        } else {
            self.fail(format!("Expected {label}"))
        }
    }

    fn eat(&mut self, word: &str) -> bool {
        if self.at(Kind::Word) && self.current().text == word {
            self.bump();
            true
        } else {
            false
        }
    }

    fn symbol(&mut self, qualified: bool) -> Parse<Token> {
        let text = &self.current().text;
        if !self.at(Kind::Word)
            || (!qualified && text.contains('.'))
            || text.split('.').any(|part| kebab_slug(part).is_empty())
        {
            return self.fail("Expected a symbol");
        }
        Ok(self.bump())
    }

    fn literal(&mut self) -> Parse<Token> {
        self.take(Kind::Text, "a quoted string")
    }

    fn number(&mut self) -> Parse<usize> {
        if self.at(Kind::Word)
            && let Ok(value) = self.current().text.parse()
        {
            self.bump();
            Ok(value)
        } else {
            self.fail("Expected a nonnegative integer")
        }
    }

    fn enumeration<T: DeserializeOwned>(&mut self, label: &str) -> Parse<T> {
        if self.at(Kind::Word)
            && let Some(value) = choice(&self.current().text)
        {
            self.bump();
            Ok(value)
        } else {
            self.fail(format!("Expected {label}"))
        }
    }

    fn module(&mut self) -> Parse<ModuleId> {
        if !self.eat("module") {
            return self.fail("Start this file with module <name>");
        }
        Ok(ModuleId::new(self.symbol(true)?.text))
    }

    fn recover(&mut self) {
        while !self.at(Kind::End) {
            if self.at(Kind::Word)
                && choice::<SymbolKind>(&self.current().text).is_some()
                && self
                    .tokens
                    .as_slice()
                    .get(1)
                    .is_some_and(|next| next.kind == Kind::Word)
            {
                break;
            }
            self.bump();
        }
    }

    fn declaration(&mut self, module: &ModuleId) -> Parse<Declaration> {
        let start = self.bump();
        let Some(kind) = choice::<SymbolKind>(&start.text).filter(|_| start.kind == Kind::Word)
        else {
            self.diagnostics
                .push(syntax(&start.span, "Expected a declaration"));
            return Err(());
        };
        let name = self.symbol(false)?;
        let mut fields = Fields::default();
        let id: AnyEntityId = match kind {
            SymbolKind::Module => return self.fail("Only one module header is allowed"),
            SymbolKind::Vision => VisionId::canonical(module, &name.text).into(),
            SymbolKind::Decision => DecisionId::canonical(module, &name.text).into(),
            SymbolKind::SoftwarePatch => SoftwarePatchId::canonical(module, &name.text).into(),
            SymbolKind::Project => ProjectId::canonical(module, &name.text).into(),
            SymbolKind::Policy | SymbolKind::Adviser => {
                return self.fail(format!("{kind} declarations must be imported"));
            }
            SymbolKind::Premise => {
                if self.at(Kind::Text) {
                    fields
                        .values
                        .insert("statement".into(), vec![self.literal()?]);
                }
                PremiseId::canonical(module, &name.text).into()
            }
            SymbolKind::Principle => {
                if self.eat("from") {
                    fields.grounding = if self.eat("any") {
                        Some(GroundingMode::Any)
                    } else {
                        self.eat("all");
                        Some(GroundingMode::All)
                    };
                    fields.values.insert("from".into(), self.names(&[])?);
                }
                PrincipleId::canonical(module, &name.text).into()
            }
            SymbolKind::Outcome => OutcomeId::canonical(module, &name.text).into(),
            SymbolKind::Bundle => BundleId::canonical(module, &name.text).into(),
            SymbolKind::Term => TermId::canonical(module, &name.text).into(),
            SymbolKind::Guard => GuardId::canonical(module, &name.text).into(),
            SymbolKind::Skill => {
                self.take(Kind::Colon, "':' before the skill kind")?;
                fields.skill_kind = Some(self.enumeration("a skill kind")?);
                SkillId::canonical(module, &name.text).into()
            }
            SymbolKind::Workflow => WorkflowId::canonical(module, &name.text).into(),
            SymbolKind::Loadout => LoadoutId::canonical(module, &name.text).into(),
            SymbolKind::Profile => ProfileId::canonical(module, &name.text).into(),
            SymbolKind::Overlay => OverlayId::canonical(module, &name.text).into(),
        };
        self.take(Kind::Open, "'{'")?;
        self.fields(kind, &mut fields)?;
        self.take(Kind::Close, "'}'")?;
        let span = through(&start.span, &self.previous);
        if let Some(kind) = fields.skill_kind
            && !fields.values.contains_key("extends")
        {
            crate::check::skill_fields(
                kind,
                &span,
                |field| match field {
                    "trigger" | "body" => fields
                        .list(field)
                        .first()
                        .is_some_and(|token| !token.text.trim().is_empty()),
                    _ => fields.values.contains_key(field),
                },
                &mut self.diagnostics,
            );
        }
        Ok(Declaration {
            id,
            module: module.clone(),
            name,
            span,
            fields,
        })
    }
}
