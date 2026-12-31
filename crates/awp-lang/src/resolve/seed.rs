use super::Resolver;
use awp_core::*;
use std::collections::BTreeMap;

impl Resolver {
    pub fn seeded(snapshot: &mut WorkspaceSnapshot) -> Self {
        let mut resolver = Self::default();
        let files: BTreeMap<_, _> = snapshot.files.iter().map(|file| (&file.id, file)).collect();
        let mut existing: BTreeMap<_, _> = snapshot
            .symbols
            .drain(..)
            .map(|s| (s.id.clone(), s))
            .collect();
        for info in existing.values_mut() {
            let file = info.span.as_ref().and_then(|span| files.get(&span.file));
            if let Some(file) = file {
                info.scope = file.scope.clone();
            }
        }
        macro_rules! seed {
            (@label $item:ident, $field:ident) => { Some($item.$field.clone()) };
            (@label $item:ident) => { None };
            ($items:ident, $summary:ident $(, $label:ident)?) => {
                snapshot.$items.retain(|item| {
                    let id = AnyEntityId::from(item.id.clone());
                    let file = files.get(&item.span.file).copied();
                    let info = existing.remove(&id).unwrap_or_else(|| SymbolInfo {
                        display_name: seed!(@label item $(, $label)?),
                        kind: id.kind(),
                        id,
                        symbol: item.symbol.clone(),
                        module: item.module.clone(),
                        summary: item.$summary.clone(),
                        span: Some(seed_span(file, &item.span, &item.symbol)),
                        scope: file.map(|file| file.scope.clone()).unwrap_or_default(),
                    });
                    resolver.register(info)
                });
                snapshot.$items.sort_by(|a, b| a.id.cmp(&b.id));
            };
        }
        let mut patches = std::mem::take(&mut snapshot.software_patches);
        patches.retain(|patch| {
            let (module, slug) = patch.id.as_str().split_once('#').unwrap();
            let symbol = slug.trim_start_matches("software_patch:");
            resolver.register(SymbolInfo {
                display_name: Some(patch.name.clone()),
                kind: SymbolKind::SoftwarePatch,
                id: patch.id.clone().into(),
                module: ModuleId::new(module),
                symbol: symbol.into(),
                summary: patch.why.clone(),
                span: patch.span.as_ref().map(|span| {
                    let file = files.get(&span.file).copied();
                    seed_span(file, span, symbol)
                }),
                scope: snapshot.patch_owner(patch),
            })
        });
        snapshot.software_patches = patches;
        snapshot
            .policies
            .retain(|policy| resolver.register(crate::project::policy_symbol(policy)));
        seed!(visions, statement);
        seed!(decisions, summary, title);
        seed!(premises, statement);
        seed!(principles, rule);
        seed!(outcomes, check);
        seed!(bundles, symbol);
        seed!(terms, definition, label);
        seed!(guards, prevents);
        seed!(skills, title, title);
        seed!(workflows, title, title);
        seed!(loadouts, symbol);
        seed!(profiles, symbol);
        seed!(overlays, upstream);
        macro_rules! catalog {
            ($items:ident) => {
                for item in &snapshot.$items {
                    existing
                        .entry(item.id.clone().into())
                        .or_insert_with_key(|id| {
                            let file = files.get(&item.span.file).copied();
                            SymbolInfo {
                                display_name: Some(item.name.clone()),
                                id: id.clone(),
                                kind: id.kind(),
                                symbol: item.slug.clone(),
                                module: ModuleId::new(id.as_str().split_once('#').unwrap().0),
                                summary: item.name.clone(),
                                span: Some(seed_span(file, &item.span, &item.slug)),
                                scope: file.map_or(&item.scope, |file| &file.scope).clone(),
                            }
                        });
                }
            };
        }
        catalog!(projects);
        catalog!(advisers);
        for info in existing.into_values() {
            resolver.register(info);
        }
        resolver
    }
}

fn seed_span(file: Option<&SourceFile>, span: &Span, symbol: &str) -> Span {
    if let Some(file) = file
        && let Some(raw) = file.content.get(span.start_byte..span.end_byte)
        && let Some(start) = raw.find(symbol)
    {
        return crate::glossary::subspan(span, raw, start, start + symbol.len());
    }
    span.clone()
}
