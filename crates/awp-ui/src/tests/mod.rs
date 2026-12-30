mod fixture;
mod remote;

use crate::lineage_layout::Lineage;
use crate::*;
use awp_core::*;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Ui, Vec2};
use fixture::{module, snapshot, span};

struct Stage {
    ctx: egui::Context,
    theme: Theme,
    time: f64,
}

impl Stage {
    fn new() -> Self {
        let ctx = egui::Context::default();
        let theme = apply_theme(&ctx, ThemeKind::Obsidian);
        Self {
            ctx,
            theme,
            time: 0.0,
        }
    }

    fn frame<R>(&mut self, events: Vec<Event>, show: impl FnMut(&mut Ui, &Theme) -> R) -> R {
        self.painted(events, show).0
    }

    fn painted<R>(
        &mut self,
        events: Vec<Event>,
        mut show: impl FnMut(&mut Ui, &Theme) -> R,
    ) -> (R, Vec<(String, Pos2)>) {
        self.time += 0.05;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let theme = self.theme;
        let mut result = None;
        let output = self.ctx.run_ui(input, |ui| result = Some(show(ui, &theme)));
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut texts);
        }
        output.drop_without_applying_deltas();
        (result.expect("frame"), texts)
    }

    fn click<R>(
        &mut self,
        pos: Pos2,
        times: usize,
        mut show: impl FnMut(&mut Ui, &Theme) -> Option<R>,
    ) -> Option<R> {
        self.frame(Vec::new(), &mut show);
        let mut last = self.frame(vec![Event::PointerMoved(pos)], &mut show);
        for _ in 0..times {
            for pressed in [true, false] {
                let button = Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                last = self.frame(vec![button], &mut show).or(last);
            }
        }
        last
    }
}

fn collect(shape: &egui::Shape, texts: &mut Vec<(String, Pos2)>) {
    match shape {
        egui::Shape::Text(text) => {
            let center = text.pos + text.galley.size() * 0.5;
            texts.push((text.galley.text().to_owned(), center));
        }
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, texts)),
        _ => {}
    }
}

fn entity(id: impl Into<AnyEntityId>) -> AnyEntityId {
    id.into()
}

fn titles(lineage: &Lineage, column: usize) -> Vec<&str> {
    let mut nodes: Vec<_> = lineage
        .nodes
        .iter()
        .filter(|node| node.column == column)
        .collect();
    nodes.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
    nodes.iter().map(|node| node.title.as_str()).collect()
}

#[test]
fn formatted_copy_accepts_its_documented_arguments() {
    assert!(format!(tr!(errors_fmt), count = 3).contains('3'));
    assert!(format!(tr!(compiled_to_fmt), count = 2, path = "out").ends_with("out"));
    for text in [
        format!(tr!(workspace_missing_fmt), path = "@"),
        format!(tr!(workspace_not_dir_fmt), path = "@"),
        format!(tr!(workspace_io_fmt), path = "@"),
        format!(tr!(workspace_load_failed_fmt), detail = "@"),
        format!(tr!(saved_fmt), path = "@"),
        format!(tr!(warnings_fmt), count = "@"),
        format!(tr!(skills_count_fmt), count = "@"),
        format!(tr!(tokens_fmt), count = "@"),
        format!(tr!(hits_fmt), count = "@"),
    ] {
        assert_eq!(text.matches('@').count(), 1);
    }
}

#[test]
fn lineage_is_deterministic_and_each_node_owns_its_area() {
    let snapshot = snapshot();
    let lineage = Lineage::new(&snapshot, &LineageScope::Workspace);
    assert_eq!(lineage, Lineage::new(&snapshot, &LineageScope::Workspace));
    assert_eq!(lineage.nodes.len(), 8);
    for (index, node) in lineage.nodes.iter().enumerate() {
        assert!(lineage.bounds().contains_rect(node.rect));
        assert_eq!(lineage.hit(node.rect.center()), Some(index));
        for other in &lineage.nodes[index + 1..] {
            assert!(!node.rect.intersects(other.rect));
        }
    }
    let gap = lineage.nodes[0].rect.right_center() + Vec2::new(20.0, 0.0);
    assert_eq!(lineage.hit(gap), None);
}

#[test]
fn lineage_scope_follows_nested_bundles_and_real_dependencies() {
    let snapshot = snapshot();
    let scope = LineageScope::Bundle(BundleId::canonical(&module(), "Outer"));
    let lineage = Lineage::new(&snapshot, &scope);
    let mut principles = titles(&lineage, 1);
    principles.sort_unstable();
    assert_eq!(principles, ["First", "Second"]);

    let second = PrincipleId::canonical(&module(), "Second");
    let lineage = Lineage::new(&snapshot, &LineageScope::Principle(second.clone()));
    assert_eq!(titles(&lineage, 0), ["Low"]);
    assert_eq!(titles(&lineage, 1), ["Second"]);
    assert_eq!(titles(&lineage, 2).len(), 2);

    let whole = Lineage::new(&snapshot, &LineageScope::Workspace);
    let traced = whole.trace(whole.find(&entity(second)).expect("node"));
    let sibling = whole.find(&entity(PrincipleId::canonical(&module(), "First")));
    assert!(!traced.nodes.contains(&sibling.expect("node")));
}

#[test]
fn canvas_traces_on_click_and_toggles_a_premise_on_double_click() {
    let snapshot = snapshot();
    let low = PremiseId::canonical(&module(), "Low");
    let lineage = Lineage::new(&snapshot, &LineageScope::Workspace);
    let node = lineage.find(&entity(low.clone())).expect("node");
    let view = Rect::from_min_max(Pos2::new(20.0, 30.0), Pos2::new(980.0, 656.0));
    let state = LineageState::default();
    let pos = state.transform(view, lineage.bounds()) * lineage.nodes[node].rect.center();
    for (falsified, expected) in [(None, Some(low.clone())), (Some(&low), None)] {
        let mut state = LineageState::default();
        let scope = LineageScope::Workspace;
        let mut stage = Stage::new();
        let event = stage.click(pos, 1, |ui, theme| {
            lineage_canvas(ui, &snapshot, &scope, falsified, &mut state, theme)
        });
        assert_eq!(event, None);
        assert_eq!(state.traced, Some(entity(low.clone())));
        let mut state = LineageState::default();
        let event = Stage::new().click(pos, 2, |ui, theme| {
            lineage_canvas(ui, &snapshot, &scope, falsified, &mut state, theme)
        });
        assert_eq!(event, Some(UiEvent::Falsify(expected)));
        assert_eq!(state.traced, Some(entity(low.clone())));
    }
}

#[test]
fn zoom_keeps_the_point_under_the_pointer() {
    let view = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0));
    let graph = Rect::from_min_size(Pos2::new(0.0, -900.0), Vec2::new(912.0, 1800.0));
    let pointer = Pos2::new(140.0, 90.0);
    let mut state = LineageState::default();
    let before = state.transform(view, graph).inverse() * pointer;
    for factor in [1.4, 1.4, 0.3, 9.0] {
        state.zoom_at(pointer, factor, view, graph);
        let after = state.transform(view, graph).inverse() * pointer;
        assert!(before.distance(after) < 0.01);
    }
    state.reset_view();
    let top = state.transform(view, graph) * graph.left_top();
    assert!((top.y - view.top()).abs() < 0.01);
}

#[test]
fn quick_fix_button_does_not_also_reveal_its_row() {
    let fix = QuickFix {
        span: span(0, 3),
        replacement: "use".into(),
        kind: QuickFixKind::Generic,
    };
    let diagnostic = Diagnostic {
        code: DiagnosticCode::MissingAttachment { path: "a".into() },
        severity: DiagnosticSeverity::Warning,
        span: span(0, 3),
        quick_fix: Some(fix.clone()),
    };
    let click = |x: f32| {
        Stage::new().click(Pos2::new(x, 15.0), 1, |ui, theme| {
            diagnostic_row(ui, &diagnostic, "a.awp", theme)
        })
    };
    assert_eq!(click(975.0), Some(UiEvent::ApplyQuickFix(fix)));
    assert_eq!(click(60.0), Some(UiEvent::Reveal(span(0, 3))));
}

#[test]
fn palette_keys_choose_the_filtered_entry_and_close() {
    let entries = ["Alpha", "Beta", "Bravo"].map(|title| PaletteEntry {
        value: title,
        title: title.into(),
        detail: String::new(),
        icon: IconKind::Skill,
    });
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let mut state = PaletteState::default();
    state.toggle();
    let mut stage = Stage::new();
    let mut press = |events: Vec<Event>, state: &mut PaletteState| {
        stage.frame(events, |ui, theme| {
            command_palette_modal(ui.ctx(), state, &entries, theme)
        })
    };
    press(Vec::new(), &mut state);
    press(vec![Event::Text("b".into())], &mut state);
    assert_eq!(state.query, "b");
    assert_eq!(press(vec![key(egui::Key::ArrowDown)], &mut state), None);
    let chosen = press(vec![key(egui::Key::Enter)], &mut state);
    assert_eq!(chosen, Some("Bravo"));
    assert!(!state.open);
    state.toggle();
    press(Vec::new(), &mut state);
    assert_eq!(press(vec![key(egui::Key::Escape)], &mut state), None);
    assert!(!state.open);
}

#[test]
fn editor_types_reports_the_cursor_and_jumps_to_a_line() {
    let mut text = String::from("é\nab\ncd");
    let mut stage = Stage::new();
    let show = |stage: &mut Stage, text: &mut String, events, line| {
        stage.frame(events, |ui, theme| {
            awp_editor(ui, "source", text, &[], line, theme)
        })
    };
    show(&mut stage, &mut text, Vec::new(), Some(2));
    let output = show(&mut stage, &mut text, Vec::new(), None);
    assert_eq!(output.cursor_byte, Some(3));
    assert!(!output.changed);
    let output = show(&mut stage, &mut text, vec![Event::Text("x".into())], None);
    assert!(output.changed);
    assert_eq!(text, "é\nxab\ncd");
}
