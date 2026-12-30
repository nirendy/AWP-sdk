use crate::icons::IconKind;
use crate::overlay_records::loadout_folder;
use crate::theme::{Theme, cr};
use crate::widgets::{meta, pill_button, section_header};
use crate::{labels, tr, tr_remote, tr_views};
use awp_core::{OverlayMode, WorkspaceSnapshot, kebab_slug};
use egui::{Id, Label, Margin, RichText, ScrollArea, Stroke, TextEdit, Ui};
use std::collections::BTreeSet;

const NAME_WIDTH: f32 = 128.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDraft {
    pub name: String,
    pub repo_url: String,
    pub revision: String,
    pub path: String,
    pub description: String,
    pub reason: String,
    pub compatibility: String,
    pub loadout: Option<String>,
    pub mode: OverlayMode,
}

impl Default for ImportDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            repo_url: String::new(),
            revision: String::new(),
            path: String::new(),
            description: String::new(),
            reason: String::new(),
            compatibility: String::new(),
            loadout: None,
            mode: OverlayMode::AsIs,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportState {
    pub open: bool,
    pub draft: ImportDraft,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportAction {
    Stage,
    Close,
}

impl ImportDraft {
    pub fn slug(&self) -> String {
        kebab_slug(self.name.trim())
    }

    pub fn harnesses(&self) -> Vec<String> {
        let names = self.compatibility.split(',').map(str::trim);
        names
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect()
    }

    pub fn is_complete(&self) -> bool {
        let needed = [
            &self.name,
            &self.repo_url,
            &self.revision,
            &self.path,
            &self.description,
            &self.reason,
        ];
        needed.iter().all(|text| !text.trim().is_empty())
    }
}

pub fn import_targets(snapshot: &WorkspaceSnapshot) -> Vec<String> {
    let folders: BTreeSet<_> = snapshot
        .loadouts
        .iter()
        .filter_map(loadout_folder)
        .collect();
    folders.into_iter().map(str::to_owned).collect()
}

fn line(ui: &mut Ui, name: &str, theme: &Theme, show: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let left = ui.cursor().left();
        ui.label(meta(name, theme));
        ui.add_space((left + NAME_WIDTH - ui.cursor().left()).max(0.0));
        show(ui);
    });
}

fn field(ui: &mut Ui, (name, hint): (&str, &str), text: &mut String, theme: &Theme) {
    line(ui, name, theme, |ui| {
        ui.add(
            TextEdit::singleline(text)
                .id_salt(("import", name))
                .hint_text(RichText::new(hint).color(theme.text_faint))
                .desired_width(f32::INFINITY),
        );
    });
}

fn fields(ui: &mut Ui, draft: &mut ImportDraft, targets: &[String], theme: &Theme) {
    for (labels, text) in [
        (
            (tr_views!(import_name), tr_views!(import_name_hint)),
            &mut draft.name,
        ),
        (
            (tr_views!(import_url), tr_views!(import_url_hint)),
            &mut draft.repo_url,
        ),
        (
            (tr!(field_pin), tr_views!(import_pin_hint)),
            &mut draft.revision,
        ),
        (
            (tr!(field_path), tr_views!(import_path_hint)),
            &mut draft.path,
        ),
        (
            (
                tr_views!(import_description),
                tr_views!(import_description_hint),
            ),
            &mut draft.description,
        ),
        (
            (tr_views!(import_reason), tr_views!(import_reason_hint)),
            &mut draft.reason,
        ),
        (
            (tr_views!(compatibility), tr_views!(compatibility_hint)),
            &mut draft.compatibility,
        ),
    ] {
        field(ui, labels, text, theme);
    }
    line(ui, tr_views!(import_mode), theme, |ui| {
        for mode in [
            OverlayMode::AsIs,
            OverlayMode::Patched,
            OverlayMode::TenetOverlay,
        ] {
            let label = labels::overlay_mode(mode);
            if pill_button(ui, None, label, draft.mode == mode, theme).clicked() {
                draft.mode = mode;
            }
        }
    });
    if targets.is_empty() {
        return;
    }
    line(ui, tr!(kind_loadout), theme, |ui| {
        ui.horizontal_wrapped(|ui| {
            let is_none = draft.loadout.is_none();
            if pill_button(ui, None, tr_views!(catalog_only), is_none, theme).clicked() {
                draft.loadout = None;
            }
            for target in targets {
                let active = draft.loadout.as_ref() == Some(target);
                let icon = Some(IconKind::Loadout);
                if pill_button(ui, icon, target, active, theme).clicked() {
                    draft.loadout = Some(target.clone());
                }
            }
        });
    });
}

pub fn import_modal(
    ctx: &egui::Context,
    state: &mut ImportState,
    targets: &[String],
    theme: &Theme,
) -> Option<ImportAction> {
    if !state.open {
        return None;
    }
    let screen = ctx.content_rect().size();
    let modal = egui::Modal::new(Id::unique("awp-import"))
        .frame(
            egui::Frame::new()
                .fill(theme.bg_top)
                .stroke(Stroke::new(1.0_f32, theme.stroke))
                .corner_radius(cr(12.0))
                .inner_margin(Margin::same(14)),
        )
        .show(ctx, |ui| {
            ui.set_width((screen.x - 48.0).clamp(240.0, 720.0));
            ui.spacing_mut().interact_size.y = 26.0;
            let title = tr_views!(import_skill);
            section_header(ui, IconKind::Import, title, None, theme);
            ScrollArea::vertical()
                .max_height((screen.y - 190.0).max(120.0))
                .auto_shrink([false, true])
                .show(ui, |ui| fields(ui, &mut state.draft, targets, theme));
            if let Some(problem) = &state.problem {
                let text = RichText::new(problem).color(theme.danger);
                ui.add(Label::new(text).wrap());
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let cancel = tr_remote!(cancel);
                if pill_button(ui, None, cancel, false, theme).clicked() {
                    return Some(ImportAction::Close);
                }
                let is_ready = state.draft.is_complete();
                let stage = ui.add_enabled_ui(is_ready, |ui| {
                    let label = tr_views!(import_preview);
                    pill_button(ui, Some(IconKind::Check), label, is_ready, theme).clicked()
                });
                if !is_ready {
                    ui.label(meta(tr_views!(import_incomplete), theme));
                }
                stage.inner.then_some(ImportAction::Stage)
            })
            .inner
        });
    let is_dismissed = modal.should_close();
    modal
        .inner
        .or_else(|| is_dismissed.then_some(ImportAction::Close))
}
