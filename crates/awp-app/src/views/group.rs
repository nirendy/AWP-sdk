use crate::session::Session;
use awp_core::{GroupTarget, NavigationTarget};
use awp_ui::{GroupPage, NavKey, PageOutput, Personal, ProjectsPage, Theme, group_page};
use egui::Ui;

pub fn group(
    ui: &mut Ui,
    session: &mut Session,
    (target, today): (&GroupTarget, &str),
    (personal, open_tabs): (&Personal, &[(String, NavigationTarget)]),
    (keys, is_focused): (&[NavKey], bool),
    theme: &Theme,
) -> PageOutput {
    let mut groups = std::mem::take(&mut session.panes.groups);
    let state = groups.entry(target.clone()).or_default();
    let data = session.group(target);
    let is_projects = *target == GroupTarget::AllProjects;
    let shown = data.filter(|_| is_projects);
    let rows = shown.map(|data| session.project_rows(data));
    let links = shown.map(|_| session.project_links()).unwrap_or_default();
    let page = GroupPage {
        snapshot: &session.snapshot,
        today,
        data,
        projects: rows.as_deref().map(|rows| ProjectsPage {
            rows,
            links: &links,
            personal,
            open_tabs,
        }),
        is_focused,
    };
    let output = group_page(ui, &page, keys, state, theme);
    session.panes.groups = groups;
    output
}
