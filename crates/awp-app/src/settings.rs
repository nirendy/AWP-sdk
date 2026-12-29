use anyhow::{Context, Result};
use awp_ui::ThemeKind;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    pub theme: ThemeKind,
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
            theme: theme.unwrap_or_default(),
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
        let theme = theme_key(self.theme);
        if let Some(directory) = path.parent() {
            fs::create_dir_all(directory).with_context(|| directory.display().to_string())?;
        }
        fs::write(path, format!("theme={theme}\nworkspace={workspace}\n"))
            .with_context(|| path.display().to_string())
    }
}
