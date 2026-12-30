mod bases;
mod canvas;
mod externals;
mod fixture;
mod pages;
mod remote;
mod studio;
mod surfaces;
mod tutorial;
mod views;

use crate::lineage_layout::{Lineage, Openness};
use crate::lineage_select::{Graph, Tier};
use crate::*;
use awp_core::*;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Ui, Vec2};
use fixture::{module, snapshot, span};

struct Stage {
    ctx: egui::Context,
    theme: Theme,
    time: f64,
    size: Vec2,
}

impl Stage {
    fn new() -> Self {
        let ctx = egui::Context::default();
        let theme = apply_theme(&ctx, ThemeKind::Obsidian);
        Self {
            ctx,
            theme,
            time: 0.0,
            size: Vec2::new(1000.0, 700.0),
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
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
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

    fn place<R>(&mut self, text: &str, mut show: impl FnMut(&mut Ui, &Theme) -> R) -> Pos2 {
        self.frame(Vec::new(), &mut show);
        let (_, texts) = self.painted(Vec::new(), &mut show);
        let found = texts.iter().find(|(shown, _)| shown == text);
        found.unwrap_or_else(|| panic!("{text}{texts:?}")).1
    }

    fn press<R>(
        &mut self,
        (text, times): (&str, usize),
        mut show: impl FnMut(&mut Ui, &Theme) -> Option<R>,
    ) -> Option<R> {
        let pos = self.place(text, &mut show);
        self.click(pos, times, show)
    }

    fn texts<R>(&mut self, mut show: impl FnMut(&mut Ui, &Theme) -> R) -> Vec<String> {
        self.frame(Vec::new(), &mut show);
        let (_, texts) = self.painted(Vec::new(), &mut show);
        texts.into_iter().map(|(text, _)| text).collect()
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

fn lineage(snapshot: &WorkspaceSnapshot, scope: &LineageScope) -> Lineage {
    let filter = ViewFilter::everything();
    let graph = Graph::new(snapshot, scope, filter, Layers::default());
    let openness = Openness {
        chosen: &Default::default(),
        focus: filter.focus,
        traced: None,
        search: "",
    };
    Lineage::new(graph, &openness)
}

fn titles(lineage: &Lineage, tier: Tier) -> Vec<&str> {
    let mut nodes: Vec<_> = lineage
        .nodes
        .iter()
        .filter(|node| node.tier == tier)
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
    let shown = lineage(&snapshot, &LineageScope::Workspace);
    assert_eq!(shown, lineage(&snapshot, &LineageScope::Workspace));
    assert_eq!(shown.nodes.len(), 8);
    for (index, node) in shown.nodes.iter().enumerate() {
        assert!(shown.bounds().contains_rect(node.rect));
        assert_eq!(shown.hit(node.rect.center()), Some(index));
        for other in &shown.nodes[index + 1..] {
            assert!(!node.rect.intersects(other.rect));
        }
    }
    let gap = shown.nodes[0].rect.right_center() + Vec2::new(20.0, 0.0);
    assert_eq!(shown.hit(gap), None);
}

#[test]
fn lineage_scope_follows_nested_bundles_and_real_dependencies() {
    let snapshot = snapshot();
    let scope = LineageScope::Bundle(BundleId::canonical(&module(), "Outer"));
    let shown = lineage(&snapshot, &scope);
    let mut principles = titles(&shown, Tier::Principles);
    principles.sort_unstable();
    assert_eq!(principles, ["First", "Second"]);

    let second = PrincipleId::canonical(&module(), "Second");
    let shown = lineage(&snapshot, &LineageScope::Principle(second.clone()));
    assert_eq!(titles(&shown, Tier::Roots), ["Low"]);
    assert_eq!(titles(&shown, Tier::Principles), ["Second"]);
    assert_eq!(titles(&shown, Tier::Downstream).len(), 2);

    let whole = lineage(&snapshot, &LineageScope::Workspace);
    let traced = whole.trace(whole.find(&entity(second)).expect("node"));
    let sibling = whole.find(&entity(PrincipleId::canonical(&module(), "First")));
    assert!(!traced.nodes.contains(&sibling.expect("node")));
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
