use super::{CenterTab, Section, Studio};
use crate::scope::ScopeFilter;
use awp_core::{AnyEntityId, Scope};
use awp_ui::UiEvent;

impl Studio {
    pub fn show_scope(&mut self, filter: ScopeFilter) {
        self.filter = filter.into();
        if let Some(section) = filter.section() {
            self.section = section;
        } else if self.tab != CenterTab::Visual {
            return;
        }
        self.show_overview();
    }

    fn show_overview(&mut self) {
        self.split_compiled = false;
        if matches!(self.tab, CenterTab::Compiled | CenterTab::Source) {
            self.tab = CenterTab::Visual;
        }
        if let Some(session) = &mut self.session {
            session.clear_selection();
        }
    }

    pub(super) fn open_scope(&mut self, scope: Scope) {
        let (id, section) = match scope {
            Scope::Project(id) => (AnyEntityId::from(id), Section::Projects),
            Scope::Adviser(id) => (AnyEntityId::from(id), Section::Advisers),
            Scope::Loadout(id) => (AnyEntityId::from(id), Section::Loadouts),
            Scope::Global => {
                self.filter.include(&Scope::Global);
                self.section = Section::Global;
                self.show_overview();
                return;
            }
            Scope::Workspace => {
                self.tab = CenterTab::Visual;
                self.show_overview();
                return;
            }
        };
        self.apply(UiEvent::Select(id));
        self.section = section;
        self.tab = CenterTab::Visual;
        self.split_compiled = false;
    }
}
