use super::view_popup;
use crate::commands::Bindings;
use crate::guidance::{self, TOUR, route};
use crate::state::Studio;
use awp_ui::{Anchor, Site, Theme, TutorialAction, TutorialPage, TutorialStep, tutorial_view};
use egui::{Context, Popup, Rect, Vec2};

const MENU: Vec2 = Vec2::new(362.0, 460.0);

pub fn tutorial(ctx: &Context, studio: &Studio, theme: &Theme) -> Option<TutorialAction> {
    let tutorial = &studio.tutorial;
    let anchors = &studio.anchors;
    let step = tutorial.step;
    let lesson = route(step);
    let anchored = lesson.targets.iter().copied();
    let is_in_title = [TutorialStep::Search, TutorialStep::Workspace].contains(&step);
    let has_details = anchors.get(Anchor::InspectorPane).is_some();
    let more: &[Anchor] = match (tutorial.is_on_page(studio), is_in_title) {
        (true, true) => &[Anchor::WorkbenchMain],
        (false, false) => &[Anchor::PlacesList, Anchor::SidebarTree],
        _ if step == TutorialStep::Details && !has_details => &[Anchor::WorkbenchMain],
        _ => &[],
    };
    let more = more.iter().copied();
    let targets = anchored.chain(more.filter(|item| !lesson.targets.contains(item)));
    let spots: Vec<_> = targets.filter_map(|item| anchors.get(item)).collect();
    let has_menu = step == TutorialStep::ViewAs;
    let bar = spots.first().filter(|_| has_menu);
    let is_picking = Popup::is_id_open(ctx, view_popup());
    let shown = ctx.memory(|memory| memory.area_rect(view_popup()));
    let shown = shown.filter(|_| is_picking);
    let menu = bar.map(|bar| shown.unwrap_or(Rect::from_min_size(bar.left_bottom(), MENU)));
    let page = anchors.get(Anchor::WorkbenchMain);
    let is_in_page = page.is_some() && page == spots.first().copied();
    let locale = studio.shown.preferences.guide_locale;
    let bindings = Bindings::active(ctx, studio);
    let keys = guidance::keys(step, &bindings, locale);
    let terms = studio
        .session
        .as_ref()
        .map_or(&[][..], |session| session.snapshot.terms.as_slice());
    let selected = studio.session.as_ref().and_then(|s| match s.selected()? {
        awp_core::AnyEntityId::Term(id) => terms.iter().find(|term| &term.id == id),
        _ => None,
    });
    let entries = || guidance::entries(ctx, &Bindings::reference(bindings.vim), locale);
    let page = TutorialPage {
        locale,
        tour: TOUR,
        keys: &keys,
        concepts: |step| route(step).terms,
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
            rows: anchors.get(Anchor::Rows).filter(|_| is_in_page),
        },
        drawer: anchors.drawer,
    };
    tutorial_view(ctx, &page, theme)
}
