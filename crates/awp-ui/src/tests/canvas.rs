use super::fixture::{premise, principle};
use super::*;
use crate::lineage_canvas::OVERSCROLL_MARGIN;
use crate::lineage_layout::header_rects;
use std::collections::BTreeSet;

fn demo() -> Scope {
    Scope::Project(ProjectId::new(["demo#project", "demo"].join(":")))
}

fn symbol(id: AnyEntityId, scope: Scope) -> SymbolInfo {
    let slug = id.as_str().rsplit(':').next().unwrap().to_owned();
    SymbolInfo {
        module: module(),
        kind: id.kind(),
        symbol: slug,
        scope,
        display_name: None,
        summary: String::new(),
        span: Some(span(0, 1)),
        id,
    }
}

pub fn decision(name: &str, serves: Vec<AnyEntityId>, tensions: Vec<AnyEntityId>) -> Decision {
    Decision {
        priority: None,
        confidence: None,
        review_by: None,
        id: DecisionId::canonical(&module(), name),
        symbol: name.into(),
        module: module(),
        title: name.into(),
        area: "layout".into(),
        status: DecisionStatus::Accepted,
        summary: name.into(),
        review_trigger: None,
        serves,
        tensions,
        upstream: Vec::new(),
        spec_file: None,
        body_lines: 3,
        span: span(0, 1),
    }
}

fn crowd() -> WorkspaceSnapshot {
    let mut snapshot = WorkspaceSnapshot::default();
    for (count, scope) in [(20, Scope::Global), (24, demo())] {
        let start = snapshot.premises.len();
        for index in start..start + count {
            let root = format!("Root{index}");
            let rule = format!("Rule{index}");
            snapshot.premises.push(premise(&root));
            let rule = principle(&rule, GroundingMode::All, &[&root]);
            let ids = [
                entity(PremiseId::canonical(&module(), &root)),
                entity(rule.id.clone()),
            ];
            snapshot.principles.push(rule);
            let symbols = ids.map(|id| symbol(id, scope.clone()));
            snapshot.symbols.extend(symbols);
        }
    }
    snapshot
}

fn canvas(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    falsified: Option<&PremiseId>,
    state: &mut LineageState,
    theme: &Theme,
) -> Option<UiEvent> {
    let scope = (&LineageScope::Workspace, ViewFilter::everything());
    lineage_canvas(ui, snapshot, scope, falsified, state, theme)
}

#[test]
fn canvas_traces_on_click_and_toggles_a_premise_on_double_click() {
    let mut snapshot = snapshot();
    let low = PremiseId::canonical(&module(), "Low");
    for item in &mut snapshot.premises {
        item.statement = String::new();
    }
    for (falsified, expected) in [(None, Some(low.clone())), (Some(&low), None)] {
        for (times, wanted) in [(1, None), (2, Some(UiEvent::Falsify(expected)))] {
            let mut state = LineageState::default();
            let event = Stage::new().press(("Low", times), |ui, theme| {
                canvas(ui, &snapshot, falsified, &mut state, theme)
            });
            assert_eq!(event, wanted);
            assert_eq!(state.traced, Some(entity(low.clone())));
        }
    }
}

#[test]
fn column_headers_never_overlap_at_any_zoom_or_offset() {
    let bounds = Rect::from_min_max(Pos2::new(10.0, 4.0), Pos2::new(900.0, 26.0));
    for scale in [0.35, 0.72, 1.0, 3.0] {
        for shift in [-2400.0, -300.0, 0.0, 500.0] {
            let span = |start: f32, end: f32| (start * scale + shift, end * scale + shift);
            let spans = [span(0.0, 216.0), span(296.0, 512.0), span(592.0, 808.0)];
            let places = header_rects(&spans, bounds, 12.0);
            for pair in places.windows(2) {
                assert!(pair[1].left() >= pair[0].right() + 11.9, "{places:?}");
            }
            for place in places.iter().filter(|place| place.width() > 0.0) {
                assert!(place.left() >= bounds.left() && place.right() <= bounds.right() + 0.1);
            }
        }
    }
}

#[test]
fn a_crowded_workspace_opens_only_the_global_lane_until_a_lane_is_chosen() {
    let snapshot = crowd();
    let whole = lineage(&snapshot, &LineageScope::Workspace);
    let open = |shown: &Lineage| -> Vec<bool> { shown.lanes.iter().map(|l| l.is_open).collect() };
    assert_eq!(open(&whole), [true, false]);
    assert_eq!(whole.nodes.len(), 40);
    assert_eq!(whole.lanes[1].counts[&SymbolKind::Premise], 24);

    let focus: BTreeSet<_> = [demo()].into();
    let filter = ViewFilter {
        keep: &|_| true,
        focus: &focus,
        ..ViewFilter::everything()
    };
    let scope = LineageScope::Workspace;
    let graph = Graph::new(&snapshot, &scope, filter, Layers::default());
    let openness = Openness {
        chosen: &Default::default(),
        focus: &focus,
        traced: None,
        search: "",
    };
    assert_eq!(open(&Lineage::new(graph, &openness)), [false, true]);

    let state = LineageState::default();
    let view = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0));
    let transform = state.transform(view, whole.bounds());
    assert!(transform.scaling >= 0.72);
    assert_eq!((transform * whole.bounds()).top(), view.top());
}

#[test]
fn a_click_on_a_banner_closes_its_lane_and_expand_all_opens_every_lane() {
    let snapshot = crowd();
    let mut state = LineageState::default();
    let mut stage = Stage::new();
    let banner = ["Global", module().as_str()].join(" · ");
    let has_node = |stage: &mut Stage, state: &mut LineageState, name: &str| {
        let texts = stage.texts(|ui, theme| canvas(ui, &snapshot, None, state, theme));
        texts.iter().any(|text| text == name)
    };
    assert!(has_node(&mut stage, &mut state, "root0"));
    stage.press((&banner, 1), |ui, theme| {
        canvas(ui, &snapshot, None, &mut state, theme)
    });
    assert!(!has_node(&mut stage, &mut state, "root0"));
    stage.press((tr_views!(expand_all), 1), |ui, theme| {
        canvas(ui, &snapshot, None, &mut state, theme)
    });
    assert!(has_node(&mut stage, &mut state, "root0"));
    assert_eq!(state.lanes.values().filter(|open| **open).count(), 2);
}

#[test]
fn a_false_premise_reaches_the_decisions_that_rest_on_it() {
    let mut snapshot = snapshot();
    let second = entity(PrincipleId::canonical(&module(), "Second"));
    let plan = decision("Plan", vec![second], Vec::new());
    let loose = decision("Loose", Vec::new(), Vec::new());
    let id = entity(plan.id.clone());
    snapshot.decisions = vec![plan, loose];
    snapshot.falsifications[0].items.push(ImpactedItem {
        kind: SymbolKind::Decision,
        id: id.clone(),
        label: "Plan".into(),
        severity: ImpactSeverity::Falls,
        path: Vec::new(),
    });
    let shown = lineage(&snapshot, &LineageScope::Workspace);
    let low = shown.find(&entity(PremiseId::canonical(&module(), "Low")));
    let node = shown.find(&id).unwrap();
    assert!(shown.trace(low.unwrap()).nodes.contains(&node));
    let decisions = |node: &&crate::lineage_layout::Node| node.id.kind() == SymbolKind::Decision;
    assert_eq!(shown.nodes.iter().filter(decisions).count(), 1);

    let theme = theme_for(ThemeKind::Obsidian);
    let report = &snapshot.falsifications[0];
    let scene = crate::lineage_scene::Scene {
        snapshot: &snapshot,
        trace: None,
        falsified: Some(&report.premise_id),
        impact: report.items.iter().map(|i| (&i.id, i.severity)).collect(),
        search: String::new(),
        theme: &theme,
        lineage: shown,
    };
    assert_eq!(scene.tint(&id), Some(theme.danger));

    let layers = Layers {
        decisions: false,
        ..Layers::default()
    };
    let filter = ViewFilter::everything();
    let graph = Graph::new(&snapshot, &LineageScope::Workspace, filter, layers);
    assert!(graph.items.iter().all(|item| item.id != id));
}

#[test]
fn a_huge_pan_never_moves_the_graph_beyond_its_margin() {
    let view = Rect::from_min_size(Pos2::new(30.0, 60.0), Vec2::new(600.0, 400.0));
    let margin = OVERSCROLL_MARGIN + 0.01;
    for size in [Vec2::new(200.0, 90.0), Vec2::new(2600.0, 1900.0)] {
        let graph = Rect::from_min_size(Pos2::new(-40.0, -700.0), size);
        for factor in [0.2, 1.0, 6.0] {
            for (x, y) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                let mut state = LineageState::default();
                state.zoom_at(view.center(), factor, view, graph);
                state.pan += Vec2::new(x, y) * 10_000.0;
                state.settle(view, graph);
                let shown = state.transform(view, graph) * graph;
                if shown.width() > view.width() {
                    assert!(shown.left() <= view.left() + margin, "{shown:?}");
                    assert!(shown.right() >= view.right() - margin, "{shown:?}");
                } else {
                    let drift = (shown.center().x - view.center().x).abs();
                    assert!(drift <= margin, "{shown:?}");
                }
                assert!(shown.top() <= view.top() + margin, "{shown:?}");
                let lowest = view.bottom().min(view.top() + shown.height());
                assert!(shown.bottom() >= lowest - margin, "{shown:?}");
            }
        }
    }
}

#[test]
fn a_huge_wheel_scroll_keeps_the_lineage_on_the_canvas() {
    for snapshot in [snapshot(), crowd()] {
        for delta in [-10_000.0, 10_000.0] {
            let mut state = LineageState::default();
            let mut stage = Stage::new();
            let mut show = |ui: &mut Ui, theme: &Theme| {
                canvas(ui, &snapshot, None, &mut state, theme);
            };
            stage.frame(Vec::new(), &mut show);
            let wheel = Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::splat(delta),
                modifiers: Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
            };
            let pointer = Event::PointerMoved(Pos2::new(500.0, 400.0));
            stage.frame(vec![pointer, wheel], &mut show);
            for _ in 0..30 {
                stage.frame(Vec::new(), &mut show);
            }
            let (_, texts) = stage.painted(Vec::new(), &mut show);
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0));
            let is_node = |text: &str| {
                ["Low", "First", "root", "rule"]
                    .iter()
                    .any(|name| text.starts_with(name))
            };
            let mut nodes = texts.iter().filter(|(text, _)| is_node(text));
            assert!(
                nodes.any(|(_, place)| screen.contains(*place)),
                "{delta}{texts:?}"
            );
        }
    }
}

#[test]
fn a_chart_without_dots_draws_nothing() {
    let empty = crate::chart::Chart::default();
    let press = |ui: &mut Ui, theme: &Theme| {
        crate::chart::chart(ui, ("a", "b"), &empty, (None, 200.0), theme)
    };
    assert_eq!(Stage::new().texts(press), Vec::<String>::new());
}
