use crate::{
    AttachmentResolver, check, compile, compose, glossary::Prose, graph::Lineage,
    parser::parse_file, resolve::Resolver,
};
use awp_core::*;

pub fn analyze(
    mut seed: WorkspaceSnapshot,
    attachments: &dyn AttachmentResolver,
) -> WorkspaceSnapshot {
    seed.files
        .sort_by(|a, b| (&a.path, &a.id).cmp(&(&b.path, &b.id)));
    let mut resolver = Resolver::seeded(&mut seed);
    let mut prose = Prose::seeded(&seed);
    let mut declarations = Vec::new();
    for source in seed
        .files
        .iter()
        .filter(|source| source.path.ends_with(".awp"))
    {
        let (file, items) = parse_file(source);
        seed.diagnostics.extend(file.diagnostics);
        declarations.extend(
            items
                .into_iter()
                .filter(|item| resolver.declare(item, &source.scope)),
        );
    }
    compose::policy_tenets(&mut seed, &resolver.symbols);
    check::imports(&mut seed, &resolver.symbols);
    declarations.sort_by(|a, b| a.id.cmp(&b.id));
    for mut item in declarations {
        prose.add(std::mem::take(&mut item.fields.prose));
        resolver.resolve(&mut seed, item);
    }
    seed.symbols = resolver.symbols.into_values().collect();
    seed.references.extend(resolver.references);
    seed.references
        .sort_by(|a, b| position(&a.span).cmp(&position(&b.span)));
    seed.diagnostics.extend(resolver.diagnostics);
    compose::inheritance(&mut seed);
    compose::exclusions(&mut seed);
    let approved = check::approved(&seed);
    check::validate(&mut seed, &approved);
    let references = check::companions(&mut seed, attachments);
    seed.diagnostics.extend(prose.lint(&seed));
    compile::all(&mut seed, &references, &approved);
    check::outputs(&mut seed);
    let lineage = Lineage::new(&seed);
    seed.falsifications = seed
        .premises
        .iter()
        .map(|p| lineage.report(&p.id))
        .collect();
    seed.diagnostics
        .sort_by(|a, b| position(&a.span).cmp(&position(&b.span)));
    seed.stats = stats(&seed);
    seed
}

fn position(span: &Span) -> (&FileId, usize, usize) {
    (&span.file, span.start_byte, span.end_byte)
}

fn stats(snapshot: &WorkspaceSnapshot) -> WorkspaceStats {
    let mut stats = WorkspaceStats {
        file_count: snapshot.files.len(),
        ..WorkspaceStats::default()
    };
    for diagnostic in &snapshot.diagnostics {
        match diagnostic.severity {
            DiagnosticSeverity::Warning => stats.warning_count += 1,
            DiagnosticSeverity::Error => stats.error_count += 1,
            DiagnosticSeverity::Info => {}
        }
    }
    for artifact in &snapshot.compiled_skills {
        if artifact.loadout_id.is_none() {
            stats.total_trigger_tokens += artifact.budget.trigger_tokens;
            stats.total_body_tokens += artifact.budget.body_tokens;
        }
    }
    stats
}
