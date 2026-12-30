use crate::chart::{Chart, Dot, Line};
use crate::icons::IconKind;
use crate::lineage_scene::kind_color;
use crate::theme::Theme;
use crate::view_filter::Index;
use crate::{labels, tr_views};
use awp_core::{AnyEntityId, Decision, DecisionStatus, SymbolKind};
use egui::Color32;
use std::collections::HashMap;

pub(crate) struct DecisionMap {
    pub chart: Chart,
    pub ids: Vec<AnyEntityId>,
}

pub(crate) fn status_color(status: DecisionStatus, theme: &Theme) -> Color32 {
    match status {
        DecisionStatus::Accepted => theme.ok,
        DecisionStatus::Experimental | DecisionStatus::Unspecified | DecisionStatus::Proposed => {
            theme.warn
        }
        DecisionStatus::Deprecated | DecisionStatus::Superseded => theme.neutral,
    }
}

struct Builder<'a> {
    index: &'a Index<'a>,
    places: HashMap<AnyEntityId, usize>,
    group: usize,
    map: DecisionMap,
    theme: &'a Theme,
}

impl Builder<'_> {
    fn dot(&mut self, id: &AnyEntityId, column: usize) -> usize {
        if let Some(&place) = self.places.get(id) {
            return place;
        }
        let symbol = self.index.symbol(id);
        let place = self.map.ids.len();
        self.places.insert(id.clone(), place);
        self.map.ids.push(id.clone());
        self.map.chart.dots.push(Dot {
            title: self.index.label(id),
            detail: symbol.map_or(String::new(), |symbol| symbol.summary.clone()),
            icon: IconKind::for_symbol(id.kind()),
            color: kind_color(id.kind(), self.theme),
            group: self.group,
            column,
            mark: None,
        });
        place
    }

    fn link(&mut self, (from, to): (usize, usize), color: Color32, is_dashed: bool) {
        self.map.chart.lines.push(Line {
            from,
            to,
            color,
            is_dashed,
            is_mutual: false,
            label: String::new(),
        });
    }

    fn decision(&mut self, decision: &Decision, column: usize) -> usize {
        let from = self.dot(&decision.id.clone().into(), column);
        if decision.status != DecisionStatus::Accepted {
            let color = status_color(decision.status, self.theme);
            let mark = (labels::decision_status(decision.status), color);
            self.map.chart.dots[from].mark = Some(mark);
        }
        for (ids, color, is_dashed) in [
            (&decision.serves, self.theme.ok, false),
            (&decision.tensions, self.theme.warn, true),
        ] {
            for id in ids {
                let to = self.dot(id, column + 1);
                self.link((from, to), color, is_dashed);
            }
        }
        from
    }
}

fn builder<'a>(index: &'a Index<'a>, theme: &'a Theme) -> Builder<'a> {
    Builder {
        index,
        places: HashMap::new(),
        group: 0,
        theme,
        map: DecisionMap {
            ids: Vec::new(),
            chart: Chart {
                column_gap: 150.0,
                ..Chart::default()
            },
        },
    }
}

impl DecisionMap {
    pub fn overview(decisions: &[&Decision], index: &Index<'_>, theme: &Theme) -> Self {
        let mut builder = builder(index, theme);
        let mut scopes = Vec::new();
        for decision in decisions {
            let scope = index.file_scope(&decision.span.file);
            builder.group = scopes
                .iter()
                .position(|known| *known == scope)
                .unwrap_or_else(|| {
                    scopes.push(scope);
                    scopes.len() - 1
                });
            if !decision.serves.is_empty() || !decision.tensions.is_empty() {
                builder.decision(decision, 0);
            }
        }
        builder.map
    }

    pub fn around(
        decision: &Decision,
        (above, below): (&[&Decision], &[&Decision]),
        index: &Index<'_>,
        theme: &Theme,
    ) -> Self {
        let mut builder = builder(index, theme);
        let center = builder.decision(decision, 1);
        for (others, column) in [(above, 0), (below, 2)] {
            for other in others {
                let place = builder.dot(&other.id.clone().into(), column);
                let ends = match column {
                    0 => (place, center),
                    _ => (center, place),
                };
                builder.link(ends, theme.accent, false);
            }
        }
        builder.map.chart.column_gap = 110.0;
        builder.map
    }

    pub fn place(&self, id: &AnyEntityId) -> Option<usize> {
        self.ids.iter().position(|known| known == id)
    }

    pub fn count(&self, kind: SymbolKind) -> usize {
        self.ids.iter().filter(|id| id.kind() == kind).count()
    }

    pub fn title(&self) -> String {
        let decisions = self.count(SymbolKind::Decision);
        format!(
            tr_views!(decision_map_fmt),
            decisions = decisions,
            tenets = self.ids.len() - decisions
        )
    }
}
