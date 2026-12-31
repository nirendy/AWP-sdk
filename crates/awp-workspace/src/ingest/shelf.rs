use super::read;
use crate::position::span;
use awp_core::*;
use serde_yaml_ng::Value;

pub(super) struct Shelf<'a> {
    loadouts: &'a [Loadout],
    pub references: Vec<SymbolReference>,
    pub diagnostics: Vec<Diagnostic>,
}

impl<'a> Shelf<'a> {
    pub fn new(loadouts: &'a [Loadout]) -> Self {
        Self {
            loadouts,
            references: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    pub fn holds(&self, id: &LoadoutId) -> bool {
        self.loadouts.iter().any(|loadout| &loadout.id == id)
    }

    pub fn bind(
        &mut self,
        source: &SourceFile,
        module: &ModuleId,
        from: usize,
        citations: &[&str],
    ) -> Vec<LoadoutId> {
        let mut bound = Vec::new();
        for citation in citations {
            let slug = citation.strip_prefix("loadout:").unwrap_or(citation);
            let range = read::quoted(&source.content, from, citation).unwrap_or_default();
            let recorded = match self.find(module, slug)[..] {
                [found] => {
                    self.references.push(SymbolReference {
                        symbol_id: found.id.clone().into(),
                        span: span(source, range),
                    });
                    Some(found.id.clone())
                }
                [] => {
                    if !self.loadouts.is_empty() {
                        self.diagnostics.push(read::warning(
                            source,
                            range,
                            DiagnosticCode::UnresolvedSymbol {
                                symbol: slug.to_owned(),
                            },
                        ));
                    }
                    let qualified = slug.parse().ok();
                    qualified.or_else(|| LoadoutId::from_symbol(module, slug).ok())
                }
                ref several => {
                    let ids = several.iter().map(|loadout| &loadout.id);
                    let diagnostic = read::ambiguous(source, range, slug, ids);
                    self.diagnostics.push(diagnostic);
                    None
                }
            };
            extend(&mut bound, recorded);
        }
        bound
    }

    pub fn base(
        &mut self,
        source: &SourceFile,
        module: &ModuleId,
        value: &Value,
    ) -> Option<LoadoutId> {
        let name = read::text(value, &["extends"])?;
        let from = read::quoted(&source.content, 0, "extends").map_or(0, |range| range.start);
        let bound = self.bind(source, module, from, &[name]);
        bound.into_iter().find(|id| self.holds(id))
    }

    pub fn excluded(&mut self, source: &SourceFile, module: &ModuleId, name: &str) -> Vec<String> {
        let is_loadout = name.starts_with("loadout:")
            || (!name.contains(':') && !self.find(module, name).is_empty());
        if !is_loadout {
            return vec![name.to_owned()];
        }
        let from = read::quoted(&source.content, 0, "exclude").map_or(0, |range| range.start);
        let bound = self.bind(source, module, from, &[name]);
        let known = bound.iter().filter(|id| self.holds(id));
        known.map(ToString::to_string).collect()
    }

    fn find(&self, module: &ModuleId, slug: &str) -> Vec<&'a Loadout> {
        let loadouts = self.loadouts.iter();
        if let Some(exact) = loadouts.clone().find(|item| item.id.as_str() == slug) {
            return vec![exact];
        }
        let named = loadouts
            .filter(|item| kebab_slug(&item.symbol) == kebab_slug(slug))
            .collect();
        let near = read::narrow(named, |item| &item.module == module);
        read::narrow(near, |item| item.symbol == slug)
    }
}

pub(super) fn members(value: &Value) -> Vec<&str> {
    members_of(value, "loadout")
}

pub(super) fn members_of<'a>(value: &'a Value, kind: &str) -> Vec<&'a str> {
    read::items(value, "members")
        .iter()
        .filter(|member| read::text(member, &["kind"]) == Some(kind))
        .filter_map(|member| read::text(member, &["ref"]))
        .collect()
}

pub(super) fn add_ons(value: &Value) -> Vec<String> {
    let mut ids = Vec::new();
    let refs = read::items(value, "members")
        .iter()
        .filter(|member| read::text(member, &["kind"]).is_some_and(|kind| kind != "loadout"))
        .filter_map(|member| read::text(member, &["ref"]));
    extend(&mut ids, refs.map(str::to_owned));
    ids
}

pub(super) fn extend<T: PartialEq>(bound: &mut Vec<T>, more: impl IntoIterator<Item = T>) {
    for id in more {
        if !bound.contains(&id) {
            bound.push(id);
        }
    }
}
