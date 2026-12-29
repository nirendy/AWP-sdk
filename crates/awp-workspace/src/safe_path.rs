use anyhow::{Result, bail};
use std::path::Path;

pub(crate) const SKILL: &str = "SKILL.md";
pub(crate) const GRAPH: &str = "graph.json";
pub(crate) const MANIFEST: &str = ".awp-manifest.json";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SafeRelPath(String);

impl SafeRelPath {
    pub(crate) fn parse(path: &str) -> Result<Self> {
        let bytes = path.as_bytes();
        let has_drive = bytes.get(1) == Some(&b':') && bytes[0].is_ascii_alphabetic();
        let is_plain = path
            .split('/')
            .all(|part| !part.trim().is_empty() && !matches!(part, "." | ".."));
        if has_drive || !is_plain || path.contains(['\\', '\0']) {
            bail!("{path:?} is not a relative path inside its folder");
        }
        Ok(Self(path.to_owned()))
    }

    pub(crate) fn companion(path: &str) -> Result<Self> {
        let safe = Self::parse(path)?;
        if let Some(name) = safe.parts().find(|part| {
            [SKILL, GRAPH, MANIFEST]
                .iter()
                .any(|reserved| part.eq_ignore_ascii_case(reserved))
        }) {
            bail!("{path:?} uses the reserved output name {name}");
        }
        Ok(safe)
    }

    pub(crate) fn beside(&self, companion: &Self) -> Self {
        match self.0.rsplit_once('/') {
            Some((folder, _)) => Self(format!("{folder}/{}", companion.0)),
            None => companion.clone(),
        }
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn parts(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }

    pub(crate) fn folders(&self) -> impl Iterator<Item = Self> {
        self.0
            .match_indices('/')
            .map(|(end, _)| Self(self.0[..end].to_owned()))
    }

    pub(crate) fn under(&self, base: &Path) -> std::path::PathBuf {
        base.join(&self.0)
    }
}
