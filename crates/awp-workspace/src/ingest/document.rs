use super::{markdown_skill::Markdown, read};
use awp_core::*;
use serde_yaml_ng::Value;

const TITLES: &[&str] = &["title", "name"];

pub(super) fn describe(
    document: &mut RuleDocument,
    source: &SourceFile,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let name = read::file_name(&source.id);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let title = match document.kind {
        DocumentKind::PatchSeries => {
            read::json(source, diagnostics).and_then(|series| patch_title(&series))
        }
        DocumentKind::Budget
        | DocumentKind::CatalogManifest
        | DocumentKind::PatchDiff
        | DocumentKind::WorkflowGraphSource => None,
        _ if name.ends_with(".json") => None,
        _ if name.ends_with(".md") => markdown_title(source, document.kind),
        _ => read::yaml(source, diagnostics)
            .and_then(|value| read::text(&value, TITLES).map(str::to_owned)),
    };
    document.title = title.unwrap_or_else(|| stem.to_owned());
    document.scope = source.scope.clone();
    document.token_count = awp_lang::estimate_tokens(&source.content);
}

fn markdown_title(source: &SourceFile, kind: DocumentKind) -> Option<String> {
    let markdown = Markdown::split(&source.content);
    let front = markdown
        .front
        .clone()
        .and_then(|range| read::yaml_slice(source, range, &mut Vec::new()));
    let named = front.as_ref().and_then(|front| read::text(front, TITLES));
    let folder = (kind == DocumentKind::SkillMarkdown).then(|| read::folder_name(&source.id));
    named
        .or_else(|| markdown.heading())
        .or(folder)
        .map(str::to_owned)
}

fn patch_title(series: &Value) -> Option<String> {
    let product = read::text(series, &["productId"])?;
    let count = read::items(series, "patches").len();
    let unit = if count == 1 { "patch" } else { "patches" };
    Some(format!("{product} ({count} {unit})"))
}
