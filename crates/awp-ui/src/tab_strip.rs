use crate::icons::{IconKind, paint_icon};
use crate::theme::{Theme, cr, lerp_color, with_alpha};
use crate::tr_studio;
use egui::scroll_area::ScrollBarVisibility;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Button, Color32, CursorIcon, FontId, Id, Pos2, Rect, Role, ScrollArea, Sense, Stroke, Ui, Vec2,
    WidgetInfo,
};

const HEIGHT: f32 = 28.0;
const WIDEST: f32 = 190.0;
const CLOSE: f32 = 16.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabLabel {
    pub id: u64,
    pub icon: IconKind,
    pub title: String,
    pub hint: String,
    pub is_kept: bool,
    pub is_dirty: bool,
    pub can_save_view: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabAction {
    Open(u64),
    Keep(u64),
    Close(u64),
    CloseOthers(u64),
    Compare(u64),
    EndCompare,
    SaveView(u64),
    CloseActive,
    Reopen,
    Next(bool),
    ToggleCompare,
}

pub fn tab_strip(
    ui: &mut Ui,
    tabs: &[TabLabel],
    (active, beside): (u64, Option<u64>),
    theme: &Theme,
) -> Option<TabAction> {
    let memory = Id::unique("awp-tab-shown");
    let shown: Option<u64> = ui.data(|data| data.get_temp(memory));
    let follows = shown != Some(active);
    ui.data_mut(|data| data.insert_temp(memory, active));
    ScrollArea::horizontal()
        .id_salt("awp-tabs")
        .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let mut action = None;
                for tab in tabs {
                    let place = (tab.id == active, beside == Some(tab.id));
                    action = tab_button(ui, tab, place, follows, theme).or(action);
                }
                action
            })
            .inner
        })
        .inner
}

fn hint_of(tab: &TabLabel, is_beside: bool) -> String {
    let mut lines = vec![tab.title.as_str()];
    lines.extend((!tab.hint.is_empty()).then_some(tab.hint.as_str()));
    lines.extend(tab.is_dirty.then_some(tr_studio!(unsaved_mark)));
    lines.extend(is_beside.then_some(tr_studio!(beside_mark)));
    lines.extend((!tab.is_kept).then_some(tr_studio!(keep_hint)));
    lines.join("\n")
}

fn tab_button(
    ui: &mut Ui,
    tab: &TabLabel,
    (is_active, is_beside): (bool, bool),
    follows: bool,
    theme: &Theme,
) -> Option<TabAction> {
    let mut format = TextFormat::simple(FontId::proportional(12.0), Color32::PLACEHOLDER);
    format.italics = !tab.is_kept;
    let mut title = LayoutJob::single_section(tab.title.clone(), format);
    let mark = if tab.is_dirty { 12.0 } else { 0.0 };
    title.wrap = TextWrapping::truncate_at_width(WIDEST - 56.0 - mark);
    let title = ui.painter().layout_job(title);
    let size = Vec2::new(title.size().x + 52.0 + mark, HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if is_active && follows {
        ui.scroll_to_rect(rect, None);
    }
    let id = Id::unique(("awp-tab", tab.id));
    let response = ui.interact(rect, id, Sense::CLICK);
    response.widget_info(|| WidgetInfo::selected(Role::Tab, true, is_active, &tab.title));
    let place = Rect::from_center_size(
        Pos2::new(rect.right() - 13.0, rect.center().y),
        Vec2::splat(CLOSE),
    );
    let close = ui.interact(place, id.with("close"), Sense::CLICK);
    close.widget_info(|| WidgetInfo::labeled(Role::Button, true, tr_studio!(close_tab)));
    let is_near = response.hovered() || close.hovered();
    let hover = ui.ctx().animate_bool_with_time(id, is_near, 0.10);
    let painter = ui.painter();
    let fill = match is_active {
        true => theme.surface_hi,
        false => with_alpha(theme.surface_hi, hover * 0.6),
    };
    painter.rect_filled(rect, cr(6.0), fill);
    if is_active || is_beside {
        let color = if is_active {
            theme.accent
        } else {
            theme.accent2
        };
        let line = Stroke::new(2.0_f32, color);
        painter.hline(rect.x_range().shrink(6.0), rect.bottom() - 1.0, line);
    }
    let color = match is_active {
        true => theme.text,
        false => lerp_color(theme.text_dim, theme.text, hover),
    };
    let middle = rect.center().y;
    let icon = Rect::from_center_size(Pos2::new(rect.left() + 14.0, middle), Vec2::splat(12.0));
    let tone = if is_active { theme.accent } else { color };
    paint_icon(painter, icon, tab.icon, tone, 1.3);
    let start = Pos2::new(rect.left() + 25.0, middle - title.size().y * 0.5);
    let end = start.x + title.size().x;
    painter.galley(start, title, color);
    if tab.is_dirty {
        let mark = painter.layout_no_wrap("*".to_owned(), FontId::proportional(15.0), theme.warn);
        painter.galley(Pos2::new(end + 3.0, start.y), mark, theme.warn);
    }
    if is_active || is_near {
        if close.hovered() {
            painter.rect_filled(place, cr(4.0), theme.stroke);
        }
        paint_icon(painter, place.shrink(4.5), IconKind::Close, color, 1.3);
    }
    let mut action = menu(&response, tab, (is_active, is_beside));
    if close.on_hover_text(tr_studio!(close_tab)).clicked() || response.middle_clicked() {
        action = Some(TabAction::Close(tab.id));
    } else if response.double_clicked() {
        action = Some(TabAction::Keep(tab.id));
    } else if response.clicked() {
        action = Some(TabAction::Open(tab.id));
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(hint_of(tab, is_beside));
    action
}

fn menu(
    response: &egui::Response,
    tab: &TabLabel,
    (is_active, is_beside): (bool, bool),
) -> Option<TabAction> {
    let mut chosen = None;
    response.context_menu(|ui| {
        for (is_offered, label, action) in [
            (!tab.is_kept, tr_studio!(keep_tab), TabAction::Keep(tab.id)),
            (
                !is_active && !is_beside,
                tr_studio!(compare),
                TabAction::Compare(tab.id),
            ),
            (is_beside, tr_studio!(compare_end), TabAction::EndCompare),
            (
                tab.can_save_view,
                tr_studio!(save_tab),
                TabAction::SaveView(tab.id),
            ),
            (true, tr_studio!(close_tab), TabAction::Close(tab.id)),
            (
                true,
                tr_studio!(close_others),
                TabAction::CloseOthers(tab.id),
            ),
        ] {
            if is_offered && ui.add(Button::new(label)).clicked() {
                chosen = Some(action);
                ui.close();
            }
        }
    });
    chosen
}
