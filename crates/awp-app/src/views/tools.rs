use crate::settings::{SettingEntry, SettingSource, UserPreferences};
use crate::state::{Action, Inspected, Section, Studio, search_key};
use awp_ui::{
    NavKey, OutputChoice, SearchPage, SettingsPage, SourcesAction, SourcesPage, Theme, ValueSource,
    search_view, settings_view, sources_view, tr_studio,
};
use egui::Ui;
use std::path::PathBuf;

pub fn tool(
    ui: &mut Ui,
    studio: &mut Studio,
    keys: &[NavKey],
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    match studio.section {
        Section::Search => search(ui, studio, keys, theme, actions),
        Section::Sources => sources(ui, studio, theme, actions),
        _ => settings(ui, studio, theme, actions),
    }
}

fn search(
    ui: &mut Ui,
    studio: &mut Studio,
    keys: &[NavKey],
    theme: &Theme,
    actions: &mut Vec<Action>,
) {
    let is_focused = studio.pane == crate::state::Pane::Workbench;
    let Some(session) = &mut studio.session else {
        return;
    };
    let mut state = std::mem::take(&mut session.panes.search);
    let background = &mut studio.background;
    background.want_search(ui.ctx(), session, &state);
    let known = search_key(session, &state);
    let found = background.search.exact(&known);
    let sources = session.snapshot.remote_sources.iter();
    let sources = sources.map(|item| (item.id.clone(), item.label.clone()));
    let sources: Vec<_> = sources.collect();
    let page = SearchPage {
        found: found.or_else(|| background.search.latest()),
        is_pending: found.is_none(),
        sources: &sources,
        is_focused,
    };
    let output = search_view(ui, &page, keys, &mut state, theme);
    session.panes.search = state;
    actions.extend(output.event.map(Action::Ui));
}

fn sources(ui: &mut Ui, studio: &mut Studio, theme: &Theme, actions: &mut Vec<Action>) {
    let Some(session) = &studio.session else {
        return;
    };
    let is_folder = session.manifest().is_none();
    if !is_folder {
        studio.background.want_sources(ui.ctx(), session);
    }
    let is_loaded = |data: &&Inspected| match data {
        Ok(data) => session.manifest_text() == Some(data.text.as_str()),
        Err(_) => true,
    };
    let data = studio.background.sources.latest().filter(is_loaded);
    let failed = studio.background.sources.has_failed();
    let failed = failed.then_some(Err(tr_studio!(sources_failed)));
    let page = SourcesPage {
        data: data
            .map(|data| data.as_ref().map_err(String::as_str))
            .or(failed),
        is_folder,
        chosen: session.output().map(|item| &*item.id),
    };
    let action = sources_view(ui, &page, theme);
    actions.extend(action.map(|action| match action {
        SourcesAction::Choose(id) => Action::Output(Some(id)),
        SourcesAction::Compile => Action::Compile,
    }));
}

fn shown_source(source: SettingSource) -> ValueSource {
    match source {
        SettingSource::Default => ValueSource::Default,
        SettingSource::User => ValueSource::User,
        SettingSource::Workspace => ValueSource::Workspace,
        SettingSource::LocalSession => ValueSource::LocalSession,
    }
}

fn entry<T: PartialEq + Clone>(default: T, user: &T) -> SettingEntry<T> {
    let mut entry = SettingEntry::new(default);
    entry.user = (entry.default != *user).then(|| user.clone());
    entry
}

fn effective<T: Clone>(entry: &SettingEntry<T>) -> (T, ValueSource) {
    let (value, source) = entry.effective();
    (value.clone(), shown_source(source))
}

fn settings(ui: &mut Ui, studio: &Studio, theme: &Theme, actions: &mut Vec<Action>) {
    let Some(session) = &studio.session else {
        return;
    };
    let shown = &studio.shown;
    let defaults = UserPreferences::default();
    let user = &shown.preferences;
    let mut text_size = entry(defaults.text_scale_pct, &user.text_scale_pct);
    let is_zoomed = shown.text_size != user.text_scale_pct;
    text_size.local_session = is_zoomed.then_some(shown.text_size);
    let keymap = entry(defaults.keymap_preset, &user.keymap_preset);
    let (keymap, keymap_source) = effective(&keymap);
    let mut output = SettingEntry::new(None);
    output.workspace = session.declared_output().map(Some);
    output.local_session = session.chosen_output().map(Some);
    let (chosen, output_source) = effective(&output);
    let path = |path: Option<&PathBuf>| path.map(|path| path.display().to_string());
    let targets = session.outputs().iter();
    let manifest = session.manifest().map(|_| session.location().to_owned());
    let page = SettingsPage {
        locale: user.guide_locale,
        theme: effective(&entry(defaults.theme, &user.theme)),
        text_size: effective(&text_size),
        vim: (keymap == crate::keyboard::VIM, keymap_source),
        restore: effective(&entry(defaults.restore_session, &user.restore_session)),
        tutorial: effective(&entry(
            defaults.tutorial_completed,
            &user.tutorial_completed,
        )),
        output: chosen.map(|chosen| OutputChoice {
            targets: targets.map(|item| (&*item.id, &*item.label)).collect(),
            chosen: Some(&chosen.id),
            path: chosen.path.display().to_string(),
            source: output_source,
        }),
        files: vec![
            (
                tr_studio!(file_settings),
                path(shown.settings_file.as_ref()),
            ),
            (tr_studio!(file_session), path(shown.session_file.as_ref())),
            (tr_studio!(file_workspace), path(manifest.as_ref())),
        ],
    };
    let action = settings_view(ui, &page, theme);
    actions.extend(action.map(Action::Settings));
}
