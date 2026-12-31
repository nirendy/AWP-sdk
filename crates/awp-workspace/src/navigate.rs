use awp_core::*;
use std::fmt::Display;

pub fn resolve_symbol<'a>(snapshot: &'a WorkspaceSnapshot, query: &str) -> Vec<&'a SymbolInfo> {
    let qualified = query.rsplit_once('.');
    let slug = kebab_slug(query);
    let tiers: [&dyn Fn(&SymbolInfo) -> bool; 4] = [
        &|info| info.id.as_str() == query,
        &|info| {
            qualified.is_some_and(|(module, symbol)| {
                info.module.as_str() == module && kebab_slug(&info.symbol) == kebab_slug(symbol)
            })
        },
        &|info| info.symbol == query,
        &|info| !slug.is_empty() && kebab_slug(&info.symbol) == slug,
    ];
    tiers
        .iter()
        .map(|matches| {
            snapshot
                .symbols
                .iter()
                .filter(|info| matches(info))
                .collect::<Vec<_>>()
        })
        .find(|found| !found.is_empty())
        .unwrap_or_default()
}

pub fn symbol_at(
    snapshot: &WorkspaceSnapshot,
    file: &FileId,
    line: usize,
    col: usize,
) -> Option<AnyEntityId> {
    occurrence(snapshot, file, line, col).map(|(id, _)| id.clone())
}

pub fn goto_definition(
    snapshot: &WorkspaceSnapshot,
    file: &FileId,
    line: usize,
    col: usize,
) -> Option<Span> {
    let (id, _) = occurrence(snapshot, file, line, col)?;
    snapshot.symbol(id)?.span.clone()
}

pub fn hover(
    snapshot: &WorkspaceSnapshot,
    file: &FileId,
    line: usize,
    col: usize,
) -> Option<HoverInfo> {
    let (id, span) = occurrence(snapshot, file, line, col)?;
    let info = snapshot.symbol(id)?;
    Some(HoverInfo {
        id: id.clone(),
        symbol: info.symbol.clone(),
        kind: info.kind,
        summary: info.summary.clone(),
        details: details(snapshot, id),
        span: span.clone(),
    })
}

pub fn find_references(
    snapshot: &WorkspaceSnapshot,
    id: &AnyEntityId,
    include_declaration: bool,
) -> Vec<Span> {
    let declaration = snapshot.symbol(id).filter(|_| include_declaration);
    let mut spans: Vec<Span> = declaration
        .and_then(|info| info.span.clone())
        .into_iter()
        .collect();
    for reference in snapshot.references_for(id) {
        if !spans.contains(&reference.span) {
            spans.push(reference.span.clone());
        }
    }
    spans
}

fn occurrence<'a>(
    snapshot: &'a WorkspaceSnapshot,
    file: &FileId,
    line: usize,
    col: usize,
) -> Option<(&'a AnyEntityId, &'a Span)> {
    let references = snapshot
        .references
        .iter()
        .map(|reference| (&reference.symbol_id, &reference.span));
    let declarations = snapshot.symbols.iter();
    let declarations = declarations.filter_map(|info| Some((&info.id, info.span.as_ref()?)));
    let nearby: Vec<_> = references
        .chain(declarations)
        .filter(|(_, span)| &span.file == file)
        .collect();
    let covers = |&&(_, span): &&(&AnyEntityId, &Span)| span.contains_line_col(line, col);
    let ends = |&&(_, span): &&(&AnyEntityId, &Span)| (span.end_line, span.end_col) == (line, col);
    nearby
        .iter()
        .find(covers)
        .or_else(|| nearby.iter().find(ends))
        .copied()
}

#[derive(Default)]
struct Details(Vec<(String, String)>);

impl Details {
    fn add(&mut self, key: &str, value: impl Display) {
        self.0.push((key.to_owned(), value.to_string()));
    }

    fn maybe(&mut self, key: &str, value: Option<impl Display>) {
        if let Some(value) = value {
            self.add(key, value);
        }
    }

    fn tag(&mut self, key: &str, value: impl serde::Serialize) {
        if let Ok(serde_json::Value::String(value)) = serde_json::to_value(value) {
            self.add(key, value);
        }
    }

    fn list<T: Display>(&mut self, key: &str, values: &[T]) {
        if !values.is_empty() {
            let values: Vec<_> = values.iter().map(ToString::to_string).collect();
            self.add(key, values.join(", "));
        }
    }
}

fn details(snapshot: &WorkspaceSnapshot, id: &AnyEntityId) -> Vec<(String, String)> {
    let mut out = Details::default();
    describe(snapshot, id, &mut out);
    out.0
}

fn describe(snapshot: &WorkspaceSnapshot, id: &AnyEntityId, out: &mut Details) -> Option<()> {
    out.add("id", id);
    match id {
        AnyEntityId::Module(_) | AnyEntityId::Adviser(_) => {}
        AnyEntityId::Project(id) => {
            let project = snapshot.project(id)?;
            out.list("depends_on", &project.depends_on);
            out.list("related_to", &project.related_to);
        }
        AnyEntityId::Policy(id) => {
            let policy = snapshot.policy(id)?;
            out.add("native_checker", &policy.native_checker);
            out.add("rules", policy.rules.len());
            out.list("shared_in_loadouts", &policy.shared_in_loadouts);
            out.list("extends", &policy.extends);
            out.list("exclude_rules", &policy.exclude_rules);
        }
        AnyEntityId::SoftwarePatch(id) => {
            let patch = snapshot.software_patch(id)?;
            out.add("target_software", &patch.target_software);
            out.add("why", &patch.why);
            out.maybe("until", patch.until.as_ref());
            out.maybe("bug_premise", patch.bug_premise.as_ref());
            out.tag("status", patch.status);
            out.maybe("priority", patch.priority);
            out.maybe("confidence", patch.confidence);
            out.maybe("review_by", patch.review_by.as_ref());
        }
        AnyEntityId::Vision(id) => {
            let vision = snapshot.vision(id)?;
            out.tag("status", vision.status);
            out.maybe("priority", vision.priority);
            out.maybe("confidence", vision.confidence);
            out.maybe("review_by", vision.review_by.as_ref());
            out.maybe("review_when", vision.review_when.as_ref());
            out.maybe("owner", vision.owner.as_ref());
        }
        AnyEntityId::Decision(id) => {
            let decision = snapshot.decision(id)?;
            out.tag("status", decision.status);
            out.maybe("priority", decision.priority);
            out.maybe("confidence", decision.confidence);
            out.maybe("review_by", decision.review_by.as_ref());
            out.maybe("review_trigger", decision.review_trigger.as_ref());
            out.list("serves", &decision.serves);
            out.list("tensions", &decision.tensions);
            out.list("upstream", &decision.upstream);
        }
        AnyEntityId::Premise(id) => {
            let premise = snapshot.premise(id)?;
            out.tag("status", premise.status);
            out.maybe("priority", premise.priority);
            out.maybe("confidence", premise.confidence);
            out.maybe("review_by", premise.review_by.as_ref());
            out.maybe("review_when", premise.review_when.as_ref());
            out.maybe("when_false", premise.when_false.as_ref());
            out.maybe("owner", premise.owner.as_ref());
            let impact = snapshot.falsification_for(id)?;
            out.add("falls", impact.falls_count);
            out.add("weakened", impact.weakened_count);
        }
        AnyEntityId::Principle(id) => {
            let principle = snapshot.principle(id)?;
            out.tag("status", principle.status);
            out.maybe("priority", principle.priority);
            out.maybe("confidence", principle.confidence);
            out.maybe("review_by", principle.review_by.as_ref());
            out.maybe("review_when", principle.review_when.as_ref());
            out.tag("grounding", principle.grounding);
            out.list("from", &principle.from);
            out.maybe("prefers", principle.prefers.as_ref());
            out.maybe("over", principle.over.as_ref());
            out.maybe("ref", principle.reference.as_ref());
        }
        AnyEntityId::Outcome(id) => out.tag("evidence", snapshot.outcome(id)?.evidence),
        AnyEntityId::Bundle(id) => {
            let bundle = snapshot.bundle(id)?;
            out.list("use", &bundle.principles);
            out.list("use", &bundle.bundles);
            out.list("prove", &bundle.outcomes);
        }
        AnyEntityId::Term(id) => out.list("avoid", &snapshot.term(id)?.avoid),
        AnyEntityId::Guard(id) => {
            let guard = snapshot.guard(id)?;
            out.tag("mode", &guard.mode);
            out.tag("status", guard.status);
            out.maybe("priority", guard.priority);
            out.maybe("confidence", guard.confidence);
            out.maybe("review_by", guard.review_by.as_ref());
            out.maybe("review_when", guard.review_when.as_ref());
            out.maybe("baseline", guard.baseline.as_ref());
            out.add("runs_at", &guard.runs_at);
            out.maybe("check", guard.check.as_ref());
            out.list("serves", &guard.serves_tenets);
            out.list("tensions", &guard.tensions_tenets);
        }
        AnyEntityId::Skill(id) => {
            let skill = snapshot.skill(id)?;
            out.tag("kind", skill.kind);
            out.maybe("extends", skill.extends.as_ref());
            out.maybe("goal", skill.goal.as_ref());
            let compiled = snapshot.compiled_skill(id)?;
            out.add("trigger_tokens", compiled.budget.trigger_tokens);
            out.add("body_tokens", compiled.budget.body_tokens);
            out.tag("grade", compiled.rating.grade);
        }
        AnyEntityId::Workflow(id) => {
            let flow = snapshot.workflow(id)?;
            out.maybe("goal", flow.goal.as_ref());
            out.add("steps", flow.steps.len());
        }
        AnyEntityId::Loadout(id) => {
            let loadout = snapshot.loadout(id)?;
            out.maybe("extends", loadout.extends.as_ref());
            out.list("exclude", &loadout.exclude);
            out.list("use", &loadout.use_principles);
            out.list("use", &loadout.use_bundles);
            out.list("include", &loadout.skills);
            out.list("policies", &loadout.policies);
        }
        AnyEntityId::Profile(id) => {
            let profile = snapshot.profile(id)?;
            out.maybe("extends", profile.extends.as_ref());
            out.list("exclude", &profile.exclude);
            out.list("harness", &profile.harnesses);
            out.maybe("always_on_budget", profile.always_on_budget);
            out.list("include", &profile.loadouts);
            out.list("add_ons", &profile.add_ons);
        }
        AnyEntityId::Overlay(id) => {
            let overlay = snapshot.overlay(id)?;
            out.add("upstream", &overlay.upstream);
            out.add("pin", &overlay.pin);
            out.tag("mode", overlay.mode);
            out.add("compiles_to", &overlay.target);
        }
    }
    Some(())
}
