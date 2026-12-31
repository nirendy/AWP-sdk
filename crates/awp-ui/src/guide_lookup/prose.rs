use crate::Concept;
use crate::theme::{Theme, cr, with_alpha};
use egui::text::{CCursor, LayoutJob, TextFormat};
use egui::{
    CursorIcon, FontSelection, Label, Popup, PopupCloseBehavior, Response, RichText, Role, Sense,
    Stroke, StrokeKind, Ui, WidgetInfo, WidgetText,
};

const DEFINITION: f32 = 260.0;

pub(crate) fn prose(ui: &mut Ui, text: RichText, theme: &Theme) {
    let text = WidgetText::from(text);
    let source = text.into_layout_job(ui.style(), FontSelection::Default, ui.text_valign());
    let text = source.text.as_str();
    let plain = &source.sections[0].format;
    let marked = TextFormat {
        color: theme.accent,
        underline: Stroke::new(1.0_f32, theme.accent),
        ..plain.clone()
    };
    let terms: Vec<_> = Concept::mentions(text).collect();
    let mut job = LayoutJob::default();
    let mut end = 0;
    for (range, _) in &terms {
        job.append(&text[end..range.start], 0.0, plain.clone());
        job.append(&text[range.clone()], 0.0, marked.clone());
        end = range.end;
    }
    job.append(&text[end..], 0.0, plain.clone());
    let (origin, galley, paragraph) = Label::new(job).wrap().layout_in_ui(ui);
    paragraph.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), text));
    let edge = |byte: usize, prefer_next_row: bool| {
        galley.pos_from_cursor(CCursor {
            prefer_next_row,
            ..CCursor::end_of_str(&text[..byte])
        })
    };
    for (range, concept) in terms {
        let word = edge(range.start, true).union(edge(range.end, false));
        let word = word.translate(origin.to_vec2()).expand(1.0);
        let id = paragraph.id.with((text, range.start));
        let response = ui.interact(word, id, Sense::click());
        term(ui, &response, (&text[range], concept), theme);
    }
    ui.painter().galley(origin, galley, theme.text);
}

fn term(ui: &Ui, response: &Response, (word, concept): (&str, Concept), theme: &Theme) {
    let (label, definition) = concept.text();
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    let shown = Popup::from_toggle_button_response(response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .gap(4.0)
        .show(|ui| {
            let room = ui.ctx().content_rect().width() - 40.0;
            ui.set_max_width(DEFINITION.min(room));
            ui.strong(label);
            ui.add(Label::new(definition).wrap());
        });
    let is_open = shown.is_some();
    if is_open && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        response.request_focus();
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), word));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_description(definition);
        node.set_expanded(is_open);
    });
    if response.hovered() || response.has_focus() || is_open {
        let fill = with_alpha(theme.accent, 0.18);
        let line = Stroke::new(1.0_f32, theme.accent);
        ui.painter()
            .rect(response.rect, cr(3.0), fill, line, StrokeKind::Outside);
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
}
