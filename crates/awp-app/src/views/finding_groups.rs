use crate::scope::Filter;
use crate::session::{Finding, FindingKind, Session};
use crate::state::Action;
use awp_core::{
    AnyEntityId, DeliveryReceiver, Diagnostic, FileId, InstructionSurface, ReviewReminder, Scope,
    SoftwarePatch, SoftwarePatchFinding, SurfaceFinding, SurfaceFindingKind, SymbolInfo,
    SymbolKind, WorkspaceSnapshot, collect_review_reminders, software_patch_findings,
};
use awp_ui::{
    IconKind, Retiring, Surfaces, UiEvent, finding_name, labels, part_name, receiver_name,
    retirement_reason, surface_source, tr_delivery, tr_relations,
};
use std::collections::HashMap;

const LONG_GROUP: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Unresolved,
    Differences,
    LeftOut,
    Surfaces,
    Software,
    Reviews,
    Problems,
}

impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Self::Unresolved => tr_delivery!(unresolved),
            Self::Differences => tr_delivery!(differences),
            Self::LeftOut => tr_delivery!(omissions),
            Self::Surfaces => tr_relations!(findings_surfaces),
            Self::Software => tr_relations!(findings_software),
            Self::Reviews => tr_relations!(findings_reviews),
            Self::Problems => tr_delivery!(problems),
        }
    }

    pub fn icon(self) -> IconKind {
        match self {
            Self::Unresolved | Self::Problems => IconKind::Error,
            Self::Differences => IconKind::Route,
            Self::LeftOut => IconKind::Lock,
            Self::Surfaces => IconKind::Split,
            Self::Software => IconKind::Fix,
            Self::Reviews => IconKind::Refresh,
        }
    }

    pub fn key(self) -> String {
        ["findings", self.title()].join("/")
    }

    pub fn is_open(self, session: &Session, count: usize) -> bool {
        let folded = session.folders.get(&self.key()).copied();
        folded.unwrap_or(self == Self::Problems || count <= LONG_GROUP)
    }
}

pub enum Entry {
    Problem(Diagnostic),
    Delivery(Finding, Vec<DeliveryReceiver>),
    Surface(SurfaceFinding),
    Software(SoftwarePatch, SoftwarePatchFinding),
    Review(SymbolInfo, ReviewReminder),
}

pub struct Findings {
    pub groups: Vec<(Group, Vec<Entry>)>,
    pub hidden: usize,
}

pub struct SurfaceFilter<'a> {
    filter: &'a Filter,
    skills: HashMap<&'a str, &'a SymbolInfo>,
    files: HashMap<&'a FileId, &'a Scope>,
}

impl<'a> SurfaceFilter<'a> {
    pub fn new(snapshot: &'a WorkspaceSnapshot, filter: &'a Filter) -> Self {
        let mut shown = Self {
            filter,
            skills: HashMap::new(),
            files: HashMap::new(),
        };
        if !filter.is_open() {
            let symbols = snapshot.symbols.iter();
            let skills = symbols.filter(|symbol| symbol.kind == SymbolKind::Skill);
            let files = snapshot.files.iter();
            shown.skills = skills.map(|skill| (skill.id.as_str(), skill)).collect();
            shown.files = files.map(|file| (&file.id, &file.scope)).collect();
        }
        shown
    }

    pub fn holds(&self, surface: &InstructionSurface) -> bool {
        let filter = self.filter;
        let mut receivers = surface.receivers.iter();
        if filter.is_open()
            || filter.reach().contains(&surface.id)
            || receivers.any(|id| filter.reach().contains(id))
        {
            return true;
        }
        if let Some(skill) = self.skills.get(surface.id.as_str()) {
            return filter.holds_symbol(skill);
        }
        let file = surface.file.as_ref();
        file.is_some_and(|id| {
            let scope = self.files.get(id);
            scope.is_some_and(|scope| filter.holds(id.as_str(), scope))
        })
    }
}

fn concerned(
    snapshot: &WorkspaceSnapshot,
    filter: &Filter,
    finding: &Finding,
) -> Vec<DeliveryReceiver> {
    let mut receivers = finding.receivers.clone();
    if filter.is_open() {
        return receivers;
    }
    let harness = finding.harness.as_ref();
    let is_chosen = harness.is_some_and(|id| filter.names(&DeliveryReceiver::Harness(id.clone())));
    let file = finding
        .span
        .as_ref()
        .and_then(|span| snapshot.file(&span.file));
    let is_owned = file.is_some_and(|file| filter.focus().contains(&file.scope));
    let reach = filter.reach();
    let is_loaded = harness.is_none_or(|id| reach.contains(id));
    let is_reached = |receiver: &DeliveryReceiver| is_loaded && reach.contains(receiver.id());
    receivers.retain(|item| is_chosen || is_owned || filter.names(item) || is_reached(item));
    receivers.sort_by_key(|item| (!filter.names(item), !is_reached(item)));
    receivers
}

impl Findings {
    pub fn of(session: &Session, filter: &Filter, today: &str) -> Self {
        let snapshot = &session.snapshot;
        let mut found = Self {
            groups: Vec::new(),
            hidden: 0,
        };
        found.deliveries(session, filter);
        found.surfaces(session, filter);
        let retiring = Retiring {
            today,
            falsified: session.falsified.as_ref(),
        };
        found.software_and_reviews(snapshot, filter, retiring);
        let is_visible = filter.visible_files(snapshot);
        let problems = snapshot.diagnostics.iter();
        let problems =
            problems.map(|item| (Entry::Problem(item.clone()), is_visible(&item.span.file)));
        found.add(Group::Problems, problems.collect());
        let problems = found.groups.last_mut();
        if let Some((Group::Problems, problems)) = problems {
            problems.sort_by_key(|entry| match entry {
                Entry::Problem(item) => item.severity as u8,
                _ => u8::MAX,
            });
        }
        found
    }

    fn add(&mut self, group: Group, entries: Vec<(Entry, bool)>) {
        let total = entries.len();
        let kept = entries.into_iter().filter(|(_, is_kept)| *is_kept);
        let kept: Vec<_> = kept.map(|(entry, _)| entry).collect();
        self.hidden += total - kept.len();
        if !kept.is_empty() {
            self.groups.push((group, kept));
        }
    }

    fn deliveries(&mut self, session: &Session, filter: &Filter) {
        let (mut unresolved, mut omitted, mut differing) = (Vec::new(), Vec::new(), Vec::new());
        for finding in session.findings() {
            let receivers = concerned(&session.snapshot, filter, finding);
            let is_kept = !receivers.is_empty();
            let group = match finding.kind {
                FindingKind::Unresolved => &mut unresolved,
                FindingKind::LeftOut => &mut omitted,
                _ => &mut differing,
            };
            group.push((Entry::Delivery(finding.clone(), receivers), is_kept));
        }
        self.add(Group::Unresolved, unresolved);
        self.add(Group::Differences, differing);
        self.add(Group::LeftOut, omitted);
    }

    fn surfaces(&mut self, session: &Session, filter: &Filter) {
        let report = session.surfaces();
        let shown = SurfaceFilter::new(&session.snapshot, filter);
        let surfaces = Surfaces::new(report, &|item| shown.holds(item));
        let mut findings: Vec<_> = report.findings.iter().collect();
        findings.sort_by_key(|item| item.kind == SurfaceFindingKind::UnreachedSurface);
        let entries = findings.into_iter().map(|finding| {
            let is_kept = surfaces.shows(&finding.left, finding.right.as_deref());
            (Entry::Surface(finding.clone()), is_kept)
        });
        self.add(Group::Surfaces, entries.collect());
    }

    fn software_and_reviews(
        &mut self,
        snapshot: &WorkspaceSnapshot,
        filter: &Filter,
        retiring: Retiring<'_>,
    ) {
        let retired = software_patch_findings(snapshot, retiring.today, retiring.falsified);
        let software = retired.iter().filter_map(|finding| {
            let patch = snapshot.software_patch(&finding.id)?;
            let is_kept = filter.holds(patch.id.as_str(), &snapshot.patch_owner(patch));
            Some((Entry::Software(patch.clone(), finding.clone()), is_kept))
        });
        self.add(Group::Software, software.collect());
        let is_retired = |id: &AnyEntityId| match id {
            AnyEntityId::SoftwarePatch(id) => retired.iter().any(|finding| finding.id == *id),
            _ => false,
        };
        let reminders = collect_review_reminders(snapshot, retiring.today).into_iter();
        let reminders = reminders.filter(|reminder| !is_retired(&reminder.id));
        let reviews = reminders.filter_map(|reminder| {
            let symbol = snapshot.symbol(&reminder.id)?;
            let is_kept = filter.holds_symbol(symbol);
            Some((Entry::Review(symbol.clone(), reminder), is_kept))
        });
        self.add(Group::Reviews, reviews.collect());
    }

    pub fn count(&self) -> usize {
        self.groups.iter().map(|(_, entries)| entries.len()).sum()
    }
}

pub fn word(kind: FindingKind) -> (&'static str, IconKind) {
    match kind {
        FindingKind::Unresolved => (tr_delivery!(unresolved), IconKind::Error),
        FindingKind::Drifted => (tr_delivery!(drifted), IconKind::Warning),
        FindingKind::Missing => (tr_delivery!(missing), IconKind::Error),
        FindingKind::OverLimit => (tr_delivery!(over_limit), IconKind::Warning),
        FindingKind::LeftOut => (tr_delivery!(left_out), IconKind::Lock),
    }
}

fn delivery_name(snapshot: &WorkspaceSnapshot, finding: &Finding) -> String {
    let name = finding.name.clone();
    name.unwrap_or_else(|| part_name(snapshot, &finding.item))
}

fn receivers(
    snapshot: &WorkspaceSnapshot,
    finding: &Finding,
    found: &[DeliveryReceiver],
) -> String {
    let first = found.first();
    let mut name = first.map_or(String::new(), |item| receiver_name(snapshot, item));
    if let Some(harness) = &finding.harness {
        name = [name, part_name(snapshot, harness)].join(" · ");
    }
    match found.len() {
        0 | 1 => name,
        count => format!(
            tr_delivery!(more_receivers_fmt),
            name = name,
            count = count - 1
        ),
    }
}

fn sides<'a>(
    session: &'a Session,
    finding: &SurfaceFinding,
) -> [Option<&'a InstructionSurface>; 2] {
    let right = finding.right.as_deref();
    [Some(finding.left.as_str()), right].map(|id| session.surface(id?))
}

impl Entry {
    pub fn key(&self) -> String {
        match self {
            Self::Problem(problem) => {
                let place = problem.span.start_byte.to_string();
                let text = labels::diagnostic(problem);
                [problem.span.file.as_str(), &place, &text].join("|")
            }
            Self::Delivery(finding, _) => {
                let harness = finding.harness.as_deref().unwrap_or_default();
                [word(finding.kind).0, &finding.item, harness].join("|")
            }
            Self::Surface(finding) => {
                let right = finding.right.as_deref().unwrap_or_default();
                let topic = finding.topic.as_deref().unwrap_or_default();
                let kind = labels::surface_finding(finding.kind);
                [kind, &finding.left, right, topic].join("|")
            }
            Self::Software(patch, _) => ["software", patch.id.as_str()].join("|"),
            Self::Review(symbol, _) => ["review", symbol.id.as_str()].join("|"),
        }
    }

    pub fn label(&self, session: &Session) -> (IconKind, String, String) {
        let snapshot = &session.snapshot;
        match self {
            Self::Problem(problem) => (
                IconKind::Error,
                labels::diagnostic(problem),
                problem.span.file.to_string(),
            ),
            Self::Delivery(finding, found) => {
                let (word, icon) = word(finding.kind);
                let label = match &finding.detail {
                    Some(detail) => detail.clone(),
                    None => [&delivery_name(snapshot, finding), word].join(" · "),
                };
                (icon, label, receivers(snapshot, finding, found))
            }
            Self::Surface(finding) => {
                let icon = match finding.kind {
                    SurfaceFindingKind::MultiWriterCollision => IconKind::Error,
                    SurfaceFindingKind::UnreachedSurface => IconKind::Info,
                    _ => IconKind::Warning,
                };
                let kind = labels::surface_finding(finding.kind);
                let trailing = [Some(kind), finding.topic.as_deref()];
                let trailing: Vec<_> = trailing.into_iter().flatten().collect();
                (
                    icon,
                    finding_name(finding, sides(session, finding)),
                    trailing.join(" · "),
                )
            }
            Self::Software(patch, finding) => {
                let found = (finding, session.falsified.as_ref());
                let reason = retirement_reason(snapshot, patch, found);
                (IconKind::Fix, patch.name.clone(), reason)
            }
            Self::Review(symbol, reminder) => {
                let due = format!(tr_relations!(due_fmt), date = reminder.review_by);
                let group = labels::approval_group(reminder.group);
                (
                    IconKind::for_symbol(symbol.kind),
                    symbol.label().to_owned(),
                    [group, &due].join(" · "),
                )
            }
        }
    }

    pub fn opened(&self) -> Option<UiEvent> {
        Some(match self {
            Self::Problem(problem) => UiEvent::Reveal(problem.span.clone()),
            Self::Delivery(finding, _) if finding.kind == FindingKind::LeftOut => {
                UiEvent::OpenSource {
                    id: finding.item.clone(),
                    span: finding.span.clone()?,
                }
            }
            Self::Delivery(finding, found) => UiEvent::OpenDelivery {
                receiver: found.first()?.clone(),
                harness: finding.harness.clone(),
                item: finding.item.clone(),
            },
            Self::Surface(finding) => UiEvent::OpenFinding(finding.clone()),
            Self::Software(patch, _) => UiEvent::Select(patch.id.clone().into()),
            Self::Review(symbol, _) => UiEvent::Select(symbol.id.clone()),
        })
    }

    pub fn definition(&self, session: &Session) -> Option<UiEvent> {
        match self {
            Self::Surface(finding) => {
                surface_source(&session.snapshot, session.surface(&finding.left)?)
            }
            _ => self.opened(),
        }
    }

    pub fn detail(&self, session: &Session) -> (String, Vec<String>) {
        let snapshot = &session.snapshot;
        match self {
            Self::Problem(problem) => {
                let place = format!(
                    tr_delivery!(location_fmt),
                    path = problem.span.file,
                    line = problem.span.start_line
                );
                (labels::diagnostic(problem), vec![place])
            }
            Self::Delivery(finding, found) => {
                let names = found.iter().map(|item| receiver_name(snapshot, item));
                let lines = finding.detail.iter().cloned().chain(names).collect();
                let name = delivery_name(snapshot, finding);
                ([&name, word(finding.kind).0].join(" · "), lines)
            }
            Self::Surface(finding) => {
                let sides = sides(session, finding);
                let name = finding_name(finding, sides);
                let kind = labels::surface_finding(finding.kind).to_owned();
                let sides = sides.iter().flatten().map(|surface| {
                    let owner = part_name(snapshot, &surface.owner);
                    let path = surface.path().unwrap_or_default();
                    [surface.name.as_str(), &owner, path].join(" · ")
                });
                let lines = [Some(kind), finding.topic.clone()].into_iter().flatten();
                (name, lines.chain(sides).collect())
            }
            Self::Software(patch, finding) => {
                let found = (finding, session.falsified.as_ref());
                let reason = retirement_reason(snapshot, patch, found);
                let title = [patch.name.as_str(), tr_relations!(ready_to_retire)].join(" · ");
                let until = patch.until.clone();
                let lines = [Some(reason), Some(patch.why.clone()), until];
                (title, lines.into_iter().flatten().collect())
            }
            Self::Review(symbol, reminder) => {
                let title = [symbol.label(), tr_relations!(review_overdue)].join(" · ");
                let due = format!(tr_relations!(due_fmt), date = reminder.review_by);
                let group = labels::approval_group(reminder.group).to_owned();
                (title, vec![due, group, symbol.summary.clone()])
            }
        }
    }
}

pub fn show_everything() -> Action {
    Action::Filter(Filter::default())
}
