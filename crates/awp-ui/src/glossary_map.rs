use crate::chart::{Chart, Dot, Line};
use crate::icons::IconKind;
use crate::remote::scope_color;
use crate::theme::Theme;
use crate::view_filter::{Index, slug};
use awp_core::{Scope, Term, TermId, WorkspaceSnapshot, kebab_slug};
use std::collections::{BTreeSet, HashMap, VecDeque, hash_map::Entry};

const FOCUS_REACH: usize = 2;
const MAX_COLUMN: usize = 5;

pub(crate) struct Concepts<'a> {
    pub terms: Vec<&'a Term>,
    pub scopes: Vec<Scope>,
    names: HashMap<String, Vec<usize>>,
}

pub(crate) struct Map {
    pub chart: Chart,
    pub terms: Vec<TermId>,
}

impl<'a> Concepts<'a> {
    pub fn new(snapshot: &'a WorkspaceSnapshot, index: &Index<'_>) -> Self {
        let terms: Vec<_> = snapshot.terms.iter().collect();
        let scopes = terms
            .iter()
            .map(|term| index.scope(&term.id.clone().into(), &term.span.file))
            .collect();
        let mut names: HashMap<String, Vec<usize>> = HashMap::new();
        for (place, term) in terms.iter().enumerate() {
            let known: BTreeSet<_> = [
                term.id.as_str().to_owned(),
                kebab_slug(&term.label),
                kebab_slug(&term.symbol),
                kebab_slug(slug(term.id.as_str())),
            ]
            .into();
            for name in known {
                names.entry(name).or_default().push(place);
            }
        }
        Self {
            terms,
            scopes,
            names,
        }
    }

    pub fn resolve(&self, from: usize, name: &str) -> Option<usize> {
        let bare = name.rsplit(['#', ':']).next().unwrap_or(name);
        let found = self
            .names
            .get(name)
            .or_else(|| self.names.get(&kebab_slug(bare)))?;
        let origin = self.terms[from];
        found
            .iter()
            .copied()
            .filter(|&place| place != from)
            .min_by_key(|&place| {
                let is_far = self.terms[place].module != origin.module;
                let is_foreign = self.scopes[place] != self.scopes[from];
                (is_far, is_foreign, self.scopes[place] != Scope::Global)
            })
    }

    pub fn links(&self) -> BTreeSet<(usize, usize)> {
        let mut links = BTreeSet::new();
        for (from, term) in self.terms.iter().enumerate() {
            for name in &term.related {
                if let Some(to) = self.resolve(from, name) {
                    links.insert((from.min(to), from.max(to)));
                }
            }
        }
        links
    }

    pub fn position(&self, id: &TermId) -> Option<usize> {
        self.terms.iter().position(|term| term.id == *id)
    }

    pub fn map(&self, shown: &[usize], focus: Option<usize>, theme: &Theme) -> Map {
        let shown: BTreeSet<_> = shown.iter().copied().chain(focus).collect();
        let links = self.links();
        let mut near: HashMap<usize, Vec<usize>> = HashMap::new();
        for &(from, to) in &links {
            if focus.is_some() || (shown.contains(&from) && shown.contains(&to)) {
                near.entry(from).or_default().push(to);
                near.entry(to).or_default().push(from);
            }
        }
        let mut hubs: Vec<_> = match focus {
            Some(focus) => vec![focus],
            None => near.keys().copied().collect(),
        };
        hubs.sort_by_key(|hub| (std::cmp::Reverse(near.get(hub).map_or(0, Vec::len)), *hub));
        let mut places: HashMap<usize, (usize, usize)> = HashMap::new();
        let mut group = 0;
        for hub in hubs {
            if places.contains_key(&hub) {
                continue;
            }
            places.insert(hub, (group, 0));
            let mut pending = VecDeque::from([(hub, 0)]);
            while let Some((term, reach)) = pending.pop_front() {
                if focus.is_some() && reach == FOCUS_REACH {
                    continue;
                }
                for &next in near.get(&term).into_iter().flatten() {
                    if let Entry::Vacant(place) = places.entry(next) {
                        place.insert((group, (reach + 1).min(MAX_COLUMN)));
                        pending.push_back((next, reach + 1));
                    }
                }
            }
            group += 1;
        }
        let mut order: Vec<_> = places.into_iter().collect();
        order.sort_by_key(|&(term, place)| (place, term));
        let dots: HashMap<_, _> = order
            .iter()
            .enumerate()
            .map(|(dot, &(term, _))| (term, dot))
            .collect();
        let column = |term: usize| order[dots[&term]].1.1;
        let lines = links
            .iter()
            .filter(|(from, to)| dots.contains_key(from) && dots.contains_key(to))
            .map(|&(from, to)| {
                let (from, to) = match column(from) <= column(to) {
                    true => (from, to),
                    false => (to, from),
                };
                Line {
                    from: dots[&from],
                    to: dots[&to],
                    color: match self.scopes[from] == self.scopes[to] {
                        true => theme.text_dim,
                        false => theme.accent2,
                    },
                    is_dashed: self.scopes[from] != self.scopes[to],
                    is_mutual: false,
                    label: String::new(),
                }
            })
            .collect();
        let terms = order.iter().map(|&(term, _)| self.terms[term].id.clone());
        Map {
            terms: terms.collect(),
            chart: Chart {
                dots: order
                    .iter()
                    .map(|&(term, (group, column))| Dot {
                        title: self.terms[term].label.clone(),
                        detail: self.terms[term].definition.clone(),
                        icon: IconKind::Term,
                        color: scope_color(&self.scopes[term], theme),
                        group,
                        column,
                        mark: None,
                    })
                    .collect(),
                lines,
                column_gap: 56.0,
            },
        }
    }
}
