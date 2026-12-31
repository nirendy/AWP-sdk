use super::delivery::{Finding, delivery_findings};
use super::{Session, ruling};
use crate::memo::{Memo, Stamp};
use awp_core::{
    AnyEntityId, DiffLine, GlossaryUsage, InstructionSurface, OverlapRuling, RelationIndex, Span,
    SurfaceFinding, SurfaceReport, WorkspaceSnapshot,
};
use awp_workspace::ProjectGraph;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default)]
pub struct Insights {
    pub findings: Vec<Finding>,
    pub surfaces: SurfaceReport,
    pub relations: RelationIndex,
    pub graph: ProjectGraph,
}

impl Insights {
    pub fn of(snapshot: &WorkspaceSnapshot) -> Self {
        Self {
            findings: delivery_findings(snapshot),
            surfaces: awp_workspace::analyze_surfaces(snapshot),
            relations: awp_workspace::relation_index(snapshot),
            graph: awp_workspace::project_graph(snapshot),
        }
    }
}

pub type Compared = Memo<(Stamp, SurfaceFinding), Vec<DiffLine>>;

fn text<'a>(snapshot: &'a WorkspaceSnapshot, surface: &InstructionSurface) -> Option<&'a str> {
    let mut skills = snapshot.skills.iter();
    let skill = skills.find(|item| item.id.as_str() == surface.id);
    let built = skill.filter(|item| !item.span.file.as_str().ends_with("SKILL.md"));
    if let Some(built) = built.and_then(|item| snapshot.compiled_skill(&item.id)) {
        return Some(&built.markdown);
    }
    let file = snapshot.file(surface.file.as_ref()?)?;
    Some(&file.content)
}

impl Session {
    pub fn surfaces(&self) -> &SurfaceReport {
        &self.insights.surfaces
    }

    pub fn relations(&self) -> &RelationIndex {
        &self.insights.relations
    }

    pub fn findings(&self) -> &[Finding] {
        &self.insights.findings
    }

    pub fn surface(&self, id: &str) -> Option<&InstructionSurface> {
        let mut surfaces = self.insights.surfaces.surfaces.iter();
        surfaces.find(|item| item.id == id)
    }

    pub fn compare<'a>(
        &self,
        compared: &'a mut Compared,
        finding: Option<&SurfaceFinding>,
    ) -> &'a [DiffLine] {
        let Some(finding) = finding else {
            return &[];
        };
        compared.get((self.stamp, finding.clone()), || {
            let text_of = |id: &str| text(&self.snapshot, self.surface(id)?);
            let right = finding.right.as_deref().and_then(text_of);
            match (text_of(&finding.left), right) {
                (Some(left), Some(right)) => awp_remote::diff_lines(left, right).0,
                _ => Vec::new(),
            }
        })
    }

    pub fn ruling_problem(&self) -> Option<&'static str> {
        match &self.manifest {
            Some(_) => ruling::problem(&self.location),
            None => Some(awp_ui::tr_relations!(rule_needs_file)),
        }
    }

    pub fn rule(&mut self, ruling: &OverlapRuling) -> Result<(), String> {
        if let Some(problem) = self.ruling_problem() {
            return Err(problem.to_owned());
        }
        let opened = self.manifest_text.as_deref().unwrap_or_default();
        let ruling::Saved { rulings, text } = ruling::save(&self.location, opened, ruling)?;
        self.manifest_text = Some(text);
        self.settle();
        if let Some(manifest) = &mut self.manifest {
            manifest.overlap_rulings.clone_from(&rulings);
        }
        let mut next = self.snapshot.clone();
        next.overlap_rulings = rulings;
        self.replace(next);
        self.insights.surfaces = awp_workspace::analyze_surfaces(&self.snapshot);
        Ok(())
    }

    pub fn references(&self, id: &AnyEntityId) -> Vec<Span> {
        awp_workspace::find_references(&self.snapshot, id, false)
    }

    pub fn other_references(&self, id: &AnyEntityId) -> Vec<GlossaryUsage> {
        let edges = self.insights.relations.used_by(id).iter();
        let known: BTreeSet<_> = edges.map(|edge| &edge.from).collect();
        let usages = self.references(id).into_iter().map(|span| GlossaryUsage {
            source: self.enclosing(&span).map(|symbol| symbol.id.clone()),
            span,
            text: String::new(),
        });
        let is_new = |usage: &GlossaryUsage| {
            let source = usage.source.as_ref();
            source.is_none_or(|source| source != id && !known.contains(source))
        };
        usages.filter(is_new).collect()
    }
}
