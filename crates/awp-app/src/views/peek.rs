use super::inspector::relations;
use crate::commands::{Bindings, Command};
use crate::session::Session;
use crate::state::Studio;
use awp_core::AnyEntityId;
use awp_ui::{
    Cursor, Theme, UiEvent, cr, entity_facts, surface_facts, tr_delivery, tr_relations, why_here,
};
use egui::{
    Align2, Area, Context, Frame, Id, Label, Margin, Order, Rect, RichText, ScrollArea, Stroke, Ui,
    Vec2,
};

const WIDTH: f32 = 420.0;
const HEIGHT: f32 = 360.0;
const CHROME: f32 = 60.0;

pub enum Subject {
    Delivery,
    Entity(AnyEntityId),
    Note(String, Vec<String>),
    Surface(String),
    Relations(AnyEntityId),
}

pub struct Peeked {
    pub row: Rect,
    pub is_beside: bool,
    pub subject: Subject,
}

pub fn note(ui: &mut Ui, (title, lines): (&str, &[String]), theme: &Theme) {
    let title = RichText::new(title).size(14.0).strong();
    ui.add(Label::new(title.color(theme.text)).wrap());
    for line in lines {
        let line = RichText::new(line).color(theme.text);
        ui.add(Label::new(line).wrap());
    }
}

fn shown_key<'a>(session: &'a Session, subject: &'a Subject) -> &'a str {
    match subject {
        Subject::Delivery => session.delivery.cursor.key().unwrap_or_default(),
        Subject::Entity(id) => id.as_str(),
        Subject::Note(title, _) | Subject::Surface(title) => title,
        Subject::Relations(id) => id.as_str(),
    }
}

pub fn peek(
    ctx: &Context,
    studio: &Studio,
    peeked: &Peeked,
    space: Rect,
    theme: &Theme,
) -> Option<UiEvent> {
    let session = studio.session.as_ref()?;
    let today = studio.today();
    let shown = (&session.snapshot, today.as_str());
    let is_high = peeked.row.center().y < space.center().y;
    let (pivot, place) = match (peeked.is_beside, is_high) {
        (true, true) => (
            Align2::LEFT_TOP,
            peeked.row.right_top() + Vec2::new(12.0, 0.0),
        ),
        (true, false) => (
            Align2::LEFT_BOTTOM,
            peeked.row.right_bottom() + Vec2::new(12.0, 0.0),
        ),
        (false, true) => (
            Align2::LEFT_TOP,
            peeked.row.left_bottom() + Vec2::new(44.0, 4.0),
        ),
        (false, false) => (
            Align2::LEFT_BOTTOM,
            peeked.row.left_top() + Vec2::new(44.0, -4.0),
        ),
    };
    let frame = Frame::new()
        .fill(theme.surface_hi)
        .stroke(Stroke::new(1.0_f32, theme.accent))
        .corner_radius(cr(10.0))
        .inner_margin(Margin::same(12));
    Area::new(Id::unique("awp-peek"))
        .order(Order::Foreground)
        .pivot(pivot)
        .fixed_pos(place)
        .constrain_to(space.shrink(4.0))
        .show(ctx, |ui| {
            frame
                .show(ui, |ui| {
                    ui.set_width(WIDTH.min(space.width() - 60.0));
                    let height = HEIGHT.min(space.height() - CHROME);
                    let page = ScrollArea::vertical()
                        .id_salt(("peek", shown_key(session, &peeked.subject)))
                        .max_height(height)
                        .min_scrolled_height(height);
                    let page = page.show(ui, |ui| match &peeked.subject {
                        Subject::Delivery => {
                            let report = session.delivered()?.as_ref().ok()?;
                            let shown = (&session.snapshot, report);
                            why_here(ui, shown, &session.delivery, theme).event
                        }
                        Subject::Entity(id) => {
                            entity_facts(ui, shown, id, theme);
                            None
                        }
                        Subject::Note(title, lines) => {
                            note(ui, (title, lines), theme);
                            None
                        }
                        Subject::Surface(id) => {
                            let report = session.surfaces();
                            let surface = report.surfaces.iter().find(|item| item.id == *id)?;
                            surface_facts(ui, (&session.snapshot, report), surface, theme);
                            None
                        }
                        Subject::Relations(id) => {
                            entity_facts(ui, shown, id, theme);
                            let walk = (&[][..], false, &mut Cursor::default());
                            relations(ui, session, id, walk, theme)
                        }
                    });
                    if let Some(keys) = shortcut_hint(ctx, studio, &peeked.subject) {
                        let keys = RichText::new(keys).size(11.0);
                        ui.label(keys.color(theme.text_dim));
                    }
                    page.inner
                })
                .inner
        })
        .inner
}

fn shortcut_hint(ctx: &Context, studio: &Studio, subject: &Subject) -> Option<String> {
    let bindings = Bindings::active(ctx, studio);
    Some(match subject {
        Subject::Relations(_) => format!(
            tr_relations!(peek_uses_keys_fmt),
            source = bindings.hint(ctx, Command::Source)?,
            uses = bindings.hint(ctx, Command::Uses)?,
        ),
        _ => format!(
            tr_delivery!(peek_keys_fmt),
            open = bindings.hint(ctx, Command::Open)?
        ),
    })
}
