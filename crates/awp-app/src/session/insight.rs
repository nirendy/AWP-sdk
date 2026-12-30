use super::delivery::{Finding, delivery_findings};
use super::{Session, ruling};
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

pub struct Compared {
    revision: u64,
    finding: SurfaceFinding,
    lines: Vec<DiffLine>,
}

impl Compared {
    pub fn lines(&self) -> &[DiffLine] {
        &self.lines
    }
}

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

    pub fn compare(
        &self,
        known: Option<Compared>,
        finding: Option<&SurfaceFinding>,
    ) -> Option<Compared> {
        let finding = finding?;
        let is_known =
            |known: &Compared| known.revision == self.revision && known.finding == *finding;
        if let Some(known) = known.filter(is_known) {
            return Some(known);
        }
        let text_of = |id: &str| {
            let mut surfaces = self.insights.surfaces.surfaces.iter();
            text(&self.snapshot, surfaces.find(|item| item.id == id)?)
        };
        let right = finding.right.as_deref().and_then(text_of);
        let lines = match (text_of(&finding.left), right) {
            (Some(left), Some(right)) => awp_remote::diff_lines(left, right).0,
            _ => Vec::new(),
        };
        Some(Compared {
            revision: self.revision,
            finding: finding.clone(),
            lines,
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
