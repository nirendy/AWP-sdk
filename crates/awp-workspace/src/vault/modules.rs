use awp_core::{FileId, ModuleId, kebab_slug};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn names<'a>(files: impl Iterator<Item = &'a FileId>) -> BTreeMap<FileId, ModuleId> {
    let paths: BTreeMap<_, _> = files.map(|file| (file.clone(), segments(file))).collect();
    let distinct: BTreeSet<_> = paths.values().cloned().collect();
    paths
        .into_iter()
        .map(|(file, path)| {
            let name = (1..=path.len())
                .map(|length| &path[path.len() - length..])
                .find(|suffix| distinct.iter().filter(|p| p.ends_with(suffix)).count() == 1)
                .unwrap_or(&path);
            (file, ModuleId::new(name.join(".")))
        })
        .collect()
}

fn segments(file: &FileId) -> Vec<String> {
    let mut parts: Vec<&str> = file.as_str().split('/').skip(1).collect();
    let stem = parts
        .pop()
        .and_then(|name| name.rsplit_once('.'))
        .map_or("", |(stem, _)| stem);
    if let Some(&directory @ ("tenets" | "glossary")) = parts.last() {
        parts.pop();
        if stem != directory {
            parts.push(stem);
        }
    }
    let segments: Vec<_> = parts
        .into_iter()
        .filter(|part| !part.starts_with('.'))
        .map(kebab_slug)
        .filter(|part| !part.is_empty())
        .collect();
    if segments.is_empty() {
        vec!["vault".to_owned()]
    } else {
        segments
    }
}
