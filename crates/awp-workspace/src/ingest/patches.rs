use super::read;
use awp_core::*;
use serde_yaml_ng::Value;
use std::collections::BTreeMap;

pub(super) fn series(
    source: &SourceFile,
    files: &BTreeMap<&FileId, &SourceFile>,
    assets: &[CatalogAddOn],
) -> Option<PatchSeriesRecord> {
    let root = source.id.as_str().strip_suffix("index.json")?;
    let catalog = root.rsplit_once("/loadouts/")?.0;
    let index = read::json(source, &mut Vec::new())?;
    let file = |name: &str| {
        let id = FileId::try_from(format!("{root}{name}")).ok()?;
        files.contains_key(&id).then_some(id)
    };
    let patches = read::items(&index, "patches")
        .iter()
        .filter_map(|patch| {
            let id = read::text(patch, &["id"])?;
            let add_on_id = read::text(patch, &["addOnId"]);
            let asset = assets.iter().find(|asset| {
                Some(asset.id.as_str()) == add_on_id
                    && asset.span.file.as_str().strip_suffix("/catalog.json") == Some(catalog)
            });
            let mut patch_files = read::strings(patch, "files")
                .iter()
                .filter_map(|name| file(&format!("{id}/{name}")).or_else(|| file(name)))
                .collect::<Vec<_>>();
            if patch_files.is_empty() {
                patch_files.extend(file(&format!("{id}/change.patch")));
            }
            Some(PatchEntry {
                id: id.into(),
                add_on_id: add_on_id.map(Into::into),
                readme_file: file(&format!("{id}/README.md")),
                patch_files,
                behavior_checks: read::strings(patch, "behaviorChecks"),
                requires: asset.map_or_else(
                    || read::strings(patch, "requires"),
                    |asset| asset.requires.clone(),
                ),
            })
        })
        .collect();
    let product_id = read::text(&index, &["productId"])
        .unwrap_or_default()
        .to_owned();
    let upstream = assets.iter().find_map(|asset| match &asset.source {
        AddOnSource::Repository { url, revision, .. }
            if asset.patch_series.as_ref() == Some(&source.id) =>
        {
            Some((url.as_str(), revision.as_deref()))
        }
        _ => None,
    });
    Some(PatchSeriesRecord {
        upstream_url: read::text(&index, &["repo", "url"])
            .or_else(|| upstream.map(|u| u.0))
            .map(Into::into),
        upstream_pin: read::text(&index, &["pin", "revision"])
            .or_else(|| upstream.and_then(|u| u.1))
            .map(Into::into),
        id: read::text(&index, &["id"])
            .unwrap_or(&product_id)
            .to_owned(),
        product_id,
        artifact: read::text(&index, &["artifact"]).unwrap_or_default().into(),
        index_file: source.id.clone(),
        loadout: match &source.scope {
            Scope::Loadout(id) => Some(id.clone()),
            _ => None,
        },
        checks_file: file("checks.json"),
        patches,
    })
}

pub(super) fn runtime(series: &mut Vec<PatchSeriesRecord>, file: &FileId) {
    let Some((root, tail)) = file.as_str().rsplit_once("/runtime-patches/") else {
        return;
    };
    let product = tail
        .split('/')
        .next()
        .unwrap_or_default()
        .trim_end_matches(".patch");
    let dir = format!("{root}/runtime-patches/{product}");
    let entry = PatchEntry {
        id: read::file_name(file).trim_end_matches(".patch").into(),
        add_on_id: None,
        readme_file: None,
        patch_files: vec![file.clone()],
        behavior_checks: vec![],
        requires: vec![],
    };
    if let Some(group) = series.iter_mut().find(|group| group.id == dir) {
        group.patches.push(entry);
    } else {
        series.push(PatchSeriesRecord {
            upstream_url: None,
            upstream_pin: None,
            id: dir,
            product_id: product.into(),
            artifact: "runtime".into(),
            index_file: file.clone(),
            loadout: None,
            checks_file: None,
            patches: vec![entry],
        });
    }
}

pub(super) fn contracts(source: &SourceFile, root: &Value) -> Vec<AddOnContract> {
    let list = read::items(root, "contracts");
    let records = if root.get("contracts").is_some() {
        list
    } else {
        std::slice::from_ref(root)
    };
    records
        .iter()
        .filter_map(|item| {
            let id = read::text(item, &["id"])?;
            let mut providers = read::strings(item, "providers");
            if let Some(selector) = item.get("selector") {
                providers.extend(read::strings(selector, "addOnIds"));
            }
            Some(AddOnContract {
                id: id.into(),
                file: source.id.clone(),
                providers,
                title: read::text(item, &["title", "name"]).unwrap_or(id).into(),
                summary: read::text(item, &["summary", "description"])
                    .unwrap_or_default()
                    .into(),
            })
        })
        .collect()
}

pub(super) fn interactions(source: &SourceFile, root: &Value) -> Vec<AddOnInteraction> {
    read::items(root, "interactions")
        .iter()
        .filter_map(|item| {
            let text = |key: &str| read::text(item, &[key]).unwrap_or_default().to_owned();
            let mut contract_ids = Vec::new();
            let mut pending = vec![item];
            while let Some(value) = pending.pop() {
                match value {
                    Value::Mapping(map) => {
                        for (key, value) in map {
                            if matches!(
                                key.as_str(),
                                Some(
                                    "anyContractIds"
                                        | "allContractIds"
                                        | "contractIds"
                                        | "contractId"
                                )
                            ) {
                                for id in read::string_list(value) {
                                    if !contract_ids.contains(&id) {
                                        contract_ids.push(id);
                                    }
                                }
                            } else {
                                pending.push(value);
                            }
                        }
                    }
                    Value::Sequence(list) => pending.extend(list.iter().rev()),
                    _ => {}
                }
            }
            Some(AddOnInteraction {
                id: read::text(item, &["id"])?.into(),
                kind: text("kind"),
                severity: text("severity"),
                summary: text("summary"),
                guidance: text("guidance"),
                contract_ids,
                file: source.id.clone(),
            })
        })
        .collect()
}
