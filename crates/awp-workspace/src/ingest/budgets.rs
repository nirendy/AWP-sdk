use awp_core::*;

pub(super) fn registry(source: &SourceFile) -> BudgetRegistry {
    let mut classes = Vec::new();
    let mut rules = Vec::new();
    for line in source.content.lines() {
        let line = line.split('#').next().unwrap_or_default();
        let Some((key, value)) = line.split_once(": ") else {
            continue;
        };
        let pattern = key.trim().trim_matches(['"', '\'']);
        let value = value.trim().trim_matches(['"', '\'']);
        if let Some(name) = pattern.strip_prefix("class ") {
            let (min, max) = value.split_once('-').map_or((None, value), |(min, max)| {
                (min.trim().parse().ok(), max.trim())
            });
            if let Ok(max) = max.parse() {
                classes.push(BudgetClass {
                    name: name.trim().into(),
                    min,
                    max,
                });
            }
        } else if !pattern.is_empty() && !value.is_empty() {
            let ceiling = value.parse().ok();
            let exempt_reason = value.strip_prefix("exempt - ").map(Into::into);
            let class_name =
                (ceiling.is_none() && exempt_reason.is_none()).then(|| value.to_owned());
            rules.push(BudgetRule {
                pattern: pattern.into(),
                ceiling,
                exempt_reason,
                class_name,
            });
        }
    }
    BudgetRegistry {
        file: source.id.clone(),
        scope: source.scope.clone(),
        classes,
        rules,
    }
}
