use crate::{
    commands::{print_json, single},
    input::Input,
};
use anyhow::Result;
use awp_core::*;
use awp_workspace::{analyze_surfaces, relation_index};
use serde_json::json;
use std::io::Write;

pub(crate) fn relations(input: Input, query: &str, json: bool, out: &mut impl Write) -> Result<()> {
    let snapshot = input.load()?;
    let id = single(&snapshot, query, None)?.id.clone();
    let index = relation_index(&snapshot);
    let uses = index.uses(&id);
    let used_by = index.used_by(&id);
    let glossary = match &id {
        AnyEntityId::Term(term) => index.glossary_usages(term),
        _ => None,
    };
    if json {
        return print_json(
            out,
            &json!({"target":id.as_str(),"uses":uses,"used_by":used_by,"glossary":glossary}),
        );
    }
    writeln!(out, "{id}")?;
    writeln!(out, "Uses ({})", uses.len())?;
    for edge in uses {
        writeln!(out, "  {:?}  {}", edge.kind, edge.to)?;
    }
    writeln!(out, "Used by ({})", used_by.len())?;
    for edge in used_by {
        writeln!(out, "  {:?}  {}", edge.kind, edge.from)?;
    }
    if let Some(groups) = glossary {
        for (name, hits) in [
            ("Explicit links", &groups.explicit_links),
            ("Preferred mentions", &groups.preferred_mentions),
            ("Avoided hits", &groups.avoided_hits),
            ("Unclear matches", &groups.unclear_matches),
        ] {
            writeln!(out, "{name} ({})", hits.len())?;
            for hit in hits {
                writeln!(
                    out,
                    "  {}:{}:{}  {}  {}",
                    hit.span.file,
                    hit.span.start_line,
                    hit.span.start_col,
                    hit.source.as_ref().map_or("", AnyEntityId::as_str),
                    hit.text
                )?;
            }
        }
    }
    Ok(())
}

pub(crate) fn surfaces(input: Input, json: bool, out: &mut impl Write) -> Result<()> {
    let report = analyze_surfaces(&input.load()?);
    if json {
        return print_json(out, &json!(report));
    }
    writeln!(out, "Instruction surfaces ({})", report.surfaces.len())?;
    for s in &report.surfaces {
        writeln!(
            out,
            "  {}  {}  {}  {:?}  {:?}  {}",
            s.id,
            s.name,
            s.owner,
            s.origin,
            s.load_trigger,
            s.receivers.join(", ")
        )?;
    }
    for (receiver, order) in report.load_orders {
        writeln!(out, "  {receiver}  {}", order.join(" -> "))?;
    }
    writeln!(out, "Responsibilities")?;
    for (topic, owners) in report.matrix {
        for (owner, roles) in owners {
            for role in roles {
                writeln!(out, "  {topic}  {owner}  {role:?}")?;
            }
        }
    }
    writeln!(out, "Findings ({})", report.findings.len())?;
    for finding in report.findings {
        let labels = [Some(finding.left), finding.right, finding.topic]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        writeln!(out, "  {:?}  {}", finding.kind, labels.join("  "))?;
    }
    for r in report.rulings {
        writeln!(
            out,
            "Ruling  {}  {}  {:?}  {}",
            r.left,
            r.right,
            r.decision,
            r.reason.unwrap_or_default()
        )?;
    }
    Ok(())
}

pub(crate) fn search(
    input: Input,
    query: awp_workspace::ContentSearchQuery,
    json: bool,
    out: &mut impl Write,
) -> Result<()> {
    let report = awp_workspace::search_content(&input.load()?, &query);
    if json {
        return print_json(out, &json!(report));
    }
    for file in &report.files {
        for hit in &file.hits {
            writeln!(out, "{}:{}  {}", file.file, hit.line, hit.snippet)?;
        }
    }
    writeln!(
        out,
        "{} matches{}",
        report.total_matches,
        if report.truncated { " (truncated)" } else { "" }
    )?;
    Ok(())
}

pub(crate) fn policies(input: Input, json: bool, out: &mut impl Write) -> Result<()> {
    let snapshot = input.load()?;
    if json {
        return print_json(out, &json!(snapshot.policies));
    }
    for p in &snapshot.policies {
        writeln!(
            out,
            "{}  {}  {}  {} expected outcomes (not executed here)",
            p.id,
            p.title,
            p.native_checker,
            p.test_cases.len()
        )?;
        for loadout in &p.shared_in_loadouts {
            writeln!(out, "  {loadout}")?;
        }
        for rule in &p.rules {
            writeln!(
                out,
                "  {}  {:?}  {:?}  {}",
                rule.id, rule.enforcement, rule.status, rule.description
            )?;
        }
    }
    Ok(())
}
