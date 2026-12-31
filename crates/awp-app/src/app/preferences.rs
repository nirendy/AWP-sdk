use super::StudioApp;
use crate::keyboard::VIM;
use crate::settings::{PreferenceKey, UserPreferences};
use awp_ui::{Setting, SettingsAction, TutorialAction, apply_theme};

impl StudioApp {
    pub(super) fn show_preferences(&mut self, ctx: &egui::Context) {
        let preferences = &self.settings.preferences;
        self.keyboard.is_vim = preferences.keymap_preset == VIM;
        let shown = &mut self.studio.shown;
        shown.preferences.clone_from(preferences);
        shown.text_size = (ctx.zoom_factor() * 100.0).round() as u16;
        shown.settings_file.clone_from(&self.settings_path);
        shown.session_file = self.memory.path();
    }

    pub(super) fn use_text_size(&self, ctx: &egui::Context) {
        let percent = self.settings.preferences.text_scale_pct;
        ctx.set_zoom_factor(f32::from(percent) / 100.0);
    }

    pub(super) fn change_setting(&mut self, action: SettingsAction, ctx: &egui::Context) {
        let preferences = &mut self.settings.preferences;
        match action {
            SettingsAction::Theme(kind) => preferences.theme = kind,
            SettingsAction::TextSize(percent) => preferences.text_scale_pct = percent,
            SettingsAction::Vim(true) => VIM.clone_into(&mut preferences.keymap_preset),
            SettingsAction::Vim(false) => {
                preferences.keymap_preset = UserPreferences::default().keymap_preset;
            }
            SettingsAction::Restore(is_on) => preferences.restore_session = is_on,
            SettingsAction::StartTutorial => return self.guide(TutorialAction::Start, ctx),
            SettingsAction::Output(id) => return self.choose_output(Some(id)),
            SettingsAction::Reset(setting) => match setting {
                Setting::Theme => preferences.reset(PreferenceKey::Theme),
                Setting::Keymap => preferences.reset(PreferenceKey::Keymap),
                Setting::RestoreSession => preferences.reset(PreferenceKey::RestoreSession),
                Setting::Tutorial => preferences.reset(PreferenceKey::Tutorial),
                Setting::OutputTarget => return self.choose_output(None),
                Setting::TextSize => {
                    let shown = self.studio.shown.text_size;
                    if shown == preferences.text_scale_pct {
                        preferences.reset(PreferenceKey::TextScale);
                    }
                }
            },
        }
        self.theme = apply_theme(ctx, self.settings.preferences.theme);
        self.use_text_size(ctx);
        self.save_settings();
    }

    pub(super) fn choose_output(&mut self, id: Option<String>) {
        if let Some(session) = &mut self.studio.session {
            session.choose_output(id);
        }
    }
}
