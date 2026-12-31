mod placement;

pub use placement::Site;

use egui::{
    Area, Color32, Context, CornerRadius, Frame, Id, LayerId, Margin, Mesh, Order, Painter, Popup,
    Rect, Shape, Stroke, StrokeKind, Ui,
};
use placement::{RING, around, place};
use std::hash::Hash;

pub struct Spotlight<'a> {
    pub id: Id,
    pub site: Site<'a>,
    pub drawer: Option<(LayerId, Rect)>,
    pub frame: Frame,
    pub scrim: Color32,
    pub accent: Color32,
}

pub struct Fit {
    pub width: f32,
    pub is_clipped: bool,
    pub is_bar: bool,
    pub max_body_height: f32,
    pub room: f32,
}

pub struct CardResponse<R> {
    pub inner: R,
    pub body_height: f32,
    pub visible_body_height: f32,
}

const SETTLED: f32 = 0.5;
const SLIM: Margin = Margin::symmetric(8, 4);

#[derive(Clone, Copy)]
struct Heights {
    chrome: f32,
    body: f32,
}

impl Heights {
    fn total(self) -> f32 {
        self.chrome + self.body
    }

    fn differs(self, other: Self) -> bool {
        (self.chrome - other.chrome).abs() > SETTLED || (self.body - other.body).abs() > SETTLED
    }
}

impl Default for Heights {
    fn default() -> Self {
        Self {
            chrome: 104.0,
            body: 140.0,
        }
    }
}

impl Spotlight<'_> {
    pub fn show<R>(
        &self,
        ctx: &Context,
        content_key: impl Hash + std::fmt::Debug,
        contents: impl FnOnce(&mut Ui, &Fit) -> CardResponse<R>,
    ) -> R {
        let content = self.id.with(content_key);
        let key = |width: f32| content.with(width.round() as i32);
        let known = |width: f32| -> Heights {
            ctx.data(|data| data.get_temp(key(width)))
                .unwrap_or_default()
        };
        let placement = place(&self.site, |width| known(width).total());
        self.highlight(ctx, &placement.holes);
        let card = placement.card;
        let before = known(card.width());
        let frame = match placement.is_bar {
            true => self.frame.inner_margin(SLIM),
            false => self.frame,
        };
        let margin = frame.total_margin().sum();
        let fit = Fit {
            width: card.width(),
            is_bar: placement.is_bar,
            is_clipped: before.total() > card.height() + 1.0,
            max_body_height: (card.height() - before.chrome).max(0.0),
            room: self.site.space().height() - margin.y,
        };
        let size = card.size() - margin;
        let shown = Area::new(self.id)
            .order(Order::Foreground)
            .movable(false)
            .fade_in(false)
            .fixed_pos(card.min)
            .constrain_to(self.site.space())
            .show(ctx, |ui| {
                frame
                    .show(ui, |ui| {
                        ui.set_width(size.x);
                        ui.set_max_height(size.y);
                        contents(ui, &fit)
                    })
                    .inner
            });
        if self.drawer.is_some() && !Popup::is_any_open(ctx) {
            ctx.move_to_top(shown.response.layer_id);
        }
        let response = shown.inner;
        let visible = response.visible_body_height.min(response.body_height);
        let after = Heights {
            chrome: shown.response.rect.height() - visible,
            body: response.body_height,
        };
        if !placement.is_bar && before.differs(after) {
            ctx.data_mut(|data| data.insert_temp(key(card.width()), after));
            ctx.request_repaint();
        }
        response.inner
    }

    fn highlight(&self, ctx: &Context, holes: &[Rect]) {
        if holes.is_empty() {
            return;
        }
        let scrim = LayerId::new(Order::Middle, self.id.with("scrim"));
        let covers = |rect: Rect| {
            holes
                .iter()
                .any(|hole| rect.expand(RING).contains_rect(*hole))
        };
        self.dim(&ctx.layer_painter(scrim), self.site.screen, holes);
        if let Some((layer, rect)) = self.drawer.filter(|(_, rect)| covers(*rect)) {
            let painter = ctx.layer_painter(layer).with_clip_rect(rect.expand(RING));
            self.dim(&painter, rect, holes);
        }
    }

    fn dim(&self, painter: &Painter, area: Rect, holes: &[Rect]) {
        let mut mesh = Mesh::default();
        for panel in around(area, holes) {
            mesh.add_colored_rect(panel, self.scrim);
        }
        painter.add(Shape::mesh(mesh));
        let glow = Stroke::new(RING, self.accent.gamma_multiply(0.28));
        let line = Stroke::new(2.0_f32, self.accent);
        for hole in holes {
            painter.rect_stroke(*hole, CornerRadius::same(9), glow, StrokeKind::Outside);
            painter.rect_stroke(*hole, CornerRadius::same(8), line, StrokeKind::Inside);
        }
    }
}

#[cfg(test)]
mod tests;
