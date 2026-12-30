use super::locate;
use serde_yaml_ng::Value;
use std::ops::Range;

pub(super) struct Record<'a> {
    pub key: &'a str,
    pub value: &'a Value,
    pub range: Range<usize>,
}

impl<'a> Record<'a> {
    pub fn all(root: &'a Value, content: &str, section: &str, key: &str) -> Vec<Self> {
        let items = root
            .get(section)
            .or_else(|| root.is_sequence().then_some(root));
        let entries: Vec<(&str, &Value)> = match items {
            Some(Value::Mapping(map)) => map
                .iter()
                .map(|(name, value)| (name.as_str().unwrap_or_default(), value))
                .collect(),
            Some(Value::Sequence(list)) => list
                .iter()
                .map(|value| {
                    (
                        value.get(key).and_then(Value::as_str).unwrap_or_default(),
                        value,
                    )
                })
                .collect(),
            _ => Vec::new(),
        };
        let ranges = locate::items(content, section, entries.len());
        entries
            .into_iter()
            .zip(ranges)
            .map(|((key, value), range)| Self { key, value, range })
            .collect()
    }

    pub fn text(&self, keys: &[&str]) -> Option<String> {
        keys.iter()
            .filter_map(|key| self.value.get(key)?.as_str())
            .map(str::trim)
            .find(|text| !text.is_empty())
            .map(str::to_owned)
    }

    pub fn list(&self, keys: &[&str]) -> Vec<&'a str> {
        keys.iter()
            .filter_map(|key| self.value.get(key))
            .flat_map(strings)
            .collect()
    }
}

pub(crate) fn strings(value: &Value) -> Vec<&str> {
    match value {
        Value::Sequence(items) => items.iter().filter_map(Value::as_str).collect(),
        other => other.as_str().into_iter().collect(),
    }
}
