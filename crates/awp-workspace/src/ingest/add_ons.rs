use super::{catalog::Catalog, read};
use crate::{layout::CATALOG_INDEX, position::span};
use awp_core::*;

impl Catalog<'_> {
    pub fn assets(
        &self,
        loadouts: &[Loadout],
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<CatalogAddOn> {
        let mut assets = Vec::new();
        for index in self
            .folders
            .values()
            .filter_map(|folder| folder.get(CATALOG_INDEX))
        {
            let mut from = 0;
            for asset in read::items(&index.value, "assets") {
                let Some(id) = read::text(asset, &["id"]) else {
                    continue;
                };
                let range = read::quoted(&index.source.content, from, id).unwrap_or_default();
                from = range.end;
                let parsed = serde_yaml_ng::from_value::<Asset>(asset.clone());
                let mut fields = match parsed {
                    Ok(asset) => asset,
                    Err(error) => {
                        diagnostics.push(read::warning(
                            index.source,
                            range,
                            DiagnosticCode::SyntaxError {
                                detail: format!("Invalid add-on {id}: {error}"),
                            },
                        ));
                        continue;
                    }
                };
                let mut patches = asset
                    .get("config")
                    .and_then(|config| read::text(config, &["indexPath"]));
                if let AddOnSource::Repository {
                    revision,
                    patches_index,
                    ..
                } = &mut fields.source
                {
                    if revision.is_none()
                        && let Some(policy) = asset.get("versionPolicy")
                    {
                        *revision = read::text(policy, &["value"]).map(Into::into);
                    }
                    patches = patches_index.as_deref().or(patches);
                }
                let root = index
                    .source
                    .id
                    .as_str()
                    .strip_suffix("catalog/catalog.json")
                    .unwrap_or_default();
                let patch_series =
                    patches.and_then(|path| FileId::try_from(format!("{root}{path}")).ok());
                let bound = loadouts
                    .iter()
                    .filter(|loadout| {
                        loadout.module == index.module
                            && loadout.add_ons.iter().any(|key| key == id)
                    })
                    .map(|item| item.id.clone())
                    .collect();
                let slug = id.split_once(':').map_or(id, |(_, name)| name);
                let text = |key: &str| read::text(asset, &[key]).unwrap_or_default().to_owned();
                assets.push(CatalogAddOn {
                    id: id.to_owned(),
                    kind: fields.kind,
                    name: read::text(asset, &["name"]).unwrap_or(slug).into(),
                    install_name: read::text(asset, &["installName"]).unwrap_or(slug).into(),
                    description: text("description"),
                    reason: text("reason"),
                    ownership: text("ownership"),
                    status: text("status"),
                    triage: read::text(asset, &["triage"]).map(Into::into),
                    compatibility: read::strings(asset, "compatibility"),
                    source: fields.source,
                    requires: read::strings(asset, "requires"),
                    loadouts: bound,
                    patch_series,
                    span: span(index.source, range),
                });
            }
        }
        assets
    }
}

#[derive(serde::Deserialize)]
struct Asset {
    kind: AddOnKind,
    #[serde(default = "local")]
    source: AddOnSource,
}

fn local() -> AddOnSource {
    AddOnSource::Local {
        path: String::new(),
    }
}

pub(super) fn overlay(asset: &CatalogAddOn, module: ModuleId, skills: &[Skill]) -> Option<Overlay> {
    if asset.kind != AddOnKind::Skill {
        return None;
    }
    let (upstream, path, pin, mode) = match &asset.source {
        AddOnSource::Local { .. } => return None,
        AddOnSource::Repository {
            url,
            path,
            revision,
            patches_index,
        } => (
            url.clone(),
            path.clone(),
            revision.clone().unwrap_or_default(),
            if patches_index.is_some() {
                OverlayMode::Patched
            } else {
                OverlayMode::AsIs
            },
        ),
        AddOnSource::Npx { spec } => (
            spec.clone(),
            String::new(),
            spec.rsplit_once('@')
                .filter(|(name, _)| !name.is_empty())
                .map(|(_, pin)| pin.to_owned())
                .unwrap_or_default(),
            OverlayMode::AsIs,
        ),
    };
    let symbol = asset.id.strip_prefix("skill:").unwrap_or(&asset.id);
    let installed = skills
        .iter()
        .filter(|skill| {
            read::source_of(&skill.module) == module.as_str()
                && skill.module.as_str().contains(".loadouts.")
                && [skill.symbol.as_str(), read::folder_name(&skill.span.file)]
                    .iter()
                    .any(|name| *name == asset.install_name || *name == symbol)
        })
        .find(|skill| {
            asset.loadouts.is_empty()
                || asset.loadouts.iter().any(|id| {
                    read::module(&Scope::Loadout(id.clone())).as_ref() == Some(&skill.module)
                })
        });
    let target = installed
        .map(|skill| skill.id.clone())
        .or_else(|| SkillId::from_symbol(&module, symbol).ok())?;
    Some(Overlay {
        id: OverlayId::from_symbol(&module, symbol).ok()?,
        symbol: symbol.into(),
        module,
        upstream,
        path,
        pin,
        mode,
        drops: Vec::new(),
        target,
        span: asset.span.clone(),
    })
}
