use awp_core::{AnyEntityId, Skill, WorkspaceSnapshot};
use awp_ui::{
    IconKind, Theme, UiEvent, adviser_card, badge, card, labels, project_card, section_header,
    skill_rail, symbol_row, tr,
};
use egui::{Color32, RichText, Ui};

const NAME_WIDTH: f32 = 116.0;

pub fn card_for(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    id: &AnyEntityId,
    theme: &Theme,
) -> Option<UiEvent> {
    match id {
        AnyEntityId::Project(id) => {
            return project_card(ui, snapshot.project(id)?, snapshot, theme);
        }
        AnyEntityId::Adviser(id) => {
            return adviser_card(ui, snapshot.adviser(id)?, snapshot, theme);
        }
        _ => {}
    }
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        match id {
            AnyEntityId::Skill(id) => skill(ui, snapshot, snapshot.skill(id)?, theme),
            AnyEntityId::Module(_) => module(ui, snapshot, id, theme),
            _ => None,
        }
    })
}

fn heading(ui: &mut Ui, icon: IconKind, title: &str, tag: Option<(&str, Color32)>, theme: &Theme) {
    ui.horizontal(|ui| {
        section_header(ui, icon, title, None, theme);
        if let Some((text, color)) = tag {
            badge(ui, text, color, theme);
        }
    });
}

fn prose(ui: &mut Ui, text: &str, theme: &Theme) {
    if text.is_empty() {
        return;
    }
    ui.label(RichText::new(text).size(13.0).color(theme.text));
}

fn fact(ui: &mut Ui, name: &str, value: &str, theme: &Theme) {
    if value.is_empty() {
        return;
    }
    ui.horizontal_top(|ui| {
        let left = ui.cursor().left();
        ui.label(RichText::new(name).color(theme.text_faint));
        ui.add_space((left + NAME_WIDTH - ui.cursor().left()).max(0.0));
        ui.vertical(|ui| ui.label(RichText::new(value).color(theme.text)));
    });
}

fn skill(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    skill: &Skill,
    theme: &Theme,
) -> Option<UiEvent> {
    let kind = Some((labels::skill_kind(skill.kind), theme.accent));
    heading(ui, IconKind::Skill, &skill.title, kind, theme);
    prose(ui, skill.description.as_deref().unwrap_or_default(), theme);
    fact(ui, tr!(field_trigger), &skill.trigger, theme);
    fact(
        ui,
        tr!(field_goal),
        skill.goal.as_deref().unwrap_or_default(),
        theme,
    );
    if skill.routes.is_empty() {
        return None;
    }
    ui.add_space(4.0);
    skill_rail(ui, snapshot, &skill.id, theme)
}

fn module(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    id: &AnyEntityId,
    theme: &Theme,
) -> Option<UiEvent> {
    heading(ui, IconKind::Module, id.as_str(), None, theme);
    let mut event = None;
    for symbol in &snapshot.symbols {
        let owned = symbol.module.as_str() == id.as_str() && symbol.id != *id;
        let kind = labels::symbol_kind(symbol.kind);
        if owned && symbol_row(ui, symbol, false, Some(kind), theme).clicked() {
            event = Some(UiEvent::Select(symbol.id.clone()));
        }
    }
    event
}
