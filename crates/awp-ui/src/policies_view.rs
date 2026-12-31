use crate::delivery_why::status_color;
use crate::facts::{Link, chips, fact, links, row};
use crate::icons::IconKind;
use crate::lookup::Lookup;
use crate::page_views::first_line;
use crate::remote::scope_badge;
use crate::studio_parts::{columns_row, hinted_badge};
use crate::theme::Theme;
use crate::view_filter::{Index, ViewFilter};
use crate::widgets::{badge, card, empty_state, meta, pill_button, section_header};
use crate::{UiEvent, labels, tr_relations, tr_studio};
use awp_core::{
    AnyEntityId, FileId, PolicyEnforcement, PolicyId, PolicyOutcome, PolicyProjection, PolicyRule,
    Scope, SymbolKind, WorkspaceSnapshot, is_review_overdue,
};
use egui::{Color32, Label, RichText, Ui};

const WIDE: f32 = 720.0;
const WEIGHTS: [f32; 6] = [3.4, 1.1, 1.1, 1.7, 1.7, 1.2];

pub(crate) fn enforcement(
    value: PolicyEnforcement,
    theme: &Theme,
) -> (&'static str, Color32, &'static str) {
    match value {
        PolicyEnforcement::Required => (
            tr_studio!(enforce_required),
            theme.danger,
            tr_studio!(enforce_required_hint),
        ),
        PolicyEnforcement::Advisory => (
            tr_studio!(enforce_advisory),
            theme.accent2,
            tr_studio!(enforce_advisory_hint),
        ),
        PolicyEnforcement::Ratchet => (
            tr_studio!(enforce_ratchet),
            theme.warn,
            tr_studio!(enforce_ratchet_hint),
        ),
    }
}

pub fn policy_links(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    ids: &[PolicyId],
    theme: &Theme,
) -> Option<UiEvent> {
    let index = Index::new(snapshot);
    let items = ids.iter().map(|id| {
        let mut link = Link::symbol(&index, &AnyEntityId::from(id.clone())).tinted(theme.accent2);
        if let Some(policy) = snapshot.policy(id) {
            link.label.clone_from(&policy.title);
            let checker = [tr_studio!(policy_checker), &policy.native_checker].join(": ");
            link.hint = checker;
        }
        link
    });
    links(ui, tr_relations!(policies), items.collect(), theme)
}

pub fn policy_overview(
    ui: &mut Ui,
    (snapshot, today): (&WorkspaceSnapshot, &str),
    filter: ViewFilter<'_>,
    theme: &Theme,
) -> Option<UiEvent> {
    let kept = |item: &&PolicyProjection| filter.holds(item.id.as_str(), &item.scope);
    let policies: Vec<_> = snapshot.policies.iter().filter(kept).collect();
    if policies.is_empty() {
        let (title, hint) = (tr_studio!(policy_none), tr_studio!(policy_none_hint));
        empty_state(ui, IconKind::Guard, title, hint, theme);
        return None;
    }
    let mut event = None;
    let mut lookup = Lookup::new(snapshot, Scope::Global);
    for policy in policies {
        lookup.scope.clone_from(&policy.scope);
        event = checked_card(ui, today, policy, &lookup, theme).or(event);
    }
    event
}

pub fn policy_card(
    ui: &mut Ui,
    (snapshot, today): (&WorkspaceSnapshot, &str),
    id: &PolicyId,
    theme: &Theme,
) -> Option<UiEvent> {
    let policy = snapshot.policy(id)?;
    let lookup = Lookup::new(snapshot, policy.scope.clone());
    checked_card(ui, today, policy, &lookup, theme)
}

fn checked_card(
    ui: &mut Ui,
    today: &str,
    policy: &PolicyProjection,
    lookup: &Lookup<'_>,
    theme: &Theme,
) -> Option<UiEvent> {
    let snapshot = lookup.snapshot;
    card(ui, theme, |ui| {
        ui.set_width(ui.available_width());
        section_header(ui, IconKind::Guard, &policy.title, None, theme);
        let mut event = ui
            .horizontal_wrapped(|ui| {
                let checker = (policy.native_checker.as_str(), theme.ok);
                hinted_badge(ui, checker, tr_studio!(policy_checker_hint), theme);
                scope_badge(ui, &policy.scope, snapshot, theme)
            })
            .inner;
        fact(
            ui,
            tr_studio!(policy_checker),
            &policy.native_checker,
            theme,
        );
        let shared = policy.shared_in_loadouts.iter().cloned();
        let shared = shared.map(|id| Link::symbol(&lookup.index, &AnyEntityId::from(id)));
        let shared: Vec<_> = shared.collect();
        if shared.is_empty() {
            let text = tr_studio!(policy_not_shared);
            fact(ui, tr_studio!(policy_shared), text, theme);
        }
        event = links(ui, tr_studio!(policy_shared), shared, theme).or(event);
        event = files(ui, snapshot, policy, theme).or(event);
        ui.add_space(6.0);
        let count = Some(policy.rules.len());
        section_header(ui, IconKind::Gate, tr_studio!(policy_rules), count, theme);
        event = rules(ui, policy, lookup, today, theme).or(event);
        ui.add_space(6.0);
        let count = Some(policy.test_cases.len());
        section_header(
            ui,
            IconKind::Document,
            tr_studio!(policy_cases),
            count,
            theme,
        );
        ui.label(meta(tr_studio!(policy_cases_note), theme));
        cases(ui, policy, theme);
        event
    })
}

fn files(
    ui: &mut Ui,
    snapshot: &WorkspaceSnapshot,
    policy: &PolicyProjection,
    theme: &Theme,
) -> Option<UiEvent> {
    let mut event = None;
    let id = AnyEntityId::from(policy.id.clone());
    let definition = snapshot.symbol(&id).and_then(|item| item.span.clone());
    let definition = definition.map(UiEvent::Reveal);
    let rules_file = open_file(snapshot, &policy.rules_file);
    let tests_file = policy.tests_file.as_ref();
    let tests_file = tests_file.and_then(|file| open_file(snapshot, file));
    row(ui, tr_studio!(policy_files), theme, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (label, path, opens) in [
                (
                    tr_studio!(policy_definition),
                    Some(&policy.file),
                    definition,
                ),
                (
                    tr_studio!(policy_rules_file),
                    Some(&policy.rules_file),
                    rules_file,
                ),
                (
                    tr_studio!(policy_tests_file),
                    policy.tests_file.as_ref(),
                    tests_file,
                ),
            ] {
                let Some((path, opens)) = path.zip(opens) else {
                    continue;
                };
                let button = pill_button(ui, Some(IconKind::Code), label, false, theme);
                if button.on_hover_text(path.as_str()).clicked() {
                    event = Some(opens);
                }
            }
        });
    });
    event
}

fn open_file(snapshot: &WorkspaceSnapshot, file: &FileId) -> Option<UiEvent> {
    snapshot.file(file)?;
    Some(UiEvent::OpenSource {
        id: String::new(),
        span: first_line(file),
    })
}

fn text(ui: &mut Ui, text: &str, color: Color32) {
    let text = RichText::new(text).size(12.5).color(color);
    ui.add(Label::new(text).wrap());
}

fn rules(
    ui: &mut Ui,
    policy: &PolicyProjection,
    lookup: &Lookup<'_>,
    today: &str,
    theme: &Theme,
) -> Option<UiEvent> {
    let mut event = None;
    let width = ui.available_width();
    if width < WIDE {
        for rule in &policy.rules {
            ui.separator();
            for place in 0..WEIGHTS.len() {
                event = rule_part(ui, (rule, place), lookup, today, theme).or(event);
            }
        }
        return event;
    }
    let whole: f32 = WEIGHTS.iter().sum();
    let widths = WEIGHTS.map(|weight| weight * width / whole);
    let titles = [
        tr_studio!(rule_name),
        tr_studio!(rule_enforcement),
        tr_studio!(rule_approval),
        tr_studio!(rule_paths),
        tr_studio!(rule_tenets),
        tr_relations!(review_by),
    ];
    columns_row(ui, &widths, |ui, place| {
        ui.label(meta(titles[place], theme));
    });
    for rule in &policy.rules {
        ui.separator();
        ui.push_id(&rule.id, |ui| {
            columns_row(ui, &widths, |ui, place| {
                let chosen = rule_part(ui, (rule, place), lookup, today, theme);
                event = chosen.or(event.take());
            });
        });
    }
    event
}

fn rule_part(
    ui: &mut Ui,
    (rule, place): (&PolicyRule, usize),
    lookup: &Lookup<'_>,
    today: &str,
    theme: &Theme,
) -> Option<UiEvent> {
    match place {
        0 => {
            let id = RichText::new(&rule.id).monospace().size(12.0);
            ui.add(Label::new(id.color(theme.text)).wrap());
            text(ui, &rule.description, theme.text_dim);
        }
        1 => {
            let (label, color, hint) = enforcement(rule.enforcement, theme);
            hinted_badge(ui, (label, color), hint, theme);
        }
        2 => {
            let color = status_color(rule.status, theme);
            let label = labels::tenet_status(rule.status);
            hinted_badge(ui, (label, color), tr_studio!(approval_hint), theme);
        }
        3 => {
            if rule.scope_paths.is_empty() {
                text(ui, tr_studio!(rule_everywhere), theme.text_dim);
            }
            for path in &rule.scope_paths {
                let path = RichText::new(path).monospace().size(11.5);
                ui.add(Label::new(path.color(theme.text)).wrap());
            }
        }
        4 => return tenets(ui, rule, lookup, theme),
        _ => {
            let Some(date) = &rule.review_by else {
                text(ui, "·", theme.text_faint);
                return None;
            };
            let is_overdue = is_review_overdue(date, today);
            let color = if is_overdue { theme.warn } else { theme.text };
            text(ui, date, color);
            if is_overdue {
                badge(ui, tr_relations!(review_overdue), theme.warn, theme);
            }
        }
    }
    None
}

fn tenets(ui: &mut Ui, rule: &PolicyRule, lookup: &Lookup<'_>, theme: &Theme) -> Option<UiEvent> {
    let kinds = [
        SymbolKind::Principle,
        SymbolKind::Premise,
        SymbolKind::Vision,
    ];
    let find = |name: &str| kinds.iter().find_map(|kind| lookup.named(*kind, name));
    let mut event = None;
    ui.horizontal_wrapped(|ui| {
        for name in &rule.tenets {
            match find(name) {
                Some(link) => event = chips(ui, vec![link], theme).or(event.take()),
                None => badge(ui, name, theme.neutral, theme),
            }
        }
    });
    event
}

fn cases(ui: &mut Ui, policy: &PolicyProjection, theme: &Theme) {
    if policy.test_cases.is_empty() {
        ui.label(meta(tr_studio!(policy_no_cases), theme));
    }
    for case in &policy.test_cases {
        ui.horizontal_wrapped(|ui| {
            let outcome = match case.expected_outcome {
                PolicyOutcome::Pass => tr_studio!(outcome_pass),
                PolicyOutcome::Violation => tr_studio!(outcome_violation),
            };
            let outcome = (outcome, theme.neutral);
            hinted_badge(ui, outcome, tr_studio!(outcome_hint), theme);
            text(ui, &case.name, theme.text);
            ui.label(meta(&case.rule_id, theme).monospace());
        });
    }
}
