use crate::icons::IconKind;
use crate::theme::Theme;
use crate::widgets::{badge, pill_button};
use crate::{UiEvent, tr_views};
use egui::{Id, Ui};
use std::collections::BTreeMap;
use std::hash::Hash;
use std::sync::Arc;

pub(crate) const MANY_ITEMS: usize = 40;

pub(crate) type Folds = BTreeMap<String, bool>;

pub(crate) struct Fold<'a> {
    pub key: &'a str,
    pub title: &'a str,
    pub hint: &'a str,
    pub count: usize,
    pub is_open: bool,
    pub is_searching: bool,
}

impl Fold<'_> {
    pub fn is_open(&self, folds: &Folds) -> bool {
        self.is_searching || folds.get(self.key).map_or(self.is_open, |closed| !closed)
    }

    pub fn show(
        self,
        ui: &mut Ui,
        folds: &mut Folds,
        theme: &Theme,
        extra: impl FnOnce(&mut Ui) -> Option<UiEvent>,
    ) -> (bool, Option<UiEvent>) {
        let is_open = self.is_open(folds);
        let icon = if is_open {
            IconKind::ChevronDown
        } else {
            IconKind::ChevronRight
        };
        ui.add_space(4.0);
        let event = ui.horizontal_wrapped(|ui| {
            let mut button = pill_button(ui, Some(icon), self.title, is_open, theme);
            if !self.hint.is_empty() {
                button = button.on_hover_text(self.hint);
            }
            if button.clicked() && !self.is_searching {
                folds.insert(self.key.to_owned(), is_open);
            }
            badge(ui, &self.count.to_string(), theme.neutral, theme);
            extra(ui)
        });
        (is_open, event.inner)
    }
}

pub(crate) fn fold_all<'a>(
    ui: &mut Ui,
    keys: impl Iterator<Item = &'a str>,
    (folds, is_searching): (&mut Folds, bool),
    theme: &Theme,
) {
    let mut chosen = None;
    for (icon, label, is_closed) in [
        (IconKind::ChevronDown, tr_views!(expand_all), false),
        (IconKind::ChevronRight, tr_views!(collapse_all), true),
    ] {
        let button = ui.add_enabled_ui(!is_searching, |ui| {
            pill_button(ui, Some(icon), label, false, theme).clicked()
        });
        if button.inner {
            chosen = Some(is_closed);
        }
    }
    if let Some(is_closed) = chosen {
        folds.extend(keys.map(|key| (key.to_owned(), is_closed)));
    }
}

pub(crate) fn remembered<T: Send + Sync + 'static>(
    ui: &Ui,
    salt: impl Hash + std::fmt::Debug,
    input: impl Hash,
    make: impl FnOnce() -> T,
) -> Arc<T> {
    let id = Id::unique(("remembered", salt));
    let mark = egui::util::hash(input);
    let known = ui.data(|data| data.get_temp::<(u64, Arc<T>)>(id));
    if let Some((_, value)) = known.filter(|(known, _)| *known == mark) {
        return value;
    }
    let value = Arc::new(make());
    ui.data_mut(|data| data.insert_temp(id, (mark, value.clone())));
    value
}
