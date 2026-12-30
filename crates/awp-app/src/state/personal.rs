use super::Studio;
use awp_ui::Organize;

impl Studio {
    pub fn organize(&mut self, change: Organize) {
        let personal = &mut self.personal;
        match change {
            Organize::Pin(id, is_pinned) => {
                personal.pinned.retain(|pinned| *pinned != id);
                if is_pinned {
                    personal.pinned.push(id);
                }
            }
            Organize::Collect {
                collection,
                project,
                is_in,
            } => {
                if let Some(members) = personal.collections.get_mut(&collection) {
                    members.retain(|member| *member != project);
                    if is_in {
                        members.push(project);
                    }
                }
            }
            Organize::AddCollection(name) => {
                personal.collections.entry(name).or_default();
            }
            Organize::DropCollection(name) => {
                personal.collections.remove(&name);
            }
            Organize::SaveView(name, target) => {
                let numbered = |count: usize| [&name, " (", &count.to_string(), ")"].concat();
                let names = std::iter::once(name.clone()).chain((2..).map(numbered));
                let is_free = |name: &String| {
                    let saved = personal.views.get(name);
                    saved.is_none_or(|saved| *saved == target)
                };
                if let Some(name) = names.into_iter().find(is_free) {
                    personal.views.insert(name, target);
                }
            }
            Organize::DropView(name) => {
                personal.views.remove(&name);
            }
        }
    }

    pub fn save_view(&mut self, id: u64) {
        let label = self.tab_labels().into_iter().find(|tab| tab.id == id);
        let target = self.tabs.get(id).and_then(|tab| tab.page.target().cloned());
        if let Some((label, target)) = label.zip(target) {
            self.organize(Organize::SaveView(label.title, target));
        }
    }

    pub fn open_views(&self) -> Vec<(String, awp_core::NavigationTarget)> {
        let labels = self.tab_labels().into_iter();
        let pages = self.tabs.all.iter().map(|tab| tab.page.target().cloned());
        let views = labels.zip(pages).filter(|(label, _)| label.can_save_view);
        let views = views.filter_map(|(label, target)| Some((label.title, target?)));
        views.collect()
    }
}
