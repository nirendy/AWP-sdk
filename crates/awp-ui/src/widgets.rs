use crate::icons::{IconKind, paint_icon};
use crate::theme::{Theme, cr, lerp_color, lighten, with_alpha};
use crate::{UiEvent, labels, tr};
use awp_core::{
    Diagnostic, DiagnosticSeverity, RatingGrade, RatingReason, SkillRating, SymbolInfo,
};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Align, Color32, CursorIcon, FontId, Galley, Id, Layout, Margin, Painter, Pos2, Rect, Response,
    RichText, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};
use std::sync::Arc;

pub struct NavItem<'a> {
    pub icon: IconKind,
    pub label: &'a str,
    pub trailing: Option<String>,
    pub active: bool,
    pub indent: u8,
}

pub(crate) fn elided(
    painter: &Painter,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap = TextWrapping::truncate_at_width(width.max(0.0));
    painter.layout_job(job)
}

pub(crate) fn paint_left(painter: &Painter, left_center: Pos2, galley: Arc<Galley>) {
    let pos = left_center - Vec2::new(0.0, galley.size().y * 0.5);
    painter.galley(pos, galley, Color32::PLACEHOLDER);
}

pub(crate) fn meta(text: impl Into<String>, theme: &Theme) -> RichText {
    RichText::new(text).size(11.5).color(theme.text_dim)
}

fn paint_row_state(
    painter: &Painter,
    rect: Rect,
    active: bool,
    focused: bool,
    hover: f32,
    theme: &Theme,
) {
    let fill = if active {
        with_alpha(theme.accent, 0.18)
    } else {
        with_alpha(theme.surface_hi, hover * 0.8)
    };
    painter.rect_filled(rect, cr(7.0), fill);
    if active || focused {
        painter.rect_stroke(
            rect,
            cr(7.0),
            Stroke::new(1.0_f32, with_alpha(theme.accent, 0.45)),
            StrokeKind::Inside,
        );
    }
}

pub fn sidebar_nav_row(ui: &mut Ui, id: Id, item: NavItem<'_>, theme: &Theme) -> Response {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(80.0), 28.0),
        Sense::hover(),
    );
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| {
        WidgetInfo::selected(Role::Button, ui.is_enabled(), item.active, item.label)
    });
    let hover = ui
        .ctx()
        .animate_bool_with_time(id, response.hovered(), 0.12);
    let painter = ui.painter();
    paint_row_state(
        painter,
        rect,
        item.active,
        response.has_focus(),
        hover,
        theme,
    );

    let icon = Rect::from_center_size(
        Pos2::new(
            rect.left() + 15.0 + f32::from(item.indent) * 12.0,
            rect.center().y,
        ),
        Vec2::splat(14.0),
    );
    let label_color = if item.active {
        theme.text
    } else {
        lerp_color(theme.text_dim, theme.text, hover)
    };
    let icon_color = if item.active {
        theme.accent
    } else {
        label_color
    };
    paint_icon(painter, icon, item.icon, icon_color, 1.4);

    let mut right = rect.right() - 8.0;
    if let Some(trailing) = item.trailing.filter(|text| !text.is_empty()) {
        let galley = painter.layout_no_wrap(trailing, FontId::monospace(11.0), theme.text_faint);
        right -= galley.size().x;
        paint_left(painter, Pos2::new(right, rect.center().y), galley);
        right -= 8.0;
    }
    let left = icon.right() + 7.0;
    let galley = elided(
        painter,
        item.label,
        FontId::proportional(12.5),
        label_color,
        right - left,
    );
    let clipped = galley.elided;
    paint_left(painter, Pos2::new(left, rect.center().y), galley);
    if clipped {
        response.on_hover_text(item.label)
    } else {
        response
    }
}

pub fn pill_button(
    ui: &mut Ui,
    icon: Option<IconKind>,
    label: &str,
    active: bool,
    theme: &Theme,
) -> Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::proportional(12.0),
        Color32::PLACEHOLDER,
    );
    let icon_width = if icon.is_some() { 19.0 } else { 0.0 };
    let size = Vec2::new((galley.size().x + 20.0 + icon_width).max(26.0), 26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), active, label));
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.10);
    let color = if active {
        theme.text
    } else {
        lerp_color(theme.text_dim, theme.text, hover)
    };
    let painter = ui.painter();
    let (fill, border) = if active {
        (with_alpha(theme.accent, 0.24 + hover * 0.1), theme.accent)
    } else {
        (
            lerp_color(theme.surface, theme.surface_hi, hover),
            lerp_color(theme.stroke, theme.accent, hover * 0.6),
        )
    };
    painter.rect(
        rect,
        cr(7.0),
        fill,
        Stroke::new(
            1.0_f32,
            if response.has_focus() {
                theme.accent
            } else {
                border
            },
        ),
        StrokeKind::Inside,
    );
    let mut left = rect.left() + 10.0;
    if let Some(icon) = icon {
        let icon_rect =
            Rect::from_center_size(Pos2::new(left + 6.5, rect.center().y), Vec2::splat(13.0));
        let icon_color = if active { theme.accent } else { color };
        paint_icon(painter, icon_rect, icon, icon_color, 1.4);
        left += icon_width;
    }
    let pos = Pos2::new(left, rect.center().y - galley.size().y * 0.5);
    painter.galley(pos, galley, color);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn card<R>(ui: &mut Ui, theme: &Theme, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(theme.surface)
        .stroke(Stroke::new(1.0_f32, theme.stroke))
        .corner_radius(cr(10.0))
        .inner_margin(Margin::same(12))
        .show(ui, add_contents)
        .inner
}

pub fn badge(ui: &mut Ui, text: &str, color: Color32, theme: &Theme) {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        FontId::proportional(10.5),
        badge_text(color, theme),
    );
    let (rect, response) =
        ui.allocate_exact_size(galley.size() + Vec2::new(12.0, 4.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    paint_badge(ui.painter(), rect, galley, color);
}

pub(crate) fn badge_text(color: Color32, theme: &Theme) -> Color32 {
    lighten(color, if theme.dark { 0.25 } else { -0.25 })
}

pub(crate) fn paint_badge(painter: &Painter, rect: Rect, galley: Arc<Galley>, color: Color32) {
    painter.rect(
        rect,
        cr(rect.height() * 0.5),
        with_alpha(color, 0.16),
        Stroke::new(1.0_f32, with_alpha(color, 0.35)),
        StrokeKind::Inside,
    );
    let pos = rect.center() - galley.size() * 0.5;
    painter.galley(pos, galley, Color32::PLACEHOLDER);
}

pub fn section_header(
    ui: &mut Ui,
    icon: IconKind,
    title: &str,
    count: Option<usize>,
    theme: &Theme,
) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
        paint_icon(ui.painter(), rect, icon, theme.accent, 1.4);
        ui.label(RichText::new(title).size(12.5).strong().color(theme.text));
        if let Some(count) = count {
            badge(ui, &count.to_string(), theme.neutral, theme);
        }
    });
}

pub fn token_meter(ui: &mut Ui, label: &str, used: usize, budget: Option<usize>, theme: &Theme) {
    token_bar(ui, label, &[(used, theme.accent)], budget, theme);
}

pub fn token_stack(
    ui: &mut Ui,
    label: &str,
    trigger: usize,
    body: usize,
    budget: Option<usize>,
    theme: &Theme,
) {
    token_bar(
        ui,
        label,
        &[(trigger, theme.accent), (body, theme.accent2)],
        budget,
        theme,
    );
    ui.horizontal(|ui| {
        for (color, name, count) in [
            (theme.accent, tr!(trigger_tokens), trigger),
            (theme.accent2, tr!(body_tokens), body),
        ] {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
            ui.painter().rect_filled(rect, cr(2.0), color);
            ui.label(meta(name, theme));
            ui.label(meta(count.to_string(), theme).monospace());
            ui.add_space(6.0);
        }
    });
}

pub(crate) fn segment_rects(track: Rect, values: &[usize], scale: usize) -> Vec<Rect> {
    let scale = scale.max(1) as f32;
    let mut left = track.left();
    values
        .iter()
        .map(|&value| {
            let right = (left + track.width() * value as f32 / scale).min(track.right());
            let rect = Rect::from_min_max(
                Pos2::new(left, track.top()),
                Pos2::new(right, track.bottom()),
            );
            left = right;
            rect
        })
        .collect()
}

fn token_bar(
    ui: &mut Ui,
    label: &str,
    segments: &[(usize, Color32)],
    budget: Option<usize>,
    theme: &Theme,
) {
    let values: Vec<_> = segments.iter().map(|segment| segment.0).collect();
    let used: usize = values.iter().sum();
    let always_on = values.first().copied().unwrap_or(0);
    let over = budget.is_some_and(|limit| always_on > limit);
    let amount = match budget {
        Some(limit) => format!(tr!(token_budget_fmt), used = always_on, budget = limit),
        None => format!(tr!(tokens_fmt), count = used),
    };
    let amount_color = if over { theme.danger } else { theme.text_dim };
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(&amount).size(11.5).color(amount_color));
            if over {
                badge(ui, tr!(over_budget), theme.danger, theme);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let label = RichText::new(label).size(12.0).color(theme.text);
                ui.add(egui::Label::new(label).truncate());
            });
        });
    });
    let (track, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(40.0), 8.0),
        Sense::hover(),
    );
    response.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, &amount));
    let scale = used.max(budget.unwrap_or(0));
    let painter = ui.painter();
    painter.rect(
        track,
        cr(4.0),
        theme.bg_bottom,
        Stroke::new(1.0_f32, theme.stroke),
        StrokeKind::Inside,
    );
    for (rect, (_, color)) in segment_rects(track, &values, scale)
        .into_iter()
        .zip(segments)
    {
        if rect.width() > 0.5 {
            painter
                .with_clip_rect(rect.intersect(painter.clip_rect()))
                .rect_filled(track, cr(4.0), *color);
        }
    }
    if let Some(limit) = budget.filter(|&limit| limit < scale) {
        let x = track.left() + track.width() * limit as f32 / scale as f32;
        painter.vline(
            x,
            track.y_range().expand(3.0),
            Stroke::new(2.0_f32, if over { theme.danger } else { theme.text }),
        );
    }
}

pub fn empty_state(ui: &mut Ui, icon: IconKind, title: &str, detail: &str, theme: &Theme) {
    ui.vertical_centered(|ui| {
        ui.add_space(18.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
        ui.painter()
            .circle_filled(rect.center(), 20.0, with_alpha(theme.accent, 0.10));
        paint_icon(
            ui.painter(),
            rect.shrink(9.0),
            icon,
            with_alpha(theme.accent, 0.85),
            1.5,
        );
        ui.label(RichText::new(title).size(13.0).strong().color(theme.text));
        if !detail.is_empty() {
            ui.label(meta(detail, theme));
        }
        ui.add_space(18.0);
    });
}

pub fn symbol_row(
    ui: &mut Ui,
    symbol: &SymbolInfo,
    selected: bool,
    trailing: Option<&str>,
    theme: &Theme,
) -> Response {
    let id = ui.make_persistent_id(symbol.id.as_str());
    let item = NavItem {
        icon: IconKind::for_symbol(symbol.kind),
        label: symbol.label(),
        trailing: trailing.map(str::to_owned),
        active: selected,
        indent: 0,
    };
    let response = sidebar_nav_row(ui, id, item, theme);
    symbol_hint(response, symbol)
}

pub fn symbol_hint(response: Response, symbol: &SymbolInfo) -> Response {
    let named = symbol.display_name.is_some();
    let slug = named.then_some(symbol.symbol.as_str());
    let summary = Some(symbol.summary.as_str()).filter(|text| !text.is_empty());
    let lines: Vec<_> = slug.into_iter().chain(summary).collect();
    if lines.is_empty() {
        response
    } else {
        response.on_hover_text(lines.join("\n"))
    }
}

pub fn search_field(
    ui: &mut Ui,
    text: &mut String,
    hint: &str,
    width: f32,
    theme: &Theme,
) -> Response {
    let id = ui.make_persistent_id(("search", hint));
    named_search_field(ui, id, text, (hint, width), theme)
}

pub(crate) fn named_search_field(
    ui: &mut Ui,
    id: Id,
    text: &mut String,
    (hint, width): (&str, f32),
    theme: &Theme,
) -> Response {
    ui.add(
        egui::TextEdit::singleline(text)
            .id(id)
            .hint_text(RichText::new(hint).color(theme.text_faint))
            .margin(Margin::symmetric(8, 5))
            .desired_width(width),
    )
}

pub fn severity_color(severity: DiagnosticSeverity, theme: &Theme) -> Color32 {
    match severity {
        DiagnosticSeverity::Error => theme.danger,
        DiagnosticSeverity::Warning => theme.warn,
        DiagnosticSeverity::Info => theme.accent,
    }
}

fn severity_icon(severity: DiagnosticSeverity) -> IconKind {
    match severity {
        DiagnosticSeverity::Error => IconKind::Error,
        DiagnosticSeverity::Warning => IconKind::Warning,
        DiagnosticSeverity::Info => IconKind::Info,
    }
}

pub fn diagnostic_row(
    ui: &mut Ui,
    diagnostic: &Diagnostic,
    path: &str,
    theme: &Theme,
) -> Option<UiEvent> {
    let message = labels::diagnostic(diagnostic);
    let width = ui.available_width().max(120.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &message));
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.10);
    paint_row_state(
        ui.painter(),
        rect,
        false,
        response.has_focus(),
        hover,
        theme,
    );

    let mut fix_clicked = false;
    let mut right = rect.right() - 8.0;
    if let Some(fix) = &diagnostic.quick_fix {
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    Pos2::new(rect.left() + 26.0, rect.top()),
                    Pos2::new(right, rect.bottom()),
                ))
                .layout(Layout::right_to_left(Align::Center)),
        );
        let label = labels::quick_fix(&fix.kind);
        let button = pill_button(&mut child, Some(IconKind::Fix), &label, false, theme);
        fix_clicked = button.clicked();
        right = button.rect.left() - 10.0;
    }

    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let center = rect.center().y;
    paint_icon(
        &painter,
        Rect::from_center_size(Pos2::new(rect.left() + 15.0, center), Vec2::splat(14.0)),
        severity_icon(diagnostic.severity),
        severity_color(diagnostic.severity, theme),
        1.4,
    );
    let left = rect.left() + 30.0;
    let location = format!(
        tr!(location_fmt),
        path = path,
        line = diagnostic.span.start_line,
        column = diagnostic.span.start_col
    );
    let space = (right - left).max(0.0);
    let place = elided(
        &painter,
        &location,
        FontId::monospace(11.0),
        theme.text_faint,
        space * 0.45,
    );
    let text = elided(
        &painter,
        &message,
        FontId::proportional(12.5),
        theme.text,
        space - place.size().x - 12.0,
    );
    paint_left(&painter, Pos2::new(right - place.size().x, center), place);
    paint_left(&painter, Pos2::new(left, center), text);

    let response = response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(&message);
    if fix_clicked {
        diagnostic.quick_fix.clone().map(UiEvent::ApplyQuickFix)
    } else {
        response
            .clicked()
            .then(|| UiEvent::Reveal(diagnostic.span.clone()))
    }
}

pub(crate) fn grade_color(grade: RatingGrade, theme: &Theme) -> Color32 {
    match grade {
        RatingGrade::A => theme.ok,
        RatingGrade::B => theme.accent,
        RatingGrade::C => theme.warn,
        RatingGrade::D => theme.danger,
    }
}

fn supports_grade(reason: &RatingReason) -> bool {
    match reason {
        RatingReason::ConcisePrompt
        | RatingReason::HasClearTrigger
        | RatingReason::GroundedPrinciples { .. }
        | RatingReason::HasOutcomeGates { .. }
        | RatingReason::OrderedPhases { .. }
        | RatingReason::TypedRoutes { .. }
        | RatingReason::HasVerbatimBody => true,
        RatingReason::PhasesWithExitGates { covered, total }
        | RatingReason::VerifiedAttachments {
            verified: covered,
            total,
        } => covered >= total,
        RatingReason::MissingTrigger
        | RatingReason::UngroundedPrincipleCount { .. }
        | RatingReason::MissingOutcomeGates
        | RatingReason::MissingPhases
        | RatingReason::MissingRoutes
        | RatingReason::MissingAttachments { .. }
        | RatingReason::MissingVerbatimBody
        | RatingReason::ExcessiveCeremony
        | RatingReason::HighBodyTokens { .. } => false,
    }
}

pub fn rating_card(ui: &mut Ui, rating: &SkillRating, theme: &Theme) {
    let color = grade_color(rating.grade, theme);
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
            let grade = labels::grade(rating.grade);
            response.widget_info(|| WidgetInfo::labeled(Role::Label, true, grade));
            paint_score(ui.painter(), rect, rating.score, color, theme);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                grade,
                FontId::proportional(20.0),
                color,
            );
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr!(grade))
                            .size(12.5)
                            .strong()
                            .color(theme.text),
                    );
                    ui.label(meta(rating.score.to_string(), theme).monospace());
                });
                for reason in &rating.reasons {
                    let good = supports_grade(reason);
                    let (icon, color) = if good {
                        (IconKind::Check, theme.ok)
                    } else {
                        (IconKind::Warning, theme.warn)
                    };
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                        paint_icon(ui.painter(), rect, icon, color, 1.4);
                        ui.label(meta(labels::rating_reason(reason), theme));
                    });
                }
            });
        });
    });
}

fn paint_score(painter: &Painter, rect: Rect, score: u8, color: Color32, theme: &Theme) {
    let radius = rect.width() * 0.5 - 3.0;
    painter.circle_stroke(
        rect.center(),
        radius,
        Stroke::new(4.0_f32, theme.surface_hi),
    );
    let sweep = f32::from(score.min(100)) / 100.0 * std::f32::consts::TAU;
    let points = (0..=48)
        .map(|i| {
            let angle = sweep * i as f32 / 48.0 - std::f32::consts::FRAC_PI_2;
            rect.center() + Vec2::angled(angle) * radius
        })
        .collect();
    painter.line(points, Stroke::new(4.0_f32, color));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacked_tokens_stay_ordered_and_inside_the_track() {
        let track = Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, 8.0));
        let rects = segment_rects(track, &[20, 30], 100);
        assert_eq!((rects[0].left(), rects[0].right()), (0.0, 20.0));
        assert_eq!((rects[1].left(), rects[1].right()), (20.0, 50.0));
        let full = segment_rects(track, &[90, 90], 100);
        assert_eq!(full[1].right(), track.right());
        assert_eq!(segment_rects(track, &[0], 0)[0].width(), 0.0);
    }
}
