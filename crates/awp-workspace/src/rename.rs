use crate::{edit::apply_edits, load::is_imported, lock::is_editable, navigate::find_references};
use anyhow::{Context, Result, bail};
use awp_core::*;
use std::mem::{Discriminant, discriminant};

pub fn plan_rename(
    snapshot: &WorkspaceSnapshot,
    id: &AnyEntityId,
    new_name: &str,
) -> Result<Vec<RenameEdit>> {
    let target = snapshot
        .symbol(id)
        .with_context(|| format!("No declaration for {id}"))?;
    let declared = target.span.as_ref();
    if declared.is_none_or(|span| is_imported(&span.file)) {
        bail!("{id} is an imported record. Rename it at its source.");
    }
    if new_name == target.symbol {
        return Ok(Vec::new());
    }
    validate_name(new_name)?;
    let slug = kebab_slug(new_name);
    if let Some(other) = snapshot.symbols.iter().find(|other| {
        &other.id != id
            && other.module == target.module
            && kebab_slug(&other.symbol) == slug
            && conflicts(other.kind, target.kind)
    }) {
        bail!("{new_name} conflicts with {}", other.id);
    }
    if let Some(blocker) = snapshot
        .diagnostics
        .iter()
        .find(|item| hides_references(item) && !is_imported(&item.span.file))
    {
        bail!(
            "Fix {}:{} before you rename. {}",
            blocker.span.file,
            blocker.span.start_line,
            awp_lang::diagnostic_message(&blocker.code)
        );
    }
    let spans = find_references(snapshot, id, true);
    if let Some(locked) = spans.iter().find(|span| {
        let source = snapshot.file(&span.file);
        source.is_some_and(|source| !is_editable(source))
    }) {
        bail!(
            "{} is read-only here. Rename {id} at its source.",
            locked.file
        );
    }
    let edits: Vec<_> = spans
        .into_iter()
        .map(|span| RenameEdit {
            file: span.file.clone(),
            span,
            new_text: new_name.to_owned(),
        })
        .collect();
    let renamed = apply_edits(snapshot, &edits)?;
    if let Some(added) = added_error(snapshot, &renamed) {
        bail!(
            "{new_name} adds an error at {}:{}. {}",
            added.span.file,
            added.span.start_line,
            awp_lang::diagnostic_message(&added.code)
        );
    }
    Ok(edits)
}

fn added_error<'a>(
    before: &WorkspaceSnapshot,
    after: &'a WorkspaceSnapshot,
) -> Option<&'a Diagnostic> {
    let mut known: Vec<_> = errors(before).map(signature).collect();
    errors(after).find(|error| {
        let seen = known.iter().position(|item| *item == signature(error));
        seen.map(|index| known.swap_remove(index)).is_none()
    })
}

fn errors(snapshot: &WorkspaceSnapshot) -> impl Iterator<Item = &Diagnostic> {
    snapshot
        .diagnostics
        .iter()
        .filter(|item| item.severity == DiagnosticSeverity::Error)
}

fn signature(error: &Diagnostic) -> (Discriminant<DiagnosticCode>, Option<(&FileId, usize)>) {
    let moves_with_symbol_order = matches!(error.code, DiagnosticCode::CycleDetected { .. });
    let place = (!moves_with_symbol_order).then_some((&error.span.file, error.span.start_line));
    (discriminant(&error.code), place)
}

fn validate_name(name: &str) -> Result<()> {
    let mut chars = name.chars();
    let starts_well = chars
        .next()
        .is_some_and(|c| c == '_' || c.is_alphanumeric());
    if !starts_well
        || !chars.all(|c| matches!(c, '_' | '-') || c.is_alphanumeric())
        || kebab_slug(name).is_empty()
    {
        bail!("{name:?} is not a symbol. Use letters, numbers, '_' or '-'.");
    }
    if awp_lang::keywords().contains(&name) {
        bail!("{name} is a language keyword");
    }
    Ok(())
}

fn conflicts(a: SymbolKind, b: SymbolKind) -> bool {
    let shares_use = |kind| matches!(kind, SymbolKind::Principle | SymbolKind::Bundle);
    a == b || (shares_use(a) && shares_use(b))
}

fn hides_references(diagnostic: &Diagnostic) -> bool {
    matches!(
        diagnostic.code,
        DiagnosticCode::SyntaxError { .. } | DiagnosticCode::DuplicateSymbol { .. }
    )
}
