use crate::cursor::{Cursor, NavKey, PageOutput, flat};
use crate::delivery_rows::part_name;
use crate::facts::fact;
use crate::icons::{IconKind, paint_icon};
use crate::reasons_view::list_row;
use crate::responsibility::{Topics, responsibility_matrix};
use crate::surface_compare::{compare, is_about, is_rulable, settled};
use crate::theme::Theme;
use crate::tree_row::{TREE_ROW, TreeItem, tree_row};
use crate::widgets::{elided, empty_state, meta, paint_left, section_header};
use crate::{UiEvent, labels, tr_delivery, tr_relations};
use awp_core::{
    DiffLine, InstructionSurface, OverlapRuling, Responsibility, Span, SurfaceFinding,
    SurfaceFindingKind, SurfaceReport, WorkspaceSnapshot,
};
use egui::{
    Color32, CursorIcon, FontId, Pos2, Rect, RichText, Role, ScrollArea, Sense, Stroke, Ui, Vec2,
    WidgetInfo,
};
use std::collections::HashMap;

const ROW: f32 = 26.0;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SurfacesState {
    pub cursor: Cursor,
    pub finding: Option<SurfaceFinding>,
    pub picks_owner: bool,
}

pub struct SurfacesPage<'a> {
    pub snapshot: &'a WorkspaceSnapshot,
    pub report: &'a SurfaceReport,
    pub surfaces: &'a Surfaces<'a>,
    pub compared: &'a [DiffLine],
    pub problem: Option<&'a str>,
    pub is_focused: bool,
}

pub struct Surfaces<'a> {
    known: HashMap<&'a str, (&'a InstructionSurface, bool)>,
    shown: Vec<&'a InstructionSurface>,
}

impl<'a> Surfaces<'a> {
    pub fn new(report: &'a SurfaceReport, shown: &dyn Fn(&InstructionSurface) -> bool) -> Self {
        let mut surfaces = Self {
            known: HashMap::new(),
            shown: Vec::new(),
        };
        for item in &report.surfaces {
            let is_shown = shown(item);
            surfaces.known.insert(&item.id, (item, is_shown));
            surfaces.shown.extend(is_shown.then_some(item));
        }
        surfaces
    }

    pub fn shown(&self) -> &[&'a InstructionSurface] {
        &self.shown
    }

    pub fn sides(&self, finding: &SurfaceFinding) -> [Option<&'a InstructionSurface>; 2] {
        let right = finding.right.as_deref();
        [self.get(&finding.left), right.and_then(|id| self.get(id))]
    }

    pub fn get(&self, id: &str) -> Option<&'a InstructionSurface> {
        self.known.get(id).map(|(surface, _)| *surface)
    }

    pub fn shows(&self, left: &str, right: Option<&str>) -> bool {
        let mut ids = [Some(left), right].into_iter().flatten();
        ids.any(|id| self.known.get(id).is_some_and(|(_, is_shown)| *is_shown))
    }
}

pub(crate) fn pair_name(
    (left, right): (&str, Option<&str>),
    sides: [Option<&InstructionSurface>; 2],
) -> String {
    let left = sides[0].map_or(left, |surface| &surface.name);
    let Some(right) = right else {
        return left.to_owned();
    };
    let right = sides[1].map_or(right, |surface| &surface.name);
    format!(tr_relations!(pair_fmt), left = left, right = right)
}

pub fn finding_name(finding: &SurfaceFinding, sides: [Option<&InstructionSurface>; 2]) -> String {
    pair_name((&finding.left, finding.right.as_deref()), sides)
}

pub fn surface_source(
    snapshot: &WorkspaceSnapshot,
    surface: &InstructionSurface,
) -> Option<UiEvent> {
    let skill = snapshot
        .skills
        .iter()
        .find(|item| item.id.as_str() == surface.id);
    let span = match skill {
        Some(skill) => skill.span.clone(),
        None => {
            let file = snapshot.file(surface.file.as_ref()?)?;
            Span {
                file: file.id.clone(),
                start_byte: 0,
                end_byte: 0,
                start_line: 1,
                start_col: 1,
                end_line: 1,
                end_col: 1,
            }
        }
    };
    Some(UiEvent::OpenSource {
        id: surface.id.clone(),
        span,
    })
}

fn receivers(snapshot: &WorkspaceSnapshot, surface: &InstructionSurface) -> String {
    let names = surface.receivers.iter().map(|id| part_name(snapshot, id));
    names.collect::<Vec<_>>().join(", ")
}

fn places(report: &SurfaceReport, surface: &InstructionSurface) -> Vec<(String, usize)> {
    let orders = report.load_orders.iter();
    let places = orders.filter_map(|(harness, order)| {
        let place = order.iter().position(|id| *id == surface.id)?;
        Some((harness.clone(), place + 1))
    });
    places.collect()
}

fn order_name(report: &SurfaceReport, surface: &InstructionSurface) -> String {
    let places = places(report, surface);
    let numbers = places.iter().map(|(_, place)| *place);
    match (numbers.clone().min(), numbers.max()) {
        (Some(first), Some(last)) if first == last => first.to_string(),
        (Some(first), Some(last)) => [first, last].map(|place| place.to_string()).join("–"),
        _ => "–".to_owned(),
    }
}

struct Column {
    title: &'static str,
    width: f32,
    is_number: bool,
}

fn columns(width: f32) -> [Column; 8] {
    let is_wide = width > 700.0;
    let column = |title, wide: f32, narrow: f32| Column {
        title,
        width: if is_wide { wide } else { narrow },
        is_number: false,
    };
    let number = |title, wide, narrow| Column {
        is_number: true,
        ..column(title, wide, narrow)
    };
    let mut all = [
        column(tr_delivery!(item), 0.0, 0.0),
        column(tr_relations!(owner), 0.13, 0.17),
        column(tr_relations!(format), 0.1, 0.0),
        column(tr_relations!(origin), 0.09, 0.0),
        column(tr_relations!(loads), 0.11, 0.16),
        column(tr_relations!(receivers), 0.22, 0.24),
        number(tr_relations!(order), 0.07, 0.09),
        number(tr_delivery!(tokens), 0.08, 0.1),
    ];
    let used: f32 = all.iter().map(|column| column.width).sum();
    all[0].width = 1.0 - used;
    all
}

fn write_row(ui: &Ui, rect: Rect, cells: [(&str, Color32); 8]) {
    let space = rect.width() - 12.0;
    let mut left = rect.left() + 6.0;
    for (column, (text, color)) in columns(rect.width()).iter().zip(cells) {
        let width = column.width * space;
        if width > 1.0 {
            let font = FontId::proportional(12.0);
            let text = elided(ui.painter(), text, font, color, width - 8.0);
            let start = match column.is_number {
                true => left + width - 8.0 - text.size().x,
                false => left,
            };
            paint_left(ui.painter(), Pos2::new(start, rect.center().y), text);
        }
        left += width;
    }
}

fn surface_cells(
    ui: &Ui,
    page: &SurfacesPage<'_>,
    (rect, surface): (Rect, &InstructionSurface),
    theme: &Theme,
) {
    let owner = part_name(page.snapshot, &surface.owner);
    let receivers = receivers(page.snapshot, surface);
    let (reached, tone) = match receivers.is_empty() {
        true => (tr_relations!(no_receiver), theme.warn),
        false => (receivers.as_str(), theme.text_dim),
    };
    let tokens = surface.tokens.map(|count| count.to_string());
    let (tokens, known) = match &tokens {
        Some(count) => (count.as_str(), theme.text),
        None => (tr_delivery!(unknown), theme.text_faint),
    };
    let order = order_name(page.report, surface);
    write_row(
        ui,
        rect,
        [
            (&surface.name, theme.text),
            (&owner, theme.text),
            (&surface.format, theme.text_dim),
            (labels::surface_origin(surface.origin), theme.text_dim),
            (labels::load_trigger(surface.load_trigger), theme.text_dim),
            (reached, tone),
            (&order, theme.text_dim),
            (tokens, known),
        ],
    );
}

fn surface_key(surface: &InstructionSurface) -> String {
    ["surface", &surface.id].join("|")
}

fn finding_key(finding: &SurfaceFinding) -> String {
    let kind = labels::surface_finding(finding.kind);
    let right = finding.right.as_deref().unwrap_or_default();
    let topic = finding.topic.as_deref().unwrap_or_default();
    ["finding", kind, &finding.left, right, topic].join("|")
}

fn weight(finding: &SurfaceFinding, rulings: &[OverlapRuling]) -> (bool, u8) {
    let is_ruled = rulings.iter().any(|ruling| is_about(ruling, finding));
    let kind = match finding.kind {
        SurfaceFindingKind::MultiWriterCollision => 0,
        SurfaceFindingKind::BuiltVsSourceDrift => 1,
        SurfaceFindingKind::OverlapCandidate => 2,
        SurfaceFindingKind::ExactCopyWithoutSharedOrigin => 3,
        SurfaceFindingKind::UnreachedSurface => 4,
    };
    (is_ruled && is_rulable(finding.kind), kind)
}

impl SurfacesState {
    pub fn point_at(&mut self, finding: SurfaceFinding) {
        self.cursor.put(finding_key(&finding));
        self.finding = Some(finding);
        self.picks_owner = false;
    }

    pub fn pointed<'a>(&self, report: &'a SurfaceReport) -> Option<&'a str> {
        let key = self.cursor.key()?;
        let mut surfaces = report.surfaces.iter();
        let surface = surfaces.find(|item| surface_key(item) == key);
        let mut findings = report.findings.iter();
        let mut finding = || findings.find(|item| finding_key(item) == key);
        surface
            .map(|item| item.id.as_str())
            .or_else(|| Some(finding()?.left.as_str()))
    }

    pub fn chosen<'a>(
        &self,
        report: &'a SurfaceReport,
        surfaces: &Surfaces<'_>,
    ) -> Option<&'a SurfaceFinding> {
        self.pick(&findings(report, surfaces))
    }

    fn pick<'a>(&self, findings: &[&'a SurfaceFinding]) -> Option<&'a SurfaceFinding> {
        let wanted = self.finding.as_ref();
        let found = findings.iter().find(|item| Some(**item) == wanted);
        found.or_else(|| findings.first()).copied()
    }
}

fn findings<'a>(report: &'a SurfaceReport, surfaces: &Surfaces<'_>) -> Vec<&'a SurfaceFinding> {
    let findings = report.findings.iter();
    let kept = findings.filter(|item| surfaces.shows(&item.left, item.right.as_deref()));
    let mut kept: Vec<_> = kept.collect();
    kept.sort_by_key(|item| weight(item, &report.rulings));
    kept
}

pub fn surface_facts(
    ui: &mut Ui,
    (snapshot, report): (&WorkspaceSnapshot, &SurfaceReport),
    surface: &InstructionSurface,
    theme: &Theme,
) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
        paint_icon(ui.painter(), rect, IconKind::Document, theme.accent, 1.4);
        let name = RichText::new(&surface.name).size(14.0).strong();
        ui.add(egui::Label::new(name.color(theme.text)).truncate());
    });
    let receivers = receivers(snapshot, surface);
    let receivers = match receivers.is_empty() {
        true => tr_relations!(no_receiver),
        false => &receivers,
    };
    let tokens = surface.tokens.map_or_else(
        || tr_delivery!(unknown).to_owned(),
        |count| count.to_string(),
    );
    let order = places(report, surface).into_iter().map(|(harness, place)| {
        let harness = part_name(snapshot, &harness);
        format!(
            tr_relations!(order_in_fmt),
            place = place,
            harness = harness
        )
    });
    let order: Vec<_> = order.collect();
    for (name, value) in [
        (
            tr_relations!(owner),
            part_name(snapshot, &surface.owner).as_str(),
        ),
        (
            tr_relations!(path),
            surface.path().unwrap_or(tr_delivery!(not_declared)),
        ),
        (tr_relations!(format), &surface.format),
        (
            tr_relations!(origin),
            labels::surface_origin(surface.origin),
        ),
        (
            tr_relations!(loads),
            labels::load_trigger(surface.load_trigger),
        ),
        (tr_relations!(receivers), receivers),
        (tr_relations!(order), &order.join(", ")),
        (tr_delivery!(tokens), &tokens),
        (tr_relations!(defines), &surface.defines.join(", ")),
        (tr_relations!(uses), &surface.uses.join(", ")),
        (tr_relations!(adapts), &surface.adapts.join(", ")),
        (
            tr_relations!(built_from),
            surface.built_from.as_deref().unwrap_or_default(),
        ),
    ] {
        fact(ui, name, value, theme);
    }
}

fn topics<'a>(surfaces: &[&'a InstructionSurface]) -> Topics<'a> {
    let mut topics = Topics::new();
    for surface in surfaces {
        for (names, role) in [
            (&surface.defines, Responsibility::Defines),
            (&surface.uses, Responsibility::Uses),
            (&surface.adapts, Responsibility::Adapts),
        ] {
            for topic in names {
                let owners = topics.entry(topic.as_str()).or_default();
                let roles = owners.entry(surface.owner.as_str()).or_default();
                roles.insert(role);
            }
        }
    }
    topics
}

fn table(
    ui: &mut Ui,
    page: &SurfacesPage<'_>,
    surfaces: &[&InstructionSurface],
    (state, follow, tallest): (&mut SurfacesState, bool, f32),
    output: &mut PageOutput,
    theme: &Theme,
) {
    let count = Some(surfaces.len());
    let title = tr_relations!(surfaces_title);
    section_header(ui, IconKind::Document, title, count, theme);
    let size = Vec2::new(ui.available_width(), 22.0);
    let (head, _) = ui.allocate_exact_size(size, Sense::hover());
    let titles = columns(head.width()).map(|column| (column.title, theme.text_faint));
    write_row(ui, head, titles);
    let line = Stroke::new(1.0_f32, theme.stroke);
    ui.painter().hline(head.x_range(), head.bottom(), line);
    ScrollArea::vertical()
        .id_salt("surface-table")
        .max_height(tallest)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for surface in surfaces {
                let key = surface_key(surface);
                let is_here = state.cursor.is_at(&key);
                let size = Vec2::new(ui.available_width(), ROW);
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                if is_here && follow {
                    ui.scroll_to_rect(rect, None);
                }
                if is_here {
                    output.focused = Some((rect, surface.id.clone()));
                }
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let id = ui.make_persistent_id(&key);
                let response = ui.interact(rect, id, Sense::CLICK);
                response
                    .widget_info(|| WidgetInfo::selected(Role::Row, true, is_here, &surface.name));
                let ring = (rect, is_here, page.is_focused);
                list_row(ui, ring, response.hovered(), theme);
                surface_cells(ui, page, (rect, surface), theme);
                let response = response.on_hover_cursor(CursorIcon::PointingHand);
                if response.double_clicked() {
                    output.event = surface_source(page.snapshot, surface);
                    output.explain = output.event.is_none();
                }
                if response.clicked() {
                    state.cursor.put(key);
                    state.cursor.take_follow();
                }
            }
        });
}

pub fn surfaces_view(
    ui: &mut Ui,
    page: &SurfacesPage<'_>,
    keys: &[NavKey],
    state: &mut SurfacesState,
    theme: &Theme,
) -> PageOutput {
    let mut output = PageOutput::default();
    let report = page.report;
    let known = page.surfaces;
    let kept = known.shown();
    if kept.is_empty() {
        let (title, hint) = (tr_relations!(no_surfaces), tr_relations!(no_surfaces_hint));
        empty_state(ui, IconKind::Document, title, hint, theme);
        return output;
    }
    let findings = findings(report, known);
    let rows = kept.iter().map(|surface| surface_key(surface));
    let rows = rows.chain(findings.iter().map(|finding| finding_key(finding)));
    let stops: Vec<_> = rows.map(flat).collect();
    let opened = output.walk(&mut state.cursor, keys, &stops);
    let is_named = |key: &str| kept.iter().find(|surface| surface_key(surface) == key);
    let is_found = |key: &str| findings.iter().find(|item| finding_key(item) == key);
    if let Some(key) = opened {
        let surface = is_named(&key).copied();
        let surface = surface.or_else(|| known.get(&is_found(&key)?.left));
        output.event = surface.and_then(|item| surface_source(page.snapshot, item));
        output.explain = output.event.is_none();
    }
    if let Some(finding) = state.cursor.key().and_then(is_found)
        && state.finding.as_ref() != Some(*finding)
    {
        state.finding = Some((*finding).clone());
        state.picks_owner = false;
        ui.ctx().request_repaint();
    }
    let follow = state.cursor.take_follow();
    let tallest = (ui.available_height() * 0.36).max(130.0);
    ScrollArea::vertical()
        .id_salt("surfaces")
        .auto_shrink(false)
        .show(ui, |ui| {
            let list = (&mut *state, follow, tallest);
            table(ui, page, kept, list, &mut output, theme);
            ui.add_space(8.0);
            let title = tr_relations!(responsibilities);
            section_header(ui, IconKind::Route, title, None, theme);
            let topics = topics(kept);
            responsibility_matrix(ui, page.snapshot, &topics, theme);
            ui.add_space(8.0);
            let title = tr_relations!(overlaps);
            section_header(ui, IconKind::Split, title, Some(findings.len()), theme);
            if findings.is_empty() {
                ui.label(meta(tr_relations!(no_overlaps), theme));
            }
            finding_rows(ui, page, &findings, (state, follow), &mut output, theme);
            let chosen = state.pick(&findings).cloned();
            if let Some(finding) = chosen {
                ui.add_space(4.0);
                crate::widgets::card(ui, theme, |ui| {
                    ui.set_width(ui.available_width());
                    let event = compare(ui, page, &finding, &mut state.picks_owner, theme);
                    output.event = event.or(output.event.take());
                });
            }
            let event = settled(ui, page, theme);
            output.event = event.or(output.event.take());
        });
    output
}

fn finding_rows(
    ui: &mut Ui,
    page: &SurfacesPage<'_>,
    findings: &[&SurfaceFinding],
    (state, follow): (&mut SurfacesState, bool),
    output: &mut PageOutput,
    theme: &Theme,
) {
    ui.spacing_mut().item_spacing.y = 1.0;
    let chosen = state.pick(findings).cloned();
    for finding in findings {
        let key = finding_key(finding);
        let is_here = state.cursor.is_at(&key);
        let size = Vec2::new(ui.available_width(), TREE_ROW);
        let rect = Rect::from_min_size(ui.cursor().min, size);
        if is_here {
            output.focused = Some((rect, finding.left.clone()));
        }
        if is_here && follow {
            ui.scroll_to_rect(rect, None);
        } else if !ui.is_rect_visible(rect) {
            ui.allocate_space(size);
            continue;
        }
        let mut rulings = page.report.rulings.iter();
        let ruled = rulings.find(|item| is_about(item, finding) && is_rulable(finding.kind));
        let ruled = ruled.map(|ruling| labels::overlap_decision(&ruling.decision));
        let kind = labels::surface_finding(finding.kind);
        let label = [Some(kind), finding.topic.as_deref()];
        let label: Vec<_> = label.into_iter().flatten().collect();
        let names = finding_name(finding, page.surfaces.sides(finding));
        let trailing: Vec<_> = [ruled, Some(names)].into_iter().flatten().collect();
        let item = TreeItem {
            icon: match finding.kind {
                SurfaceFindingKind::MultiWriterCollision => IconKind::Error,
                SurfaceFindingKind::UnreachedSurface => IconKind::Info,
                _ => IconKind::Warning,
            },
            label: &label.join(" · "),
            trailing: Some(&trailing.join(" · ")),
            depth: 0,
            is_open: None,
            is_active: chosen.as_ref() == Some(*finding),
            is_focused: is_here && page.is_focused,
            is_strong: true,
        };
        let id = ui.make_persistent_id(&key);
        if tree_row(ui, id, item, theme).response.clicked() {
            state.point_at((*finding).clone());
            ui.ctx().request_repaint();
        }
    }
}
