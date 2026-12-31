use super::{list_height, view_popup};
use crate::commands::Bindings;
use crate::guidance::{self, TOUR, route};
use crate::state::Studio;
use awp_ui::{
    Anchor, LookupState, Site, Theme, TutorialAction, TutorialPage, TutorialStep, tutorial_view,
};
use egui::{Context, KeyboardShortcut, LayerId, Order, Popup, Pos2, Rect, Vec2};

const MENU: f32 = 362.0;
const AROUND_LIST: f32 = 64.0;

fn menu_below(bar: Rect, screen: Rect) -> Rect {
    let size = Vec2::new(MENU, list_height(screen.height()) + AROUND_LIST);
    let left = bar.left().min(screen.right() - MENU).max(screen.left());
    Rect::from_min_size(Pos2::new(left, bar.bottom()), size)
}

fn targets(studio: &Studio) -> Vec<Anchor> {
    let tutorial = &studio.tutorial;
    let anchors = &studio.anchors;
    let is_shown = |anchor: &Anchor| anchors.get(*anchor).is_some();
    let step = tutorial.step;
    let is_in_title = [TutorialStep::Search, TutorialStep::Workspace].contains(&step);
    let is_on_page = tutorial.is_on_page(studio);
    let mut targets = route(step).targets.to_vec();
    if !is_on_page && !is_in_title {
        targets = vec![Anchor::PlacesList, Anchor::SidebarTree];
    } else if is_on_page && is_in_title
        || step == TutorialStep::Details && !is_shown(&Anchor::InspectorPane)
    {
        targets.push(Anchor::WorkbenchMain);
    }
    targets.retain(is_shown);
    if targets.is_empty() {
        targets.push(Anchor::SidebarToggle);
    }
    targets
}

pub fn tutorial(
    ctx: &Context,
    studio: &mut Studio,
    theme: &Theme,
    page_keys: [Option<KeyboardShortcut>; 2],
) -> Option<TutorialAction> {
    let mut search = std::mem::take(&mut studio.tutorial.search);
    let action = card(ctx, studio, (&mut search, page_keys), theme);
    studio.tutorial.search = search;
    action
}

fn card(
    ctx: &Context,
    studio: &Studio,
    (search, page_keys): (&mut LookupState, [Option<KeyboardShortcut>; 2]),
    theme: &Theme,
) -> Option<TutorialAction> {
    let tutorial = &studio.tutorial;
    let anchors = &studio.anchors;
    let step = tutorial.step;
    let targets = match tutorial.lookup {
        true => Vec::new(),
        false => targets(studio),
    };
    let spots = targets.into_iter().filter_map(|item| anchors.get(item));
    let spots: Vec<_> = spots.collect();
    let has_menu = step == TutorialStep::ViewAs;
    let bar = spots.first().filter(|_| has_menu);
    let picker = LayerId::new(Order::Foreground, view_popup());
    let was_picking = ctx.memory(|memory| memory.areas().visible_last_frame(&picker));
    let is_picking = was_picking || Popup::is_id_open(ctx, view_popup());
    let shown = ctx.memory(|memory| memory.area_rect(view_popup()));
    let shown = shown.filter(|_| is_picking);
    let menu = bar.map(|bar| shown.unwrap_or(menu_below(*bar, ctx.content_rect())));
    let page = anchors.get(Anchor::WorkbenchMain);
    let is_in_page = page.is_some() && page == spots.first().copied();
    let bindings = Bindings::active(ctx, studio);
    let keys = guidance::keys(step, &bindings);
    let terms = studio
        .session
        .as_ref()
        .map_or(&[][..], |session| session.snapshot.terms.as_slice());
    let selected = studio.session.as_ref().and_then(|s| match s.selected()? {
        awp_core::AnyEntityId::Term(id) => terms.iter().find(|term| &term.id == id),
        _ => None,
    });
    let entries = || guidance::entries(ctx, &Bindings::for_lookup(ctx, studio));
    let page = TutorialPage {
        tour: TOUR,
        keys: &keys,
        page_keys,
        neighbours: tutorial.neighbours(),
        lookup: tutorial.lookup,
        workspace: terms,
        selected,
        help: &entries,
        step,
        done: &tutorial.done,
        is_scarce: tutorial.is_scarce,
        site: Site {
            screen: ctx.content_rect(),
            room: anchors.room,
            spots: &spots,
            menu,
            is_menu_open: is_picking,
            rows: anchors.get(Anchor::Rows).filter(|_| is_in_page),
        },
        drawer: anchors.drawer,
    };
    tutorial_view(ctx, &page, search, theme)
}
