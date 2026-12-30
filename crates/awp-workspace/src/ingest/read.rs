use crate::position::{byte_at, span};
use awp_core::*;
use serde_yaml_ng::Value;
use std::ops::Range;

pub(crate) fn yaml(source: &SourceFile, diagnostics: &mut Vec<Diagnostic>) -> Option<Value> {
    yaml_slice(source, 0..source.content.len(), diagnostics)
}

pub(super) fn yaml_slice(
    source: &SourceFile,
    range: Range<usize>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Value> {
    serde_yaml_ng::from_str(&source.content[range.clone()])
        .map_err(|error| {
            let at = error.location().map_or(0, |location| location.index());
            diagnostics.push(unreadable(source, range.start + at, error.to_string()));
        })
        .ok()
}

pub(super) fn json(source: &SourceFile, diagnostics: &mut Vec<Diagnostic>) -> Option<Value> {
    serde_json::from_str(&source.content)
        .map_err(|error| {
            let at = byte_at(&source.content, error.line(), error.column()).unwrap_or_default();
            diagnostics.push(unreadable(source, at, error.to_string()));
        })
        .ok()
}

fn unreadable(source: &SourceFile, at: usize, detail: String) -> Diagnostic {
    let start = source
        .content
        .floor_char_boundary(at.min(source.content.len()));
    Diagnostic {
        code: DiagnosticCode::SyntaxError { detail },
        severity: DiagnosticSeverity::Error,
        span: span(source, start..start),
        quick_fix: None,
    }
}

pub(super) fn warning(
    source: &SourceFile,
    range: Range<usize>,
    code: DiagnosticCode,
) -> Diagnostic {
    Diagnostic {
        code,
        severity: DiagnosticSeverity::Warning,
        span: span(source, range),
        quick_fix: None,
    }
}

pub(crate) fn confidence(record: &Value) -> Result<Option<u8>, DiagnosticCode> {
    let Some(value) = record.get("confidence").filter(|value| value.is_number()) else {
        return Ok(None);
    };
    let percent = value.as_u64().and_then(|value| u8::try_from(value).ok());
    let percent = percent.filter(|percent| valid_confidence(*percent));
    percent
        .map(Some)
        .ok_or_else(|| DiagnosticCode::SyntaxError {
            detail: format!(
                "Ignored confidence {}. Expected a whole number from 0 to 100.",
                serde_yaml_ng::to_string(value).unwrap_or_default().trim()
            ),
        })
}

pub(super) fn ambiguous(
    source: &SourceFile,
    range: Range<usize>,
    name: &str,
    ids: impl Iterator<Item = impl ToString>,
) -> Diagnostic {
    let ids: Vec<_> = ids.map(|id| id.to_string()).collect();
    let detail = format!("{name:?} is ambiguous. Use one of: {}", ids.join(", "));
    warning(source, range, DiagnosticCode::SyntaxError { detail })
}

pub(super) fn narrow<T: Copy>(items: Vec<T>, prefers: impl Fn(T) -> bool) -> Vec<T> {
    let preferred: Vec<_> = items
        .iter()
        .copied()
        .filter(|item| prefers(*item))
        .collect();
    if preferred.is_empty() {
        items
    } else {
        preferred
    }
}

pub(super) fn text<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .filter_map(|key| value.get(key)?.as_str())
        .map(str::trim)
        .find(|text| !text.is_empty())
}

pub(super) fn items<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_sequence)
        .map_or(&[], Vec::as_slice)
}

pub(super) fn strings(value: &Value, key: &str) -> Vec<String> {
    value.get(key).map(string_list).unwrap_or_default()
}

pub(super) fn string_list(value: &Value) -> Vec<String> {
    crate::vault::strings(value)
        .into_iter()
        .map(str::to_owned)
        .collect()
}

pub(super) fn quoted(content: &str, from: usize, text: &str) -> Option<Range<usize>> {
    let literal = serde_json::to_string(text).ok()?;
    let search = |from: usize| {
        content
            .get(from..)?
            .find(&literal)
            .map(|offset| from + offset + 1)
    };
    let start = search(from).or_else(|| search(0))?;
    Some(start..start + literal.len() - 2)
}

pub(super) fn file_name(id: &FileId) -> &str {
    id.as_str().rsplit('/').next().unwrap_or_default()
}

pub(super) fn folder_name(id: &FileId) -> &str {
    id.as_str().rsplit('/').nth(1).unwrap_or_default()
}

pub(super) fn source_of(module: &ModuleId) -> &str {
    let name = module.as_str();
    name.split_once('.').map_or(name, |(source, _)| source)
}

pub(super) fn module_of(id: &str) -> ModuleId {
    ModuleId::new(id.split_once('#').map_or(id, |(module, _)| module))
}

pub(super) fn module(scope: &Scope) -> Option<ModuleId> {
    let (id, group) = match scope {
        Scope::Project(id) => (id.as_str(), "projects"),
        Scope::Adviser(id) => (id.as_str(), "advisers"),
        Scope::Loadout(id) => (id.as_str(), "loadouts"),
        _ => return None,
    };
    let (_, slug) = id.rsplit_once(':')?;
    ModuleId::try_from(format!("{}.{group}.{slug}", module_of(id))).ok()
}
