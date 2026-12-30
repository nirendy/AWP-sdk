use crate::facts::{Link, chips, lazily, masonry, row};
use crate::grouping::{Fold, MANY_ITEMS, fold_all};
use crate::icons::IconKind;
use crate::page_views::document_header;
use crate::record::Node;
use crate::remote::scope_color;
use crate::theme::Theme;
use crate::view_filter::{Index, ViewFilter};
use crate::widgets::{badge, card, empty_state, meta, pill_button, search_field, section_header};
use crate::workflow_choice::is_short;
use crate::workflow_text::{Format, format_of};
use crate::workflow_view::{WorkflowState, format_badge, steps};
use crate::{UiEvent, labels, tr, tr_views};
use awp_core::{
    AnyEntityId, DocumentKind, FileId, RuleDocument, Scope, Workflow, WorkspaceSnapshot,
};
use egui::{RichText, Ui};
use std::collections::{BTreeMap, HashMap, HashSet};

const CARD_WIDTH: f32 = 340.0;
const TITLES_SHOWN: usize = 4;
const TRIGGERS_SHOWN: usize = 4;
const STEPS_SHOWN: usize = 8;

pub(crate) fn overview_card(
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
            let count = workflow.steps.len();
            let count = match workflow.kind.as_deref() {
                Some("choose") => format!(tr_views!(choices_fmt), count = count),
                _ => format!(tr_views!(steps_fmt), count = count),
            };
            ui.label(meta(count, theme));
        });
        if let Some(goal) = &workflow.goal {
            ui.label(RichText::new(goal).color(theme.text));
        }
        let steps = steps(workflow);
        let titles = steps.iter().take(STEPS_SHOWN);
        let titles: Vec<_> = titles.map(|step| step.title.as_str()).collect();
        let joint = match workflow.kind.as_deref() {
            Some("choose") => " · ",
            _ => " › ",
        };
        ui.label(meta(titles.join(joint), theme));
        ui.horizontal_wrapped(|ui| {
            let triggers = workflow.triggers.iter().filter(|text| is_short(text));
            let triggers = triggers.filter(|text| workflow.goal.as_ref() != Some(*text));
            for trigger in triggers.take(TRIGGERS_SHOWN) {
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

type Shelf<'a> = (Vec<&'a Workflow>, Vec<&'a RuleDocument>);

fn holds(workflow: &Workflow, search: &str) -> bool {
    let steps = workflow.steps.iter().map(|step| &step.title);
    let about = [&workflow.title, &workflow.symbol].into_iter();
    let about = about.chain(&workflow.goal).chain(&workflow.group);
    let mut texts = steps.chain(about).chain(&workflow.triggers);
    texts.any(|text| text.to_lowercase().contains(search))
}

fn shelves<'a>(
    snapshot: &'a WorkspaceSnapshot,
    index: &Index<'_>,
    filter: ViewFilter<'_>,
    search: &str,
) -> BTreeMap<(Scope, String), Shelf<'a>> {
    let mut shelves: BTreeMap<_, Shelf<'a>> = BTreeMap::new();
    let covered: HashSet<_> = snapshot.workflows.iter().map(|w| &w.span.file).collect();
    for workflow in &snapshot.workflows {
        let scope = index.scope(&workflow.id.clone().into(), &workflow.span.file);
        if filter.holds(workflow.id.as_str(), &scope) && holds(workflow, search) {
            let group = match format_of(workflow) {
                Format::Yaml => workflow.group.clone().unwrap_or_default(),
                _ => String::new(),
            };
            shelves.entry((scope, group)).or_default().0.push(workflow);
        }
    }
    for document in &snapshot.documents {
        let is_listed = document.kind == DocumentKind::WorkflowDoc
            && !covered.contains(&document.id)
            && filter.holds(document.id.as_str(), &document.scope)
            && document.title.to_lowercase().contains(search);
        if is_listed {
            let key = (document.scope.clone(), String::new());
            shelves.entry(key).or_default().1.push(document);
        }
    }
    shelves
}

pub fn workflow_overview(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    filter: ViewFilter<'_>,
    state: &mut WorkflowState,
    theme: &Theme,
) -> Option<UiEvent> {
    let index = Index::new(snapshot);
    let search = state.search.trim().to_lowercase();
    let shelves = shelves(snapshot, &index, filter, &search);
    let titled: Vec<_> = shelves
        .iter()
        .map(|((scope, group), shelf)| {
            let name = labels::scope(scope, Some(snapshot));
            let title = match group.as_str() {
                "" => name,
                group => [group, &name].join(" · "),
            };
            (title, scope, shelf)
        })
        .collect();
    let is_searching = !search.is_empty();
    ui.horizontal_wrapped(|ui| {
        let hint = tr_views!(search_workflows);
        search_field(ui, &mut state.search, hint, 220.0, theme);
        let keys = titled.iter().map(|(title, ..)| title.as_str());
        fold_all(ui, keys, (&mut state.collapsed_groups, is_searching), theme);
    });
    if titled.is_empty() {
        let (title, hint) = (tr!(no_items), tr!(no_items_hint));
        empty_state(ui, IconKind::Workflow, title, hint, theme);
    }
    let total: usize = titled.iter().map(|(_, _, shelf)| shelf.0.len()).sum();
    let mut event = None;
    for (title, scope, (workflows, documents)) in &titled {
        let fold = Fold {
            key: title,
            title,
            hint: "",
            count: workflows.len() + documents.len(),
            is_open: total <= MANY_ITEMS,
            is_searching,
        };
        let folds = &mut state.collapsed_groups;
        let is_closed = !fold.is_open(folds);
        let (is_open, _) = fold.show(ui, folds, theme, |ui| {
            if is_closed {
                let names = workflows.iter().take(TITLES_SHOWN);
                let names: Vec<_> = names.map(|item| item.title.as_str()).collect();
                ui.label(meta(names.join(" · "), theme));
            }
            None
        });
        if !is_open {
            continue;
        }
        let chosen = masonry(ui, (workflows.len(), CARD_WIDTH), |ui, place| {
            let workflow = workflows[place];
            lazily(ui, workflow.id.as_str(), |ui| {
                overview_card(ui, &index, workflow, theme)
            })
        });
        event = chosen.or(event);
        if !documents.is_empty() {
            let color = scope_color(scope, theme);
            let links = documents
                .iter()
                .map(|item| Link::document(snapshot, &item.id).tinted(color));
            let links = links.collect();
            row(ui, tr_views!(plain_guides), theme, |ui| {
                let shown = ui.horizontal_wrapped(|ui| chips(ui, links, theme));
                event = shown.inner.or(event.take());
            });
        }
    }
    event
}

pub fn workflow_catalog(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    file: &FileId,
    theme: &Theme,
) -> Option<UiEvent> {
    let document = snapshot.document(file)?;
    let index = Index::new(snapshot);
    let mut event = document_header(ui, document, snapshot, theme);
    let mut groups: BTreeMap<&str, Vec<&Workflow>> = BTreeMap::new();
    for workflow in &snapshot.workflows {
        if workflow.span.file == *file {
            let group = workflow.group.as_deref().unwrap_or_default();
            groups.entry(group).or_default().push(workflow);
        }
    }
    let count: usize = groups.values().map(Vec::len).sum();
    let title = tr_views!(workflow_catalog);
    section_header(ui, IconKind::Workflow, title, Some(count), theme);
    for (group, workflows) in groups {
        if !group.is_empty() {
            ui.horizontal(|ui| badge(ui, group, theme.accent2, theme));
        }
        let chosen = masonry(ui, (workflows.len(), CARD_WIDTH), |ui, place| {
            let workflow = workflows[place];
            lazily(ui, workflow.id.as_str(), |ui| {
                overview_card(ui, &index, workflow, theme)
            })
        });
        event = chosen.or(event);
    }
    event
}

pub(crate) fn is_exclusions(file: &FileId) -> bool {
    file.as_str().rsplit('/').next() == Some("not-workflows.yaml")
}

pub(crate) fn exclusions(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    (list, listed): (&RuleDocument, &Node),
    theme: &Theme,
) -> Option<UiEvent> {
    let paths = listed.texts();
    let mut documents: HashMap<&str, Vec<&RuleDocument>> = HashMap::new();
    for item in &snapshot.documents {
        documents.entry(&item.relative_path).or_default().push(item);
    }
    let root = list.id.as_str().strip_suffix(&list.relative_path);
    let find = |path: &str| {
        let found = documents.get(path)?;
        let is_own = |item: &&RuleDocument| item.id.as_str().strip_suffix(path) == root;
        let own = found.iter().copied().find(is_own);
        own.or(match found[..] {
            [only] => Some(only),
            _ => None,
        })
    };
    let mut folders: BTreeMap<&str, Vec<(&str, Option<&RuleDocument>)>> = BTreeMap::new();
    for path in &paths {
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let found = find(path);
        folders.entry(folder).or_default().push((path, found));
    }
    let title = tr_views!(exclusions);
    section_header(ui, IconKind::Filter, title, Some(paths.len()), theme);
    ui.label(meta(tr_views!(exclusions_hint), theme));
    let folders: Vec<_> = folders.into_iter().collect();
    masonry(ui, (folders.len(), CARD_WIDTH), |ui, place| {
        let (folder, files) = &folders[place];
        lazily(ui, folder, |ui| {
            card(ui, theme, |ui| {
                ui.set_width(ui.available_width());
                ui.label(meta(*folder, theme).monospace().color(theme.text));
                let links = files.iter().map(|(path, found)| match found {
                    Some(document) => Link::document(snapshot, &document.id),
                    None => Link {
                        label: (*path).to_owned(),
                        icon: IconKind::Document,
                        color: None,
                        hint: String::new(),
                        event: None,
                    },
                });
                let links = links.collect();
                ui.horizontal_wrapped(|ui| chips(ui, links, theme)).inner
            })
        })
    })
}
