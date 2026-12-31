use crate::input::Input;
use anyhow::{Context, Result};
use awp_core::*;
use awp_workspace::{delivery_receiver, resolve_delivery};
use std::io::Write;

pub(crate) fn print(
    input: Input,
    receiver: Option<&str>,
    harness: Option<&str>,
    json: bool,
    out: &mut impl Write,
) -> Result<()> {
    let snapshot = input.load()?;
    let receiver = match (receiver, harness) {
        (Some(id), _) => delivery_receiver(&snapshot, id)?,
        (None, Some(id)) => DeliveryReceiver::Harness(id.to_owned()),
        _ => snapshot
            .delivery_receivers()
            .into_iter()
            .next()
            .context("No delivery receivers in this workspace")?,
    };
    let report = resolve_delivery(&snapshot, &receiver, harness)?;
    if json {
        serde_json::to_writer_pretty(&mut *out, &report)?;
        writeln!(out)?;
        return Ok(());
    }
    write!(out, "Delivery / {}", report.receiver.id())?;
    if let Some(h) = report
        .harness
        .as_deref()
        .and_then(|id| snapshot.harness(id))
    {
        write!(out, " / {}", h.name)?;
    }
    writeln!(out)?;
    let budget = report
        .owned_budget
        .map_or_else(String::new, |n| format!(" of {n}"));
    let total = match report.known_total() {
        Some(known) if report.is_lower_bound() => format!("at least {known}"),
        known => number(known),
    };
    writeln!(
        out,
        "Owned: {}{budget}   On demand: {}   Runtime: {}   Total: {total}",
        number(report.known_owned()),
        number(report.known_on_demand()),
        number(report.runtime_tokens),
    )?;
    let width = report
        .items
        .iter()
        .map(|item| item.name.chars().count())
        .max()
        .unwrap_or(0)
        .max(12);
    writeln!(
        out,
        "  {:width$}  {:12}  {:12}  {:10}  {:>7}  On demand",
        "Item", "Source", "Installed", "Loaded", "Tokens"
    )?;
    for item in &report.items {
        let marker = if item.has_difference() { "!" } else { " " };
        let loaded = match item.loaded_state {
            LoadedState::Unknown => "Unknown",
            LoadedState::Loaded => "Loaded",
            LoadedState::NotLoaded => "Not loaded",
        };
        let installed = match item.status {
            DeliveryStatus::Missing => "Missing",
            _ => item.installed_rev.as_deref().unwrap_or("Unknown"),
        };
        let limit = if item.exceeds_limit {
            "  Over file limit"
        } else {
            ""
        };
        writeln!(
            out,
            "{marker} {:width$}  {:12.12}  {:12.12}  {loaded:10}  {:>7}  {}{limit}",
            item.name,
            item.source_rev.as_deref().unwrap_or("Unknown"),
            installed,
            number(item.owned_tokens),
            number(item.on_demand_tokens)
        )?;
        for id in &item.skill_patches {
            writeln!(out, "    Skill patch  {id}")?;
        }
        for repeated in item.paths.iter().skip(1) {
            writeln!(
                out,
                "    {} (counted at {})",
                repeated.join(" / "),
                item.counted_at().unwrap_or_default().join(" / ")
            )?;
        }
    }
    writeln!(
        out,
        "Left out: not approved ({})",
        report.left_out_not_approved.len()
    )?;
    for item in report.left_out_not_approved {
        writeln!(out, "  {}  {}", item.id, item.reason)?;
    }
    if !report.excluded.is_empty() {
        writeln!(out, "Excluded ({})", report.excluded.len())?;
    }
    for item in report.excluded {
        writeln!(out, "  {}  by {}", item.id, item.excluded_by)?;
        for path in &item.paths {
            writeln!(out, "    {}", path.join(" / "))?;
        }
    }
    Ok(())
}

fn number(value: Option<u64>) -> String {
    value.map_or_else(|| "Unknown".to_owned(), |n| n.to_string())
}
