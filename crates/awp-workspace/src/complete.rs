mod context;

use crate::position::byte_at;
use awp_core::*;
use context::{Context, Expected};

pub fn completions(
    snapshot: &WorkspaceSnapshot,
    file: &FileId,
    line: usize,
    col: usize,
) -> Vec<CompletionCandidate> {
    let Some(source) = snapshot.file(file) else {
        return Vec::new();
    };
    let Some(context) =
        byte_at(&source.content, line, col).and_then(|end| Context::read(&source.content[..end]))
    else {
        return Vec::new();
    };
    let Expected {
        owner,
        symbols,
        keywords,
    } = context.expected();
    let prefix = context.prefix.to_lowercase();
    let matches = |text: &str| text.to_lowercase().starts_with(&prefix);
    let local = |info: &SymbolInfo| context.module == Some(info.module.as_str());
    let mut infos: Vec<_> = snapshot
        .symbols
        .iter()
        .filter(|info| symbols.contains(&info.kind))
        .collect();
    infos.sort_by_key(|info| (!local(info), &info.module, &info.symbol));
    let named = infos.into_iter().filter_map(|info| {
        let qualified = format!("{}.{}", info.module, info.symbol);
        if !matches(&info.symbol) && !matches(&qualified) {
            return None;
        }
        let text = if local(info) && !context.prefix.contains('.') {
            info.symbol.clone()
        } else {
            qualified
        };
        Some(CompletionCandidate {
            label: text.clone(),
            kind: info.kind,
            detail: info.summary.clone(),
            insert_text: text,
        })
    });
    let words = awp_lang::keywords()
        .iter()
        .filter(|word| keywords.contains(word) && matches(word))
        .map(|&word| {
            let kind = context::declaration(word).unwrap_or(owner);
            CompletionCandidate {
                label: word.to_owned(),
                kind,
                detail: owner.to_string(),
                insert_text: word.to_owned(),
            }
        });
    named.chain(words).collect()
}
