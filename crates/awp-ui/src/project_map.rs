use crate::chart::{Chart, Dot, Line, Press, chart, layers};
use crate::icons::IconKind;
use crate::theme::{Theme, cr, with_alpha};
use crate::tr_studio;
use crate::widgets::meta;
use awp_core::{ProjectId, WorkspaceSnapshot};
use egui::{Color32, CursorIcon, FontId, Pos2, Role, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo};
use std::collections::{BTreeMap, BTreeSet};

const MANY_LINKS: usize = 14;
const HEIGHT: f32 = 360.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkKind {
    DependsOn,
    Related,
    Loadout,
    Repository,
}

impl LinkKind {
    pub const ALL: [Self; 4] = [
        Self::DependsOn,
        Self::Related,
        Self::Loadout,
        Self::Repository,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::DependsOn => tr_studio!(link_depends),
            Self::Related => tr_studio!(link_related),
            Self::Loadout => tr_studio!(link_loadout),
            Self::Repository => tr_studio!(link_repo),
        }
    }

    fn color(self, theme: &Theme) -> Color32 {
        match self {
            Self::DependsOn => theme.accent,
            Self::Related => theme.accent2,
            Self::Loadout => theme.ok,
            Self::Repository => theme.warn,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProjectLink {
    pub from: ProjectId,
    pub to: ProjectId,
    pub kind: LinkKind,
    pub shared: Vec<String>,
}

impl ProjectLink {
    fn label(&self) -> String {
        let names = self.shared.join(", ");
        match self.kind {
            LinkKind::DependsOn => String::new(),
            LinkKind::Related => self.kind.title().to_owned(),
            LinkKind::Loadout => format!(tr_studio!(link_loadout_fmt), names = names),
            LinkKind::Repository => format!(tr_studio!(link_repo_fmt), names = names),
        }
    }
}

fn components(count: usize, links: &[(usize, usize)]) -> Vec<usize> {
    let mut group: Vec<usize> = (0..count).collect();
    loop {
        let mut has_changed = false;
        for &(from, to) in links {
            let least = group[from].min(group[to]);
            has_changed |= group[from] != least || group[to] != least;
            group[from] = least;
            group[to] = least;
        }
        if !has_changed {
            return group;
        }
    }
}

fn legend(ui: &mut Ui, kinds: &[LinkKind], hidden: &mut BTreeSet<LinkKind>, theme: &Theme) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for &kind in kinds {
            let is_on = !hidden.contains(&kind);
            let tone = if is_on { theme.text } else { theme.text_faint };
            let font = FontId::proportional(12.0);
            let name = ui
                .painter()
                .layout_no_wrap(kind.title().to_owned(), font, tone);
            let size = Vec2::new(name.size().x + 46.0, 22.0);
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            response
                .widget_info(|| WidgetInfo::selected(Role::CheckBox, true, is_on, kind.title()));
            if response.hovered() || response.has_focus() {
                ui.painter().rect_filled(rect, cr(6.0), theme.surface_hi);
            }
            let color = with_alpha(kind.color(theme), if is_on { 1.0 } else { 0.3 });
            let stroke = Stroke::new(2.0_f32, color);
            let middle = rect.center().y;
            let ends = [
                Pos2::new(rect.left() + 6.0, middle),
                Pos2::new(rect.left() + 32.0, middle),
            ];
            match kind {
                LinkKind::DependsOn => {
                    ui.painter().line_segment(ends, stroke);
                }
                _ => {
                    ui.painter()
                        .extend(Shape::dashed_line(&ends, stroke, 5.0, 3.0));
                }
            }
            let place = Pos2::new(rect.left() + 38.0, middle - name.size().y * 0.5);
            ui.painter().galley(place, name, tone);
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() && !hidden.remove(&kind)
            {
                hidden.insert(kind);
            }
        }
    });
}

pub(crate) fn project_map(
    ui: &mut Ui,
    (snapshot, shown): (&WorkspaceSnapshot, &BTreeSet<ProjectId>),
    links: &[ProjectLink],
    hidden: &mut BTreeSet<LinkKind>,
    theme: &Theme,
) -> Option<ProjectId> {
    let is_drawn = |link: &&ProjectLink| shown.contains(&link.from) && shown.contains(&link.to);
    let links: Vec<_> = links.iter().filter(is_drawn).collect();
    let kinds: BTreeSet<_> = links.iter().map(|link| link.kind).collect();
    if links.is_empty() {
        ui.label(meta(tr_studio!(map_none), theme));
        return None;
    }
    let kinds: Vec<_> = kinds.into_iter().collect();
    legend(ui, &kinds, hidden, theme);
    let linked: BTreeSet<_> = links
        .iter()
        .flat_map(|link| [&link.from, &link.to])
        .collect();
    let order: Vec<_> = linked.into_iter().collect();
    let places: BTreeMap<_, _> = order
        .iter()
        .enumerate()
        .map(|(place, id)| (*id, place))
        .collect();
    let ends = |link: &ProjectLink| (places[&link.from], places[&link.to]);
    let every: Vec<_> = links.iter().map(|link| ends(link)).collect();
    let needs = links.iter().filter(|link| link.kind == LinkKind::DependsOn);
    let mut needs: Vec<_> = needs.map(|link| ends(link)).collect();
    let declared: BTreeSet<_> = needs.iter().copied().collect();
    needs.extend(
        every.iter().copied().filter(|&(from, to)| {
            !declared.contains(&(from, to)) && !declared.contains(&(to, from))
        }),
    );
    let columns = layers(order.len(), &needs);
    let groups = components(order.len(), &every);
    let visible = links.iter().filter(|link| !hidden.contains(&link.kind));
    let mut drawn: BTreeMap<_, Vec<&ProjectLink>> = BTreeMap::new();
    for link in visible {
        let (from, to) = ends(link);
        let is_mutual = link.kind != LinkKind::DependsOn;
        let (from, to) = match is_mutual && (columns[from], from) > (columns[to], to) {
            true => (to, from),
            false => (from, to),
        };
        drawn.entry((from, to, is_mutual)).or_default().push(link);
    }
    let is_quiet = drawn.len() > MANY_LINKS;
    let lines = drawn.into_iter().map(|((from, to, is_mutual), links)| {
        let labels = links.iter().map(|link| link.label()).collect::<Vec<_>>();
        Line {
            from,
            to,
            color: links[0].kind.color(theme),
            is_dashed: is_mutual,
            is_mutual,
            label: match is_quiet {
                true => String::new(),
                false => labels.join(" · "),
            },
        }
    });
    let lines = lines.collect();
    let dots = order.iter().enumerate().map(|(place, id)| {
        let project = snapshot.project(id);
        Dot {
            title: project.map_or(id.as_str(), |item| &item.name).to_owned(),
            detail: project
                .and_then(|item| item.status.clone())
                .unwrap_or_default(),
            icon: IconKind::Folder,
            color: theme.accent,
            group: groups[place],
            column: columns[place],
            mark: None,
        }
    });
    let drawing = Chart {
        dots: dots.collect(),
        lines,
        column_gap: 170.0,
    };
    let pressed = chart(
        ui,
        ("projects", tr_studio!(map)),
        &drawing,
        (None, HEIGHT),
        theme,
    );
    let loose = shown.len() - order.len();
    let hint = match loose {
        0 => tr_studio!(map_hint).to_owned(),
        _ => [
            tr_studio!(map_hint).to_owned(),
            format!(tr_studio!(map_loose_fmt), count = loose),
        ]
        .join(" · "),
    };
    ui.label(meta(hint, theme));
    match pressed? {
        Press::Once(place) | Press::Twice(place) => Some(order[place].clone()),
        Press::Empty => None,
    }
}
