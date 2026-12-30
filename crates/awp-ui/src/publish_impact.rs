use crate::icons::{IconKind, paint_icon};
use crate::studio_parts::hinted_badge;
use crate::theme::Theme;
use crate::tr_delivery;
use crate::tr_studio;
use crate::widgets::{badge, meta, section_header};
use awp_core::DeliveredTokens;
use egui::{Color32, RichText, ScrollArea, Sense, Ui, Vec2};
use std::cmp::{Ordering, Reverse};

const LIST: f32 = 0.22;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenImpact {
    pub receiver: String,
    pub harness: Option<String>,
    pub before: DeliveredTokens,
    pub after: DeliveredTokens,
    pub budget: Option<u64>,
    pub is_over_budget: bool,
    pub has_unknown_sizes: bool,
}

impl TokenImpact {
    fn is_unresolved(&self) -> bool {
        [self.before, self.after].contains(&DeliveredTokens::Unresolved)
    }

    fn is_notable(&self) -> bool {
        self.before != self.after
            || self.is_unresolved()
            || self.is_over_budget
            || self.has_unknown_sizes
    }

    fn change(&self) -> u64 {
        let size = |tokens| match tokens {
            DeliveredTokens::Known(count) => count,
            DeliveredTokens::Absent | DeliveredTokens::Unresolved => 0,
        };
        size(self.before).abs_diff(size(self.after))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Impact {
    #[default]
    Waiting,
    Failed,
    Known(Vec<TokenImpact>),
}

pub(crate) fn impact_section(ui: &mut Ui, impact: &Impact, theme: &Theme) {
    section_header(ui, IconKind::Route, tr_studio!(impact), None, theme);
    let items = match impact {
        Impact::Waiting => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(meta(tr_studio!(impact_wait), theme));
            });
            return;
        }
        Impact::Failed => {
            ui.colored_label(theme.warn, tr_studio!(impact_failed));
            return;
        }
        Impact::Known(items) => items,
    };
    let (mut notable, same): (Vec<_>, Vec<_>) = items.iter().partition(|item| item.is_notable());
    if notable.is_empty() {
        ui.label(meta(tr_studio!(impact_same), theme));
        return;
    }
    notable.sort_by_key(|item| {
        (
            Reverse(item.is_over_budget),
            Reverse(item.is_unresolved()),
            Reverse(item.change()),
        )
    });
    ScrollArea::vertical()
        .id_salt("awp-impact")
        .max_height(ui.ctx().content_rect().height() * LIST)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for item in &notable {
                receiver(ui, item, theme);
            }
        });
    if !same.is_empty() {
        let rest = format!(tr_studio!(impact_rest_fmt), count = same.len());
        ui.label(meta(rest, theme));
    }
}

fn sizes(ui: &mut Ui, item: &TokenImpact, color: Color32) {
    let size = |tokens| match tokens {
        DeliveredTokens::Known(count) => Some(count.to_string()),
        DeliveredTokens::Unresolved => Some(tr_delivery!(unknown).to_owned()),
        DeliveredTokens::Absent => None,
    };
    let (before, after) = (size(item.before), size(item.after));
    let has_both = before.is_some() && after.is_some();
    if let Some(before) = before {
        ui.label(RichText::new(before).color(color));
    }
    if has_both {
        let (place, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
        paint_icon(ui.painter(), place, IconKind::Forward, color, 1.3);
    }
    if let Some(after) = after {
        let after = format!(tr_delivery!(tokens_fmt), count = after);
        ui.label(RichText::new(after).color(color));
    }
}

fn change(ui: &mut Ui, item: &TokenImpact, theme: &Theme) {
    let (before, after) = match (item.before, item.after) {
        (DeliveredTokens::Known(before), DeliveredTokens::Known(after)) => (before, after),
        (_, DeliveredTokens::Absent) => {
            return badge(ui, tr_studio!(impact_removed), theme.neutral, theme);
        }
        (DeliveredTokens::Absent, _) => {
            return badge(ui, tr_studio!(impact_added), theme.neutral, theme);
        }
        _ => return,
    };
    let (sign, color) = match after.cmp(&before) {
        Ordering::Greater => ("+", theme.warn),
        Ordering::Less => ("−", theme.ok),
        Ordering::Equal => return,
    };
    let delta = [sign, &after.abs_diff(before).to_string()].join("");
    badge(ui, &delta, color, theme);
}

fn receiver(ui: &mut Ui, item: &TokenImpact, theme: &Theme) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(&item.receiver).color(theme.text));
        let harness = item.harness.as_ref();
        if let Some(harness) = harness.filter(|harness| **harness != item.receiver) {
            badge(ui, harness, theme.neutral, theme);
        }
        if item.is_unresolved() {
            let unknown = (tr_delivery!(unknown), theme.warn);
            hinted_badge(ui, unknown, tr_studio!(impact_unresolved_hint), theme);
            sizes(ui, item, theme.text_dim);
        } else if item.has_unknown_sizes {
            let unknown = (tr_delivery!(unknown), theme.warn);
            hinted_badge(ui, unknown, tr_studio!(impact_unknown_hint), theme);
            ui.label(meta(tr_studio!(impact_known), theme));
            sizes(ui, item, theme.text_dim);
        } else {
            sizes(ui, item, theme.text);
            change(ui, item, theme);
        }
        if let Some(budget) = item.budget {
            let text = format!(tr_studio!(impact_budget_fmt), budget = budget);
            ui.label(meta(text, theme));
        }
        if item.is_over_budget {
            badge(ui, tr_delivery!(over_budget), theme.danger, theme);
        }
    });
}
