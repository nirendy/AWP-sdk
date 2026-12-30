use super::*;

pub(crate) fn is_patch_file(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|n| n.to_str()),
        Some("software-patches.yaml" | "software-patches.yml")
    )
}

pub(super) fn import(
    document: &Document<'_>,
    citations: &Citations,
    patches: &mut Vec<SoftwarePatch>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let source = document.source;
    for record in document.records("software_patches", "id") {
        let mut value = record.value.clone();
        let key = record.key;
        let id = if key.contains('#') {
            key.parse()
        } else {
            SoftwarePatchId::from_symbol(&document.module, key)
        };
        let Ok(id) = id else {
            diagnostics.push(document.incomplete(&record, "id"));
            continue;
        };
        if !value.is_mapping() {
            diagnostics.push(document.incomplete(&record, "a patch record"));
            continue;
        }
        value["id"] = Value::String(id.to_string());
        if value.get("name").is_none() {
            value["name"] = Value::String(key.to_owned());
        }
        if let Some(citation) = record.text(&["bug_premise"])
            && let Some(Cited {
                id: AnyEntityId::Premise(id),
                ..
            }) = citations.resolve(&source.id, &citation)
        {
            value["bug_premise"] = Value::String(id.to_string());
        }
        if value.get("scope").is_none()
            && let Scope::Project(project) = &source.scope
        {
            value["scope"] = serde_yaml_ng::to_value(SoftwarePatchScope::Project {
                project: project.clone(),
            })
            .unwrap();
        }
        if let Err(code) = confidence(&value) {
            diagnostics.push(document.finding(record.range.clone(), code));
            value["confidence"] = Value::Null;
        }
        match serde_yaml_ng::from_value::<SoftwarePatch>(value) {
            Ok(mut patch) => {
                patch.file = Some(source.id.clone());
                patch.span = Some(span(source, record.range));
                patches.push(patch);
            }
            Err(error) => diagnostics.push(document.finding(
                record.range,
                DiagnosticCode::SyntaxError {
                    detail: error.to_string(),
                },
            )),
        }
    }
}
