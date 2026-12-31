use super::repository::line_of;
use awp_core::*;
use serde_yaml_ng::Value;
use std::collections::BTreeMap;

pub(super) struct Table {
    pub file: FileId,
    pub rows: BTreeMap<String, Row>,
}

pub(super) struct Row {
    pub values: Vec<String>,
    pub line: Option<usize>,
}

pub(super) fn find(
    snapshot: &WorkspaceSnapshot,
    policy: &PolicyProjection,
    rule: &PolicyRule,
    name: &str,
    column: &str,
) -> Result<Table, String> {
    let owner = rule.table_owner.as_ref().or(rule.origin.as_ref());
    let owner = owner.unwrap_or(&policy.id);
    let mut pending = vec![owner];
    let mut seen: Vec<&PolicyId> = Vec::new();
    let mut found: Vec<(&PolicyId, &SourceFile, Value)> = Vec::new();
    while let Some(id) = pending.pop() {
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let Some(place) = snapshot.policy(id) else {
            continue;
        };
        let source = snapshot.file(&place.rules_file);
        let table = source.and_then(|source| {
            let value = crate::ingest::yaml(source, &mut Vec::new())?;
            Some((id, source, value.get("tables")?.get(name)?.clone()))
        });
        match table {
            Some(table) => found.push(table),
            None => pending.extend(place.extends.iter().rev()),
        }
    }
    match &found[..] {
        [] => Err(format!("No table {name:?} in {owner} or its bases")),
        [(_, source, table)] => read(source, table, name, column),
        several => {
            let owners: Vec<_> = several.iter().map(|(id, ..)| id.as_str()).collect();
            let owners = owners.join(" and ");
            Err(format!("Table {name:?} is ambiguous. Found in {owners}"))
        }
    }
}

fn read(source: &SourceFile, table: &Value, name: &str, column: &str) -> Result<Table, String> {
    let rows = table.get("rows").and_then(Value::as_sequence);
    let rows = rows.ok_or_else(|| format!("Table {name:?} has no rows"))?;
    let mut read = BTreeMap::new();
    for row in rows {
        let key = row.get("key").and_then(Value::as_str);
        let key = key.ok_or_else(|| format!("A row of table {name:?} has no key"))?;
        let values = row.get(column).and_then(Value::as_sequence);
        let values = values.ok_or_else(|| format!("Row {key:?} has no {column:?} list"))?;
        let values: Option<Vec<_>> = values
            .iter()
            .map(|value| value.as_str().map(str::to_owned))
            .collect();
        let row = Row {
            values: values.ok_or_else(|| format!("Row {key:?} has a value that is not text"))?,
            line: line_of(&source.content, &format!("key: {key}")),
        };
        if read.insert(key.to_owned(), row).is_some() {
            return Err(format!("Table {name:?} has two rows for {key:?}"));
        }
    }
    Ok(Table {
        file: source.id.clone(),
        rows: read,
    })
}
