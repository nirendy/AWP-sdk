use crate::validation;
use anyhow::{Context, Result, ensure};
use awp_core::{FileId, OverlayMode, SourceFile, WorkspaceSnapshot, kebab_slug};
use awp_workspace::is_editable;
use serde::{Deserialize, Serialize};
use serde_json::json;
use serde_yaml_ng::Value;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalSkillRequest {
    pub id: String,
    pub name: String,
    pub description: String,
    pub reason: String,
    pub repo_url: String,
    pub revision: String,
    pub path: String,
    pub compatibility: Vec<String>,
    pub target_loadout: Option<String>,
    pub mode: OverlayMode,
}

type Edit = (FileId, String);

pub fn stage_external_skill(
    snapshot: &WorkspaceSnapshot,
    request: &ExternalSkillRequest,
) -> Result<Vec<Edit>> {
    let slug = request.validate()?;
    let mut catalogs = snapshot
        .files
        .iter()
        .filter_map(|file| {
            let root = file.id.as_str().strip_suffix("catalog/catalog.json")?;
            (root.is_empty() || root.ends_with('/')).then_some((file, root))
        })
        .peekable();
    if catalogs.peek().is_none() {
        return Ok(vec![overlay(snapshot, request, slug)?]);
    }
    let mut candidates = catalogs.filter_map(|(catalog, root)| {
        let manifest = match &request.target_loadout {
            None => None,
            Some(name) => Some(snapshot.file(&FileId::new(format!(
                "{root}catalog/loadouts/{name}/.awp/loadout.json"
            )))?),
        };
        Some((catalog, root, manifest))
    });
    let (catalog, root, manifest) = candidates.next().context("No catalog has that loadout")?;
    ensure!(
        candidates.next().is_none(),
        "More than one catalog matches the request"
    );
    ensure!(is_editable(catalog), "The catalog is read-only");
    let mut data: Value = serde_json::from_str(&catalog.content)?;
    let assets = data
        .get_mut("assets")
        .and_then(Value::as_sequence_mut)
        .context("Expected a catalog assets array")?;
    let id = format!("skill:{slug}");
    ensure!(
        !assets.iter().any(|asset| asset["id"] == id.as_str()
            || (asset["kind"] == "skill" && asset["installName"] == slug)),
        "Skill {slug} already exists"
    );
    let mut source = json!({"type":"repository","url":request.repo_url,"revision":request.revision,"path":request.path});
    match request.mode {
        OverlayMode::AsIs => {}
        OverlayMode::Patched => {
            let name = request
                .target_loadout
                .as_deref()
                .context("A patched import needs the loadout that owns the patch series")?;
            let index = format!("catalog/loadouts/{name}/patches/index.json");
            ensure!(
                snapshot
                    .patch_series_for_file(&FileId::new(format!("{root}{index}")))
                    .is_some(),
                "Missing patch series {index}"
            );
            source["patches"] = json!(index);
        }
        OverlayMode::TenetOverlay => anyhow::bail!("Tenet overlays require an .awp workspace"),
    }
    assets.push(serde_yaml_ng::to_value(json!({
        "id":id,"kind":"skill","name":request.name,"installName":slug,
        "description":request.description,"reason":request.reason,"source":source,
        "materialization":"reference","versionPolicy":{"type":"pin","value":request.revision},
        "ownership":"upstream","compatibility":request.compatibility,"status":"active",
        "provenance":{"origin":"import","source_upstream":request.repo_url,"source_commit":request.revision}
    }))?);
    let mut edits = vec![updated(catalog, &data)?];
    if let Some(file) = manifest {
        ensure!(is_editable(file), "The loadout is read-only");
        let mut data: Value = serde_json::from_str(&file.content)?;
        let about = if data.get("loadout").is_some() {
            &mut data["loadout"]
        } else {
            &mut data
        };
        let fields = about
            .as_mapping_mut()
            .context("Expected a loadout object")?;
        let members = fields
            .entry(Value::String("members".into()))
            .or_insert_with(|| Value::Sequence(Vec::new()))
            .as_sequence_mut()
            .context("Expected a loadout members array")?;
        if !members
            .iter()
            .any(|member| member["kind"] == "addOn" && member["ref"] == id.as_str())
        {
            members.push(serde_yaml_ng::to_value(json!({"kind":"addOn","ref":id}))?);
            edits.push(updated(file, &data)?);
        }
    }
    Ok(edits)
}

fn updated(file: &SourceFile, data: &Value) -> Result<Edit> {
    Ok((
        file.id.clone(),
        format!("{}\n", serde_json::to_string_pretty(data)?),
    ))
}

impl ExternalSkillRequest {
    fn validate(&self) -> Result<&str> {
        let slug = self.id.strip_prefix("skill:").unwrap_or(&self.id);
        ensure!(
            !slug.is_empty() && kebab_slug(slug) == slug,
            "Expected a skill slug"
        );
        for value in [&self.name, &self.description, &self.reason]
            .into_iter()
            .chain(&self.compatibility)
        {
            ensure!(
                !value.trim().is_empty() && !value.contains(char::is_control),
                "Expected nonempty single-line text"
            );
        }
        ensure!(
            (self.repo_url.starts_with("https://") && !self.repo_url.contains('@'))
                || self.repo_url.starts_with("ssh://")
                || self.repo_url.starts_with("git@"),
            "Expected an HTTPS or SSH repository"
        );
        validation::repository(&self.repo_url)?;
        validation::branch_name(&self.revision)?;
        if self.path != "." {
            validation::relative(&self.path)?;
        }
        ensure!(
            self.path
                .chars()
                .all(|c| c.is_alphanumeric() || "/-_.+".contains(c)),
            "Invalid skill path"
        );
        if let Some(name) = &self.target_loadout {
            validation::relative(name)?;
            ensure!(!name.contains('/'), "Expected a loadout name");
        }
        Ok(slug)
    }
}

fn overlay(
    snapshot: &WorkspaceSnapshot,
    request: &ExternalSkillRequest,
    slug: &str,
) -> Result<Edit> {
    ensure!(
        request.target_loadout.is_none(),
        "A loadout import needs a catalog"
    );
    let mut skills = snapshot.skills.iter().filter(|skill| {
        kebab_slug(&skill.symbol) == slug && skill.span.file.as_str().ends_with(".awp")
    });
    let target = skills.next();
    ensure!(skills.next().is_none(), "Ambiguous target skill");
    ensure!(
        !snapshot
            .overlays
            .iter()
            .any(|item| kebab_slug(&item.symbol) == format!("{slug}-source")),
        "Overlay already exists"
    );
    let existing = target
        .and_then(|skill| snapshot.file(&skill.span.file))
        .or_else(|| {
            snapshot
                .files
                .iter()
                .filter(|file| is_editable(file) && file.id.as_str().ends_with(".awp"))
                .min_by_key(|file| !file.id.as_str().ends_with("overlays.awp"))
        });
    let (file, mut content) = if let Some(file) = existing {
        ensure!(is_editable(file), "The overlay target is read-only");
        (file.id.clone(), file.content.clone())
    } else {
        ensure!(
            snapshot.files.is_empty() && snapshot.root_path.is_some(),
            "No writable .awp source"
        );
        (FileId::new("overlays.awp"), "module overlays\n".into())
    };
    let symbol = if let Some(skill) = target {
        &skill.symbol
    } else {
        let title = serde_json::to_string(&request.name)?;
        let trigger = serde_json::to_string(&request.description)?;
        let goal = serde_json::to_string(&request.reason)?;
        content.push_str(&format!(
            "\nskill {slug} : rule {{\n  title {title}\n  trigger {trigger}\n  goal {goal}\n}}\n"
        ));
        slug
    };
    let url = serde_json::to_string(&request.repo_url)?;
    let pin = serde_json::to_string(&request.revision)?;
    let path = serde_json::to_string(&request.path)?;
    let mode = match request.mode {
        OverlayMode::AsIs => "as_is",
        OverlayMode::Patched => "patched",
        OverlayMode::TenetOverlay => "tenet_overlay",
    };
    content.push_str(&format!("\noverlay {slug}-source {{\n  upstream {url}\n  pin {pin}\n  path {path}\n  mode {mode}\n  compiles_to {symbol}\n}}\n"));
    Ok((file, content))
}
