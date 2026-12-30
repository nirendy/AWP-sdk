use crate::facts::{Link, chips, lazily, links, masonry, row};
use crate::icons::{IconKind, paint_icon};
use crate::theme::Theme;
use crate::view_filter::Index;
use crate::widgets::{badge, card, section_header};
use crate::{UiEvent, tr, tr_remote, tr_views};
use awp_core::{AnyEntityId, WorkflowStep, WorkspaceSnapshot};
use egui::{RichText, Sense, Ui, Vec2};

const CARD_WIDTH: f32 = 330.0;
const SHORT: usize = 44;

pub(crate) fn is_short(text: &str) -> bool {
    text.chars().count() <= SHORT
}

pub(crate) fn conditions(ui: &mut Ui, name: &str, texts: &[String], theme: &Theme) {
    if texts.is_empty() {
        return;
    }
    row(ui, name, theme, |ui| {
        let (short, long): (Vec<_>, Vec<_>) = texts.iter().partition(|text| is_short(text));
        if !short.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for text in short {
                    badge(ui, text, theme.neutral, theme);
                }
            });
        }
        for text in long {
            ui.label(RichText::new(text).color(theme.text));
        }
    });
}

pub(crate) fn tenet_links(
    ui: &mut Ui,
    index: &Index<'_>,
    tenets: &[AnyEntityId],
    theme: &Theme,
) -> Option<UiEvent> {
    let items = tenets
        .iter()
        .map(|id| Link::symbol(index, id).tinted(theme.accent2));
    links(ui, tr!(tenets), items.collect(), theme)
}

pub(crate) fn choices(
    ui: &mut Ui,
    (snapshot, index): (&WorkspaceSnapshot, &Index<'_>),
    steps: &[&WorkflowStep],
    theme: &Theme,
) -> Option<UiEvent> {
    ui.add_space(4.0);
    let count = Some(steps.len());
    section_header(ui, IconKind::Route, tr_views!(choose_one), count, theme);
    masonry(ui, (steps.len(), CARD_WIDTH), |ui, place| {
        let step = steps[place];
        lazily(ui, &step.symbol, |ui| {
            choice(ui, (snapshot, index), step, theme)
        })
    })
}

fn choice(
    ui: &mut Ui,
    (snapshot, index): (&WorkspaceSnapshot, &Index<'_>),
    step: &WorkflowStep,
    theme: &Theme,
) -> Option<UiEvent> {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 24.0;
        ui.horizontal_wrapped(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
            let color = if step.manual_gate {
                theme.warn
            } else {
                theme.accent
            };
            paint_icon(ui.painter(), rect, IconKind::Route, color, 1.4);
            let title = RichText::new(&step.title).size(13.0).strong();
            ui.label(title.color(theme.text));
            if step.manual_gate {
                badge(ui, tr!(manual_gate), theme.warn, theme);
            }
        });
        if let Some(note) = &step.note {
            ui.label(RichText::new(note).color(theme.text));
        }
        conditions(ui, tr_views!(only_if), &step.triggers, theme);
        let mut event = tenet_links(ui, index, &step.tenets, theme);
        ui.horizontal_wrapped(|ui| {
            let target = step.invocation();
            let loadout = step.loadout.iter().cloned().map(AnyEntityId::from);
            let targets = target.into_iter().chain(loadout);
            let targets = targets.map(|id| Link::symbol(index, &id).tinted(theme.accent));
            event = chips(ui, targets.collect(), theme).or(event.take());
            if let Some(name) = step
                .skill_ref
                .as_ref()
                .filter(|_| step.invocation().is_none())
            {
                match snapshot.workflows.iter().find(|item| item.symbol == *name) {
                    Some(flow) => {
                        let link = Link::symbol(index, &flow.id.clone().into());
                        event = chips(ui, vec![link], theme).or(event.take());
                    }
                    None => {
                        let text = format!(tr_remote!(not_found_fmt), name = name);
                        badge(ui, &text, theme.warn, theme);
                    }
                }
            }
        });
        event
    })
}
