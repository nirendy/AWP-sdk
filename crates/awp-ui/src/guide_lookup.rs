use crate::{
    Concept, Theme, TutorialAction, TutorialPage, TutorialStep, search_field, tutorial_card_id,
};
use egui::{RichText, Ui};

pub struct HelpEntry {
    pub group: &'static str,
    pub label: &'static str,
    pub detail: String,
    pub step: Option<TutorialStep>,
}

pub(crate) fn definitions(ui: &mut Ui, page: &TutorialPage<'_>) {
    if let Some(term) = page.selected {
        ui.weak(page.locale.workspace_terms());
        workspace_term(ui, term);
        ui.weak(page.locale.product_terms());
    }
    for term in (page.concepts)(page.step) {
        let (label, definition) = term.text(page.locale);
        ui.push_id((page.step, term), |ui| {
            ui.collapsing(label, |ui| {
                ui.label(definition);
            });
        });
    }
}

fn workspace_term(ui: &mut Ui, term: &awp_core::Term) {
    ui.push_id(&term.id, |ui| {
        ui.collapsing(&term.label, |ui| {
            ui.weak(term.id.as_str());
            ui.label(&term.definition);
        });
    });
}

pub(crate) fn search(ui: &mut Ui, locale: crate::Locale, theme: &Theme) -> String {
    let id = tutorial_card_id().with("lookup");
    let mut query: String = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    let width = (ui.available_width() - 18.0).max(0.0);
    let field = search_field(ui, &mut query, locale.search_hint(), width, theme);
    if field.changed() {
        ui.data_mut(|data| data.insert_temp(id, query.clone()));
    }
    query.trim().to_lowercase()
}

pub(crate) fn lookup(
    ui: &mut Ui,
    page: &TutorialPage<'_>,
    query: &str,
    theme: &Theme,
) -> Option<TutorialAction> {
    let locale = page.locale;
    let matches = |text: &str| query.is_empty() || text.to_lowercase().contains(query);
    let mut action = None;
    let mut group = None;
    let mut heading = |ui: &mut Ui, label: &'static str| {
        if group != Some(label) {
            ui.label(RichText::new(label).strong().color(theme.accent));
            group = Some(label);
        }
    };
    let mut jump = |ui: &mut Ui, step: TutorialStep| {
        if ui.link(step.title(locale).as_ref()).clicked() {
            action = Some(TutorialAction::Go(step));
        }
    };
    for &step in page.tour {
        let lesson = step.lesson(locale);
        if matches(&lesson.title)
            || matches(&lesson.what)
            || matches(&lesson.click)
            || matches(&lesson.attempt)
            || lesson.without.is_some_and(matches)
            || lesson.notes.iter().any(|note| matches(note))
        {
            heading(ui, locale.lessons());
            jump(ui, step);
        }
    }
    for term in Concept::ALL {
        let (title, definition) = term.text(locale);
        let symbol = term.kind().map(|kind| kind.as_str());
        if matches(title) || matches(definition) || symbol.is_some_and(matches) {
            heading(ui, locale.product_terms());
            ui.push_id(term, |ui| {
                ui.collapsing(title, |ui| {
                    ui.label(definition);
                    for &step in page.tour {
                        if (page.concepts)(step).contains(term) {
                            jump(ui, step);
                        }
                    }
                });
            });
        }
    }
    for term in page.workspace {
        if matches(&term.label) || matches(&term.definition) || matches(term.id.as_str()) {
            heading(ui, locale.workspace_terms());
            workspace_term(ui, term);
        }
    }
    for item in (page.help)() {
        if matches(item.label) || matches(&item.detail) {
            heading(ui, item.group);
            ui.horizontal_wrapped(|ui| {
                ui.strong(item.label);
                if !item.detail.is_empty() {
                    ui.weak(item.detail);
                }
                if let Some(step) = item.step {
                    jump(ui, step);
                }
            });
        }
    }
    if group.is_none() {
        ui.label(locale.no_results());
    }
    action
}
