use anyhow::Result;
use awp_ui::{Locale, ThemeKind};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    pub preferences: UserPreferences,
    pub workspace: Option<PathBuf>,
}

pub fn default_path() -> Option<PathBuf> {
    dirs::config_dir().map(|directory| directory.join("awp-studio").join("settings.conf"))
}

fn theme_key(kind: ThemeKind) -> &'static str {
    match kind {
        ThemeKind::Obsidian => "obsidian",
        ThemeKind::Hazelnut => "hazelnut",
        ThemeKind::MidnightNeon => "midnight_neon",
        ThemeKind::Dracula => "dracula",
        ThemeKind::Nord => "nord",
        ThemeKind::CrispLight => "crisp_light",
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .map(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    fn parse(text: &str) -> Self {
        let value = |key: &str| {
            text.lines()
                .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
                .filter(|value| !value.is_empty())
        };
        let theme = value("theme").and_then(|name| {
            ThemeKind::ALL
                .into_iter()
                .find(|&kind| theme_key(kind) == name || format!("{kind:?}") == name)
        });
        Self {
            preferences: UserPreferences {
                theme: theme.unwrap_or_default(),
                text_scale_pct: value("text_scale_pct")
                    .and_then(|v| v.parse().ok())
                    .filter(|n| (50..=300).contains(n))
                    .unwrap_or(100),
                keymap_preset: value("keymap_preset").unwrap_or("default").into(),
                restore_session: value("restore_session")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(true),
                guide_locale: Locale::from_tag(value("guide_locale").unwrap_or_default()),
                tutorial_completed: value("tutorial_completed")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or_default(),
            },
            workspace: value("workspace").map(PathBuf::from),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let workspace = self
            .workspace
            .as_deref()
            .and_then(Path::to_str)
            .filter(|path| !path.contains(['\n', '\r']))
            .unwrap_or_default();
        let UserPreferences {
            theme,
            text_scale_pct,
            keymap_preset,
            restore_session,
            tutorial_completed,
            guide_locale,
        } = &self.preferences;
        let locale = guide_locale.code();
        let theme = theme_key(*theme);
        let keymap_preset = keymap_preset
            .lines()
            .next()
            .unwrap_or("default")
            .trim_end_matches('\r');
        let text = format!(
            "theme={theme}\nworkspace={workspace}\ntext_scale_pct={text_scale_pct}\nkeymap_preset={keymap_preset}\nrestore_session={restore_session}\ntutorial_completed={tutorial_completed}\nguide_locale={locale}\n"
        );
        crate::session_store::save_private(path, text.as_bytes())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserPreferences {
    pub theme: ThemeKind,
    pub text_scale_pct: u16,
    pub keymap_preset: String,
    pub restore_session: bool,
    pub guide_locale: Locale,
    pub tutorial_completed: bool,
}

impl Default for UserPreferences {
    fn default() -> Self {
        Self {
            theme: ThemeKind::default(),
            text_scale_pct: 100,
            keymap_preset: "default".into(),
            restore_session: true,
            guide_locale: Locale::default(),
            tutorial_completed: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingSource {
    Default,
    User,
    Workspace,
    LocalSession,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingEntry<T> {
    pub default: T,
    pub user: Option<T>,
    pub workspace: Option<T>,
    pub local_session: Option<T>,
}

impl<T> SettingEntry<T> {
    pub fn new(default: T) -> Self {
        Self {
            default,
            user: None,
            workspace: None,
            local_session: None,
        }
    }

    pub fn effective(&self) -> (&T, SettingSource) {
        if let Some(value) = &self.local_session {
            return (value, SettingSource::LocalSession);
        }
        if let Some(value) = &self.workspace {
            return (value, SettingSource::Workspace);
        }
        if let Some(value) = &self.user {
            return (value, SettingSource::User);
        }
        (&self.default, SettingSource::Default)
    }

    pub fn reset(&mut self, source: SettingSource) {
        match source {
            SettingSource::Default => self.reset_to_default(),
            SettingSource::User => self.user = None,
            SettingSource::Workspace => self.workspace = None,
            SettingSource::LocalSession => self.local_session = None,
        }
    }

    pub fn reset_to_default(&mut self) {
        self.user = None;
        self.workspace = None;
        self.local_session = None;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreferenceKey {
    Theme,
    TextScale,
    Keymap,
    RestoreSession,
    Tutorial,
}

impl UserPreferences {
    pub fn reset(&mut self, key: PreferenceKey) {
        let defaults = Self::default();
        match key {
            PreferenceKey::Theme => self.theme = defaults.theme,
            PreferenceKey::TextScale => self.text_scale_pct = defaults.text_scale_pct,
            PreferenceKey::Keymap => self.keymap_preset = defaults.keymap_preset,
            PreferenceKey::RestoreSession => self.restore_session = defaults.restore_session,
            PreferenceKey::Tutorial => {
                self.tutorial_completed = defaults.tutorial_completed;
                self.guide_locale = defaults.guide_locale;
            }
        }
    }

    pub fn reset_to_default(&mut self) {
        *self = Self::default();
    }
}
