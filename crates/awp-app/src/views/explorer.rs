use crate::session::{Session, avoid_hits};
use crate::state::{Action, Section, Studio};
use awp_core::{AnyEntityId, SkillKind, SymbolInfo, WorkspaceSnapshot};
use awp_ui::{
    IconKind, Theme, UiEvent, empty_state, icon_button, labels, section_header, symbol_row, tr,
};
use egui::{RichText, ScrollArea, Ui};

const SKILL_KINDS: [SkillKind; 6] = [
    SkillKind::Rule,
    SkillKind::Workflow,
    SkillKind::Prompt,
    SkillKind::Router,
    SkillKind::Reference,
    SkillKind::Template,
];

type Group<'a> = (&'static str, Vec<&'a SymbolInfo>);

pub fn groups(snapshot: &WorkspaceSnapshot, section: Section) -> Vec<Group<'_>> {
    let matching = |keep: &dyn Fn(&SymbolInfo) -> bool| {
        snapshot
            .symbols
            .iter()
            .filter(|symbol| keep(symbol))
            .collect::<Vec<_>>()
    };
    let mut groups: Vec<Group<'_>> = match section {
        Section::Skills => SKILL_KINDS
            .into_iter()
            .map(|kind| {
                let members = matching(&|symbol| match &symbol.id {
                    AnyEntityId::Skill(id) => {
                        snapshot.skill(id).is_some_and(|skill| skill.kind == kind)
                    }
                    _ => false,
                });
                (labels::skill_kind(kind), members)
            })
            .collect(),
        _ => section
            .kinds()
            .iter()
            .map(|&(kind, title)| (title, matching(&|symbol| symbol.kind == kind)))
            .collect(),
    };
    groups.retain(|(_, members)| !members.is_empty());
    groups
}

fn trailing(snapshot: &WorkspaceSnapshot, id: &AnyEntityId) -> Option<String> {
    let count = match id {
        AnyEntityId::Skill(id) => snapshot.compiled_skill(id)?.budget.total_tokens,
        AnyEntityId::Term(id) => avoid_hits(snapshot, snapshot.term(id)?).count(),
        AnyEntityId::Workflow(id) => snapshot.workflow(id)?.steps.len(),
        AnyEntityId::Loadout(id) => snapshot.loadout(id)?.skills.len(),
        _ => return None,
    };
    Some(count.to_string())
}

pub fn section_rail(ui: &mut Ui, studio: &mut Studio, theme: &Theme) {
    ui.vertical_centered(|ui| {
        for section in Section::ALL {
            let active = studio.section == section;
            if icon_button(ui, section.icon(), 34.0, active, section.title(), theme).clicked() {
                studio.section = section;
            }
        }
    });
}

pub fn explorer(
    ui: &mut Ui,
    session: &mut Session,
    section: Section,
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let groups = groups(&session.snapshot, section);
    let count = groups.iter().map(|(_, members)| members.len()).sum();
    section_header(ui, section.icon(), section.title(), Some(count), theme);
    if groups.is_empty() {
        empty_state(ui, section.icon(), tr!(no_items), tr!(no_items_hint), theme);
        return;
    }
    let follow = std::mem::take(&mut session.follow_selection);
    ScrollArea::vertical()
        .id_salt(section.title())
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let titled = groups.len() > 1 || section == Section::Skills;
            for (title, members) in groups {
                if titled {
                    ui.add_space(6.0);
                    ui.label(RichText::new(title).size(11.0).color(theme.text_faint));
                }
                for symbol in members {
                    let selected = session.selected() == Some(&symbol.id);
                    let count = trailing(&session.snapshot, &symbol.id);
                    let row = symbol_row(ui, symbol, selected, count.as_deref(), theme);
                    if selected && follow {
                        row.scroll_to_me(None);
                    }
                    if row.clicked() {
                        actions.push(Action::Ui(UiEvent::Select(symbol.id.clone())));
                    }
                }
            }
        });
}

pub fn empty_workspace(ui: &mut Ui, theme: &Theme) {
    empty_state(
        ui,
        IconKind::Folder,
        tr!(no_files),
        tr!(no_files_hint),
        theme,
    );
}
