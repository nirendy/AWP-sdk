use egui::{Pos2, Rect, Vec2};

pub(crate) const RING: f32 = 4.0;
const CARD: f32 = 340.0;
const GAP: f32 = 8.0;
const APART: f32 = 14.0;
const NARROWEST: f32 = 288.0;
const SLIMMEST: f32 = 210.0;
const KEEPS: f32 = 480.0;
const SHORTEST: f32 = 120.0;
const SHARE: f32 = 0.6;
const HEADER: f32 = 36.0;
const BAR: f32 = 36.0;

#[derive(Debug, Clone, Copy)]
pub struct Site<'a> {
    pub screen: Rect,
    pub room: Rect,
    pub spots: &'a [Rect],
    pub menu: Option<Rect>,
    pub is_menu_open: bool,
    pub rows: Option<Rect>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Placement {
    pub card: Rect,
    pub holes: Vec<Rect>,
    pub is_bar: bool,
}

impl Site<'_> {
    pub(crate) fn space(&self) -> Rect {
        let space = self.room.shrink(GAP);
        match space.height() < SHORTEST - 2.0 * GAP {
            true => self.screen.shrink(GAP),
            false => space,
        }
    }
}

fn stacked(space: Rect, rows: Option<Rect>, height: f32) -> (Rect, bool) {
    let (above, below) = match rows {
        Some(rows) => (
            rows.top() - APART - space.top(),
            space.bottom() - APART - rows.bottom(),
        ),
        None => (0.0, space.height() * SHARE),
    };
    let is_above = below < height && above > below;
    let free = if is_above { above } else { below };
    let free = match free < SHORTEST {
        true => (space.height() * SHARE).max(SHORTEST),
        false => free,
    };
    let height = height.min(free).min(space.height());
    let top = match is_above {
        true => space.top(),
        false => space.bottom() - height,
    };
    let size = Vec2::new(space.width(), height);
    let card = Rect::from_min_size(Pos2::new(space.left(), top), size);
    (card, is_above)
}

fn off_menu(space: Rect, menu: Rect, height: impl Fn(f32) -> f32) -> Option<Rect> {
    let beside = |left: f32, width: f32| {
        let size = Vec2::new(width, height(width).min(space.height()));
        Rect::from_min_size(Pos2::new(left, space.top()), size)
    };
    let to_the_right = |width: f32| beside(menu.right() + GAP, width);
    let right = space.right() - menu.right() - GAP;
    if right >= NARROWEST {
        return Some(to_the_right(CARD.min(right)));
    }
    let left = menu.left() - space.left() - GAP;
    if left >= SLIMMEST {
        let width = CARD.min(left);
        return Some(beside(menu.left() - GAP - width, width));
    }
    let (free, _) = beyond(space, menu);
    if free >= SHORTEST {
        return Some(across(space, menu, height(space.width()).min(free)));
    }
    (right >= SLIMMEST).then(|| to_the_right(right))
}

fn beyond(space: Rect, menu: Rect) -> (f32, bool) {
    let below = space.bottom() - menu.bottom() - GAP;
    let above = menu.top() - space.top() - GAP;
    (below.max(above), below >= above)
}

fn across(space: Rect, menu: Rect, height: f32) -> Rect {
    let top = match beyond(space, menu).1 {
        true => space.bottom() - height,
        false => space.top(),
    };
    let size = Vec2::new(space.width(), height);
    Rect::from_min_size(Pos2::new(space.left(), top), size)
}

pub(crate) fn place(site: &Site<'_>, height: impl Fn(f32) -> f32) -> Placement {
    let edge = site.screen.shrink(1.0);
    let ringed = site.spots.iter();
    let ringed = ringed.map(|spot| spot.expand(RING).intersect(edge));
    let mut holes: Vec<_> = ringed.filter(|hole| hole.is_positive()).collect();
    let space = site.space();
    let width = CARD.min(space.width());
    let at = |left: f32, top: f32, width: f32| {
        let height = height(width).min(space.height());
        let left = left.min(space.right() - width).max(space.left());
        let top = top.min(space.bottom() - height).max(space.top());
        Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, height))
    };
    let is_inside = |hole: &Rect| hole.intersects(space);
    let inside = holes.iter().filter(|hole| is_inside(hole));
    let Some(target) = inside.copied().reduce(Rect::union) else {
        let (card, is_bar) = match (holes.first(), site.menu) {
            (Some(_), Some(menu)) => match off_menu(space, menu, &height) {
                Some(card) => (card, false),
                None if site.is_menu_open => (across(space, menu, BAR), true),
                None => (at(space.right(), space.bottom(), width), false),
            },
            (Some(hole), None) => (at(hole.left(), space.top(), width), false),
            (None, _) => (at(space.right(), space.top(), width), false),
        };
        return Placement {
            card,
            holes,
            is_bar,
        };
    };
    let placed = |card: Rect, holes: Vec<Rect>| Placement {
        card,
        holes,
        is_bar: false,
    };
    let is_beside = space.width() >= KEEPS + GAP + width;
    let least = if is_beside { NARROWEST } else { SLIMMEST };
    let sides = [
        space.right() - target.right() - APART,
        target.left() - APART - space.left(),
    ];
    if let Some(right) = sides.iter().position(|side| *side >= least) {
        let width = width.min(sides[right]);
        let left = match right {
            0 => target.right() + APART,
            _ => target.left() - APART - width,
        };
        let card = at(left, target.top(), width);
        return placed(card, holes);
    }
    let below = target.bottom() + APART;
    if space.bottom() - below >= height(width) {
        let card = at(target.center().x - width * 0.5, below, width);
        return placed(card, holes);
    }
    let (card, is_above) = match is_beside {
        true => {
            let header = holes.iter().find(|hole| is_inside(hole));
            let header = header.map_or(space.top(), |hole| hole.top() + HEADER);
            let mut card = at(space.right(), header, width);
            card.set_top(card.top().max(header.min(space.bottom() - SHORTEST)));
            (card, false)
        }
        false => {
            let mut tall = height(space.width());
            if site.rows.is_none() {
                let last = holes
                    .iter()
                    .filter(|hole| is_inside(hole))
                    .map(|hole| hole.top())
                    .fold(space.top(), f32::max);
                let free = space.bottom() - last - APART - HEADER;
                tall = tall.min(free.max(SHORTEST));
            }
            stacked(space, site.rows, tall)
        }
    };
    for hole in holes.iter_mut().filter(|hole| is_inside(hole)) {
        match (is_beside, is_above) {
            (true, _) => hole.set_right(hole.right().min(card.left() - APART)),
            (_, true) => hole.set_top(hole.top().max(card.bottom() + APART)),
            _ => hole.set_bottom(hole.bottom().min(card.top() - APART)),
        }
    }
    holes.retain(Rect::is_positive);
    placed(card, holes)
}

pub(crate) fn around(area: Rect, holes: &[Rect]) -> Vec<Rect> {
    let holes = holes.iter().map(|hole| hole.intersect(area));
    let mut holes: Vec<_> = holes.filter(|hole| hole.is_positive()).collect();
    holes.sort_by(|a, b| a.left().total_cmp(&b.left()));
    let edges = holes.iter().flat_map(|hole| [hole.top(), hole.bottom()]);
    let mut edges: Vec<_> = edges.chain([area.top(), area.bottom()]).collect();
    edges.sort_by(f32::total_cmp);
    edges.dedup();
    let mut panels = Vec::new();
    for band in edges.windows(2) {
        let middle = (band[0] + band[1]) * 0.5;
        let mut left = area.left();
        for hole in holes.iter().filter(|hole| hole.y_range().contains(middle)) {
            if hole.left() > left {
                panels.push(Rect::from_x_y_ranges(left..=hole.left(), band[0]..=band[1]));
            }
            left = left.max(hole.right());
        }
        if area.right() > left {
            panels.push(Rect::from_x_y_ranges(
                left..=area.right(),
                band[0]..=band[1],
            ));
        }
    }
    panels
}
