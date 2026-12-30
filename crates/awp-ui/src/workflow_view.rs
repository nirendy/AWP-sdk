use crate::chart::{Chart, Dot, Line, Press, chart, layers};
use crate::facts::{Link, chips, fact, lazily, links, masonry, names, row};
use crate::icons::IconKind;
use crate::markdown::markdown_preview;
use crate::remote::{scope_badge, scope_color};
use crate::theme::Theme;
use crate::view_filter::{Index, ViewFilter};
use crate::widgets::{badge, card, empty_state, meta, pill_button, search_field, section_header};
use crate::workflow_rail::rail_row;
use crate::workflow_text::{Format, body, excerpt, format_of, mention_links, mentions, section};
use crate::{UiEvent, labels, tr, tr_remote, tr_views};
use awp_core::{
    AnyEntityId, DocumentKind, RouteAction, RuleDocument, Scope, Workflow, WorkflowId,
    WorkflowStep, WorkspaceSnapshot,
};
use egui::{Color32, RichText, Ui};
use std::collections::{BTreeMap, HashMap, HashSet};

const CARD_WIDTH: f32 = 340.0;
const CHART_HEIGHT: f32 = 420.0;
const TRIGGERS_SHOWN: usize = 4;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkflowState {
    pub is_rendered: bool,
    pub stage: Option<String>,
    pub search: String,
}

struct Edge<'a> {
    from: usize,
    to: usize,
    kind: &'a str,
    label: Option<&'a str>,
}

fn steps(workflow: &Workflow) -> Vec<&WorkflowStep> {
    let mut steps: Vec<_> = workflow.steps.iter().collect();
    steps.sort_by_key(|step| step.order);
    steps
}

fn edges<'a>(workflow: &'a Workflow, steps: &[&'a WorkflowStep]) -> Vec<Edge<'a>> {
    let places: HashMap<_, _> = steps
        .iter()
        .enumerate()
        .map(|(place, step)| (step.symbol.as_str(), place))
        .collect();
    let link = |from: &str, to: &str, kind, label| {
        Some(Edge {
            from: *places.get(from)?,
            to: *places.get(to)?,
            kind,
            label,
        })
    };
    if !workflow.edges.is_empty() {
        let edges = workflow.edges.iter();
        return edges
            .filter_map(|edge| link(&edge.from, &edge.to, &edge.kind, edge.label.as_deref()))
            .collect();
    }
    let mut found = Vec::new();
    for (place, step) in steps.iter().enumerate() {
        let next = step.next.iter();
        found.extend(next.filter_map(|next| link(&step.symbol, next, "", None)));
        if step.next.is_empty() && place + 1 < steps.len() {
            found.push(Edge {
                from: place,
                to: place + 1,
                kind: "",
                label: None,
            });
        }
    }
    found
}

fn edge_color(kind: &str, theme: &Theme) -> Color32 {
    match kind {
        "optional" => theme.text_dim,
        "branch" => theme.accent2,
        "loop-back" | "retry" => theme.warn,
        _ => theme.accent,
    }
}

fn is_plain(kind: &str) -> bool {
    matches!(kind, "" | "next" | "default" | "sequence")
}

impl Edge<'_> {
    fn text(&self) -> String {
        let kind = Some(self.kind).filter(|kind| !is_plain(kind));
        let parts: Vec<_> = kind.into_iter().chain(self.label).collect();
        parts.join(" · ")
    }
}

fn stage_chart(steps: &[&WorkflowStep], edges: &[Edge<'_>], theme: &Theme) -> Chart {
    let forward: Vec<_> = edges
        .iter()
        .filter(|edge| !matches!(edge.kind, "loop-back" | "retry"))
        .map(|edge| (edge.from, edge.to))
        .collect();
    let columns = layers(steps.len(), &forward);
    let dots = steps.iter().zip(columns).map(|(step, column)| Dot {
        title: step.title.clone(),
        detail: step.skill_ref.clone().unwrap_or_default(),
        icon: match step.skill {
            Some(_) => IconKind::Skill,
            None if step.overlay.is_some() => IconKind::Overlay,
            None => IconKind::Workflow,
        },
        color: match (step.entry, step.manual_gate) {
            (_, true) => theme.warn,
            (true, _) => theme.ok,
            _ => theme.accent,
        },
        group: 0,
        column,
        mark: if step.manual_gate {
            Some((tr!(manual_gate), theme.warn))
        } else {
            step.entry.then_some((tr_views!(entry), theme.ok))
        },
    });
    let lines = edges.iter().map(|edge| Line {
        from: edge.from,
        to: edge.to,
        color: edge_color(edge.kind, theme),
        is_dashed: matches!(edge.kind, "optional" | "loop-back" | "retry"),
        label: edge.text(),
    });
    Chart {
        dots: dots.collect(),
        lines: lines.collect(),
        column_gap: 112.0,
    }
}

fn is_branched(edges: &[Edge<'_>]) -> bool {
    edges
        .iter()
        .any(|edge| !is_plain(edge.kind) || edge.to != edge.from + 1)
}

fn format_badge(ui: &mut Ui, workflow: &Workflow, theme: &Theme) {
    let (text, color) = match format_of(workflow) {
        Format::Awp => (tr_views!(format_awp), theme.accent),
        Format::Markdown => (tr_views!(format_markdown), theme.accent2),
        Format::Stages => (tr_views!(document_graph), theme.ok),
    };
    badge(ui, text, color, theme);
}

fn heading(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    index: &Index<'_>,
    (workflow, state): (&Workflow, &mut WorkflowState),
    theme: &Theme,
) -> Option<UiEvent> {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 26.0;
        let mut event = None;
        ui.horizontal_wrapped(|ui| {
            section_header(ui, IconKind::Workflow, &workflow.title, None, theme);
            format_badge(ui, workflow, theme);
            let id = AnyEntityId::from(workflow.id.clone());
            scope_badge(ui, &index.scope(&id, &workflow.span.file), snapshot, theme);
            let label = tr_remote!(open_source);
            if pill_button(ui, Some(IconKind::Code), label, false, theme).clicked() {
                event = Some(UiEvent::Reveal(workflow.span.clone()));
            }
            if format_of(workflow) == Format::Markdown {
                let label = tr_views!(rendered);
                let icon = Some(IconKind::Document);
                if pill_button(ui, icon, label, state.is_rendered, theme).clicked() {
                    state.is_rendered = !state.is_rendered;
                }
            }
        });
        let goal = workflow.goal.as_deref().unwrap_or_default();
        fact(ui, tr!(field_goal), goal, theme);
        names(ui, tr_views!(triggers), &workflow.triggers, theme);
        let loadout = workflow.loadout.iter().cloned().map(AnyEntityId::from);
        let loadout = loadout.map(|id| Link::symbol(index, &id)).collect();
        event = links(ui, tr!(kind_loadout), loadout, theme).or(event);
        let premises = workflow.premises.iter().cloned().map(AnyEntityId::from);
        let principles = workflow.principles.iter().cloned().map(AnyEntityId::from);
        let tenets = premises.chain(principles);
        let tenets = tenets.map(|id| Link::symbol(index, &id)).collect();
        links(ui, tr!(tenets), tenets, theme).or(event)
    })
}

pub fn workflow_view(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    id: &WorkflowId,
    state: &mut WorkflowState,
    theme: &Theme,
) -> Option<UiEvent> {
    let Some(workflow) = snapshot.workflow(id) else {
        let (title, hint) = (tr!(missing_scope), tr!(missing_scope_hint));
        empty_state(ui, IconKind::Workflow, title, hint, theme);
        return None;
    };
    let index = Index::new(snapshot);
    let mut event = heading(ui, snapshot, &index, (workflow, state), theme);
    if state.is_rendered
        && format_of(workflow) == Format::Markdown
        && let Some(file) = snapshot.file(&workflow.span.file)
    {
        card(ui, theme, |ui| {
            ui.set_width(ui.available_width());
            markdown_preview(ui, body(&file.content), theme);
        });
        return event;
    }
    if workflow.steps.is_empty() {
        let (title, hint) = (tr!(no_steps), tr!(no_steps_hint));
        empty_state(ui, IconKind::Workflow, title, hint, theme);
        return event;
    }
    let steps = steps(workflow);
    let edges = edges(workflow, &steps);
    let stage = state.stage.as_deref();
    let selected = stage.and_then(|name| steps.iter().position(|step| step.symbol == name));
    if is_branched(&edges) || format_of(workflow) == Format::Stages {
        let stages = stage_chart(&steps, &edges, theme);
        let salt = (workflow.id.as_str(), tr_views!(document_graph));
        match chart(ui, salt, &stages, (selected, CHART_HEIGHT), theme) {
            Some(Press::Once(dot)) => state.stage = Some(steps[dot].symbol.clone()),
            Some(Press::Twice(dot)) => event = Some(UiEvent::Reveal(steps[dot].span.clone())),
            Some(Press::Empty) => state.stage = None,
            None => {}
        }
        ui.label(meta(tr_views!(graph_hint), theme));
    }
    let count = Some(steps.len());
    section_header(ui, IconKind::Workflow, tr!(steps), count, theme);
    for (place, step) in steps.iter().enumerate() {
        if selected.is_some_and(|selected| selected != place) {
            continue;
        }
        let color = match (step.manual_gate, step.entry) {
            (true, _) => theme.warn,
            (_, true) => theme.ok,
            _ => theme.accent,
        };
        let is_last = selected.is_some() || place + 1 == steps.len();
        let mut chosen = None;
        let response = rail_row(ui, step.order, color, is_last, theme, |ui| {
            let leaving = edges.iter().filter(|edge| edge.from == place);
            let step = (*step, section(snapshot, workflow, step));
            let leave = |ui: &mut Ui| {
                for edge in leaving {
                    if is_plain(edge.kind) && edge.label.is_none() && edge.to == place + 1 {
                        continue;
                    }
                    let to = steps[edge.to].title.as_str();
                    let next = format!(tr!(next_steps_fmt), steps = to);
                    let text = [edge.text(), next];
                    let text: Vec<_> = text.into_iter().filter(|text| !text.is_empty()).collect();
                    let color = edge_color(edge.kind, theme);
                    badge(ui, &text.join(" · "), color, theme);
                }
            };
            chosen = step_body(ui, (snapshot, &index), step, leave, theme);
        });
        if response.clicked() {
            event = Some(UiEvent::Reveal(step.span.clone()));
        }
        event = chosen.or(event);
    }
    event
}

fn step_body(
    ui: &mut Ui,
    (snapshot, index): (&WorkspaceSnapshot, &Index<'_>),
    (step, section): (&WorkflowStep, &str),
    leave: impl FnOnce(&mut Ui),
    theme: &Theme,
) -> Option<UiEvent> {
    ui.spacing_mut().interact_size.y = 26.0;
    ui.horizontal_wrapped(|ui| {
        let title = RichText::new(&step.title).size(13.0).strong();
        ui.label(title.color(theme.text));
        if step.entry {
            badge(ui, tr_views!(entry), theme.ok, theme);
        }
        if step.manual_gate {
            badge(ui, tr!(manual_gate), theme.warn, theme);
        }
        for trigger in &step.triggers {
            badge(ui, trigger, theme.neutral, theme);
        }
    });
    let excerpt = excerpt(section);
    if !excerpt.is_empty() {
        ui.label(RichText::new(excerpt).color(theme.text_dim));
    }
    let mut event = None;
    ui.horizontal_wrapped(|ui| {
        if let Some(target) = step.invocation() {
            let action = labels::route_action(RouteAction::Invoke);
            badge(ui, action, theme.accent, theme);
            let link = Link::symbol(index, &target);
            event = chips(ui, vec![link.tinted(theme.accent)], theme);
        } else if let Some(name) = &step.skill_ref {
            let text = format!(tr_remote!(not_found_fmt), name = name);
            badge(ui, &text, theme.warn, theme);
        }
        if let Some(loadout) = &step.loadout {
            let link = Link::symbol(index, &loadout.clone().into());
            event = chips(ui, vec![link.tinted(theme.warn)], theme).or(event.take());
        }
        let found = mentions(snapshot, &step.span.file, section);
        let links = mention_links(snapshot, index, found);
        event = chips(ui, links, theme).or(event.take());
        leave(ui);
    });
    event
}

fn overview_card(
    ui: &mut Ui,
    index: &Index<'_>,
    workflow: &Workflow,
    theme: &Theme,
) -> Option<UiEvent> {
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().interact_size.y = 24.0;
        let mut event = None;
        ui.horizontal_wrapped(|ui| {
            let id = AnyEntityId::from(workflow.id.clone());
            let icon = Some(IconKind::Workflow);
            if pill_button(ui, icon, &workflow.title, false, theme).clicked() {
                event = Some(UiEvent::Select(id));
            }
            format_badge(ui, workflow, theme);
            let count = format!(tr_views!(steps_fmt), count = workflow.steps.len());
            ui.label(meta(count, theme));
        });
        if let Some(goal) = &workflow.goal {
            ui.label(RichText::new(goal).color(theme.text));
        }
        let steps = steps(workflow);
        let titles: Vec<_> = steps.iter().map(|step| step.title.as_str()).collect();
        ui.label(meta(titles.join(" › "), theme));
        ui.horizontal_wrapped(|ui| {
            for trigger in workflow.triggers.iter().take(TRIGGERS_SHOWN) {
                badge(ui, trigger, theme.neutral, theme);
            }
            if let Some(loadout) = &workflow.loadout {
                let link = Link::symbol(index, &loadout.clone().into());
                event = chips(ui, vec![link.tinted(theme.warn)], theme).or(event.take());
            }
        });
        event
    })
}

pub fn workflow_overview(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: ViewFilter<'_>,
    state: &mut WorkflowState,
    theme: &Theme,
) -> Option<UiEvent> {
    let index = Index::new(snapshot);
    ui.horizontal(|ui| {
        let hint = tr_views!(search_workflows);
        search_field(ui, &mut state.search, hint, 220.0, theme);
    });
    let search = state.search.trim().to_lowercase();
    type Members<'a> = (Vec<&'a Workflow>, Vec<&'a RuleDocument>);
    let mut groups: BTreeMap<Scope, Members<'_>> = BTreeMap::new();
    let covered: HashSet<_> = snapshot.workflows.iter().map(|w| &w.span.file).collect();
    for workflow in &snapshot.workflows {
        let scope = index.scope(&workflow.id.clone().into(), &workflow.span.file);
        let steps = workflow.steps.iter().map(|step| &step.title);
        let mut texts = steps.chain([&workflow.title]).chain(&workflow.triggers);
        if (filter.keep)(&scope) && texts.any(|text| text.to_lowercase().contains(&search)) {
            groups.entry(scope).or_default().0.push(workflow);
        }
    }
    for document in &snapshot.documents {
        let is_listed = document.kind == DocumentKind::WorkflowDoc
            && !covered.contains(&document.id)
            && (filter.keep)(&document.scope)
            && document.title.to_lowercase().contains(&search);
        if is_listed {
            let group = groups.entry(document.scope.clone()).or_default();
            group.1.push(document);
        }
    }
    if groups.is_empty() {
        let (title, hint) = (tr!(no_items), tr!(no_items_hint));
        empty_state(ui, IconKind::Workflow, title, hint, theme);
    }
    let mut event = None;
    for (scope, (workflows, documents)) in groups {
        ui.add_space(6.0);
        let title = labels::scope(&scope, Some(snapshot));
        let count = Some(workflows.len() + documents.len());
        section_header(ui, IconKind::Workflow, &title, count, theme);
        let chosen = masonry(ui, (workflows.len(), CARD_WIDTH), |ui, place| {
            let workflow = workflows[place];
            lazily(ui, workflow.id.as_str(), |ui| {
                overview_card(ui, &index, workflow, theme)
            })
        });
        event = chosen.or(event);
        if !documents.is_empty() {
            let color = scope_color(&scope, theme);
            let links = documents.iter().map(|item| {
                let link = Link::document(snapshot, &item.id);
                link.tinted(color)
            });
            let links = links.collect();
            row(ui, tr_views!(plain_guides), theme, |ui| {
                let shown = ui.horizontal_wrapped(|ui| chips(ui, links, theme));
                event = shown.inner.or(event.take());
            });
        }
    }
    event
}
