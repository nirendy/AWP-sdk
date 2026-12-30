use crate::facts::row;
use crate::icons::IconKind;
use crate::theme::Theme;
use crate::view_filter::ViewFilter;
use crate::widgets::{badge, card, meta, pill_button};
use crate::{UiEvent, labels, tr_views};
use awp_core::{BudgetRegistry, WorkspaceSnapshot};
use egui::{RichText, Ui};

pub(crate) fn budget_rows(
    ui: &mut Ui,
    registry: &BudgetRegistry,
    theme: &Theme,
) -> Option<UiEvent> {
    ui.horizontal_wrapped(|ui| {
        for class in &registry.classes {
            let max = class.max.to_string();
            let range = match class.min {
                Some(min) => [min.to_string(), max].join("–"),
                None => ["≤", &max].join(" "),
            };
            let text = [class.name.as_str(), &range].join(" · ");
            badge(ui, &text, theme.accent, theme);
        }
    });
    for rule in &registry.rules {
        ui.horizontal_wrapped(|ui| {
            ui.label(meta(&rule.pattern, theme).monospace().color(theme.text));
            if let Some(ceiling) = rule.ceiling {
                let text = ["≤", &ceiling.to_string()].join(" ");
                badge(ui, &text, theme.warn, theme);
            }
            if let Some(class) = &rule.class_name {
                badge(ui, class, theme.accent, theme);
            }
            if let Some(reason) = &rule.exempt_reason {
                badge(ui, tr_views!(exempt), theme.neutral, theme);
                ui.label(meta(reason, theme));
            }
        });
    }
    let label = tr_views!(open_budgets);
    pill_button(ui, Some(IconKind::Document), label, false, theme)
        .clicked()
        .then(|| UiEvent::OpenDocument(registry.file.clone()))
}

pub fn budget_card(
    ui: &mut Ui,
    registry: &BudgetRegistry,
    snapshot: &WorkspaceSnapshot,
    theme: &Theme,
) -> Option<UiEvent> {
    let title = labels::scope(&registry.scope, Some(snapshot));
    let mut event = None;
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).strong().color(theme.text));
        row(ui, tr_views!(ceilings), theme, |ui| {
            event = budget_rows(ui, registry, theme);
        });
    });
    event
}

pub fn budget_overview(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: ViewFilter<'_>,
    theme: &Theme,
) -> Option<UiEvent> {
    let mut event = None;
    let budgets = snapshot.budgets.iter();
    for registry in budgets.filter(|item| filter.holds(item.file.as_str(), &item.scope)) {
        event = budget_card(ui, registry, snapshot, theme).or(event);
    }
    event
}
