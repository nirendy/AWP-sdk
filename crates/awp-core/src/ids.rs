use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InvalidId {
    Module,
    File,
    Source,
    Entity(SymbolKind),
}

impl fmt::Display for InvalidId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Module => f.write_str("invalid module ID"),
            Self::File => f.write_str("invalid file ID"),
            Self::Source => f.write_str("invalid source ID"),
            Self::Entity(kind) => write!(f, "invalid canonical {kind} ID"),
        }
    }
}

impl std::error::Error for InvalidId {}

macro_rules! identity {
    ($name:ident, $value:ident, $validate:expr) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String")]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Self {
                Self::try_from(value.into()).expect(stringify!($name))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = InvalidId;

            fn try_from($value: String) -> Result<Self, Self::Error> {
                $validate?;
                Ok(Self($value))
            }
        }

        impl FromStr for $name {
            type Err = InvalidId;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::try_from(value.to_owned())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

identity!(ModuleId, value, validate_module(&value));
identity!(
    SourceId,
    value,
    (!value.is_empty() && value == kebab_slug(&value))
        .then_some(())
        .ok_or(InvalidId::Source)
);

impl SourceId {
    pub fn canonical(symbol: &str) -> Self {
        Self::from_symbol(symbol).expect("SourceId")
    }

    pub fn from_symbol(symbol: &str) -> Result<Self, InvalidId> {
        Self::try_from(kebab_slug(symbol))
    }

    pub fn from_canonical(value: impl Into<String>) -> Result<Self, InvalidId> {
        Self::try_from(value.into())
    }
}

identity!(
    FileId,
    value,
    (!value.trim().is_empty() && !value.contains('\0'))
        .then_some(())
        .ok_or(InvalidId::File)
);

macro_rules! entities {
    ($($kind:ident($id:ident) => $tag:literal),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum SymbolKind {
            Module,
            $($kind),+
        }

        impl SymbolKind {
            pub const fn as_str(self) -> &'static str {
                match self {
                    Self::Module => "module",
                    $(Self::$kind => $tag),+
                }
            }
        }

        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum AnyEntityId {
            Module(ModuleId),
            $($kind($id)),+
        }

        impl AnyEntityId {
            pub fn as_str(&self) -> &str {
                match self {
                    Self::Module(id) => id.as_str(),
                    $(Self::$kind(id) => id.as_str()),+
                }
            }

            fn from_canonical(value: &str) -> Result<Self, InvalidId> {
                let tag = value.split_once('#').and_then(|(_, local)| local.split_once(':'));
                match tag.map(|(tag, _)| tag) {
                    $(Some($tag) => value.parse().map(Self::$kind),)+
                    _ => Err(InvalidId::Module),
                }
            }

            pub const fn kind(&self) -> SymbolKind {
                match self {
                    Self::Module(_) => SymbolKind::Module,
                    $(Self::$kind(_) => SymbolKind::$kind),+
                }
            }
        }

        $(
            identity!($id, value, validate_canonical(&value, SymbolKind::$kind));

            impl $id {
                pub fn canonical(module: &ModuleId, symbol: &str) -> Self {
                    Self::from_symbol(module, symbol).expect(stringify!($id))
                }

                pub fn from_symbol(module: &ModuleId, symbol: &str) -> Result<Self, InvalidId> {
                    let slug = kebab_slug(symbol);
                    if slug.is_empty() {
                        return Err(InvalidId::Entity(SymbolKind::$kind));
                    }
                    Ok(Self(format!("{module}#{}:{slug}", $tag)))
                }

                pub fn from_canonical(value: impl Into<String>) -> Result<Self, InvalidId> {
                    Self::try_from(value.into())
                }
            }

            impl From<$id> for AnyEntityId {
                fn from(value: $id) -> Self {
                    Self::$kind(value)
                }
            }
        )+
    };
}

entities! {
    Vision(VisionId) => "vision",
    Decision(DecisionId) => "decision",
    Premise(PremiseId) => "premise",
    Principle(PrincipleId) => "principle",
    Outcome(OutcomeId) => "outcome",
    Bundle(BundleId) => "bundle",
    Term(TermId) => "term",
    Guard(GuardId) => "guard",
    Skill(SkillId) => "skill",
    Workflow(WorkflowId) => "workflow",
    Loadout(LoadoutId) => "loadout",
    Profile(ProfileId) => "profile",
    Overlay(OverlayId) => "overlay",
    Policy(PolicyId) => "policy",
    Project(ProjectId) => "project",
    Adviser(AdviserId) => "adviser",
    SoftwarePatch(SoftwarePatchId) => "software_patch",
}

impl FromStr for AnyEntityId {
    type Err = InvalidId;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::from_canonical(value)
    }
}

impl From<ModuleId> for AnyEntityId {
    fn from(value: ModuleId) -> Self {
        Self::Module(value)
    }
}

impl fmt::Display for AnyEntityId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Display for SymbolKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

pub fn kebab_slug(symbol: &str) -> String {
    let mut slug = String::with_capacity(symbol.len());
    let mut chars = symbol.chars().peekable();
    let mut previous = None;
    while let Some(c) = chars.next() {
        if !c.is_alphanumeric() {
            previous = None;
            continue;
        }
        let starts_word = previous.is_none_or(|p: char| {
            c.is_uppercase()
                && (p.is_lowercase()
                    || p.is_numeric()
                    || chars.peek().is_some_and(|n| n.is_lowercase()))
        });
        if starts_word && !slug.is_empty() {
            slug.push('-');
        }
        slug.extend(c.to_lowercase().filter(|letter| letter.is_alphanumeric()));
        previous = Some(c);
    }
    slug
}

fn validate_module(module: &str) -> Result<(), InvalidId> {
    if module.is_empty()
        || module.contains(['#', ':', '\0'])
        || module.contains(char::is_whitespace)
    {
        Err(InvalidId::Module)
    } else {
        Ok(())
    }
}

fn validate_canonical(value: &str, kind: SymbolKind) -> Result<(), InvalidId> {
    let error = InvalidId::Entity(kind);
    let (module, suffix) = value.split_once('#').ok_or(error)?;
    validate_module(module)?;
    let (tag, slug) = suffix.split_once(':').ok_or(error)?;
    if tag != kind.as_str() || slug.is_empty() || slug != kebab_slug(slug) {
        return Err(error);
    }
    Ok(())
}

pub(crate) fn resolve_named<'a, T: 'a>(
    candidates: impl Iterator<Item = &'a T>,
    canonical: impl Fn(&T) -> &str,
    module: &str,
    name: &str,
) -> Result<&'a T, crate::DiagnosticCode> {
    let exact = name.contains('#');
    let (qualified, symbol) = name
        .rsplit_once('.')
        .map_or((None, name), |(m, n)| (Some(m), n));
    let slug = kebab_slug(symbol);
    let mut local: Vec<&T> = Vec::new();
    let mut distant: Vec<&T> = Vec::new();
    for item in candidates {
        let id = canonical(item);
        if exact {
            if id == name {
                return Ok(item);
            }
            continue;
        }
        let (owner, kind_slug) = id.split_once('#').unwrap();
        if qualified.is_some_and(|m| m != owner) || kind_slug.split_once(':').unwrap().1 != slug {
            continue;
        }
        let is_local = owner == module || qualified.is_some();
        let found = if is_local { &mut local } else { &mut distant };
        if !found.iter().any(|known| canonical(known) == id) {
            found.push(item);
        }
    }
    let found = if local.is_empty() { distant } else { local };
    let symbol = name.to_owned();
    match found[..] {
        [item] => Ok(item),
        [] => Err(crate::DiagnosticCode::UnresolvedSymbol { symbol }),
        _ => Err(crate::DiagnosticCode::DuplicateSymbol { symbol }),
    }
}

impl ProjectId {
    pub fn resolve<'a>(
        &self,
        candidates: impl Iterator<Item = &'a Self>,
        name: &str,
    ) -> Option<&'a Self> {
        resolve_named(
            candidates,
            Self::as_str,
            self.as_str().split_once('#').unwrap().0,
            name,
        )
        .ok()
    }
}
