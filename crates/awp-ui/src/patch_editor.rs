use crate::base_view::{UpstreamBases, is_created, pinned, progress};
use crate::grouping::remembered;
use crate::{Theme, badge, pill_button, tr_views};
use awp_core::{PatchEdit, SourceFile, WorkspaceSnapshot, apply_patch_series, patch_target_paths};
use egui::Ui;
use std::sync::Arc;

fn target(ui: &mut Ui, file: &SourceFile, saved: &str, theme: &Theme) -> Option<String> {
    let mut paths = patch_target_paths(saved);
    for path in patch_target_paths(&file.content) {
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    let id = ui.make_persistent_id(("patch-target", &file.id));
    let mut selected = ui
        .data(|data| data.get_temp::<String>(id))
        .filter(|path| paths.contains(path))
        .or_else(|| paths.first().cloned())?;
    ui.horizontal_wrapped(|ui| {
        for path in paths {
            if pill_button(ui, None, &path, path == selected, theme).clicked() {
                selected = path;
                ui.data_mut(|data| data.insert_temp(id, selected.clone()));
            }
        }
    });
    Some(selected)
}

pub fn patch_editor(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    file: &SourceFile,
    saved: &str,
    bases: &mut UpstreamBases,
    theme: &Theme,
) -> Option<Arc<PatchEdit>> {
    let Some(path) = target(ui, file, saved, theme) else {
        badge(ui, tr_views!(no_targets), theme.neutral, theme);
        return None;
    };
    let series = snapshot.patch_series.iter().find(|series| {
        series
            .patches
            .iter()
            .any(|entry| entry.patch_files.contains(&file.id))
    });
    let mut patches = Vec::new();
    if let Some(series) = series {
        for id in series
            .patches
            .iter()
            .flat_map(|entry| &entry.patch_files)
            .take_while(|id| *id != &file.id)
        {
            patches.push(snapshot.file(id)?.content.as_str());
        }
    }
    patches.push(&file.content);
    let source = series.and_then(|series| {
        pinned(
            series.upstream_url.as_deref(),
            series.upstream_pin.as_deref(),
        )
    });
    let base = if is_created(&patches, &path) || is_created(&[saved], &path) {
        ""
    } else if let Some(source) = source {
        if !bases.is_known(&source, &path) {
            bases.want(&source, std::iter::once(&path));
            progress(ui, &source, bases, theme);
            return None;
        }
        let Some(text) = bases.text(&source, &path) else {
            badge(ui, tr_views!(base_absent), theme.warn, theme);
            return None;
        };
        text
    } else {
        badge(ui, tr_views!(no_upstream), theme.warn, theme);
        return None;
    };
    let edit = remembered(
        ui,
        ("edit-patch", &file.id, &path),
        (base, &patches, saved),
        || {
            let applied = apply_patch_series(&path, base, &patches, patches.len() - 1);
            PatchEdit::new(&file.content, saved, applied).map(Arc::new)
        },
    );
    if edit.is_none() {
        badge(ui, tr_views!(patch_read_only), theme.warn, theme);
    }
    edit.as_ref().clone()
}
