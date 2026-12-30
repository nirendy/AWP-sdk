use super::*;
use std::cell::Cell;

fn surface(id: &str, owner: &str) -> InstructionSurface {
    InstructionSurface {
        id: id.into(),
        name: id.to_uppercase(),
        owner: owner.into(),
        ..Default::default()
    }
}

fn report() -> SurfaceReport {
    let topic = || vec!["tone".to_owned()];
    let mut report = SurfaceReport {
        surfaces: vec![
            InstructionSurface {
                uses: topic(),
                ..surface("open", "press")
            },
            InstructionSurface {
                defines: topic(),
                ..surface("closed", "press")
            },
        ],
        ..Default::default()
    };
    let owners = report.matrix.entry("tone".into()).or_default();
    let roles = [Responsibility::Defines, Responsibility::Uses];
    owners.insert("press".into(), roles.into());
    report
}

fn texts(report: &SurfaceReport, shown: &dyn Fn(&InstructionSurface) -> bool) -> Vec<String> {
    let snapshot = WorkspaceSnapshot::default();
    let mut state = SurfacesState::default();
    let surfaces = Surfaces::new(report, shown);
    let page = SurfacesPage {
        snapshot: &snapshot,
        report,
        surfaces: &surfaces,
        compared: &[],
        problem: None,
        is_focused: true,
    };
    let show = |ui: &mut Ui, theme: &Theme| surfaces_view(ui, &page, &[], &mut state, theme);
    Stage::new().texts(show)
}

#[test]
fn a_hidden_surface_adds_no_role_to_the_responsibility_matrix() {
    let report = report();
    let all = texts(&report, &|_| true);
    let defines = tr_relations!(cell_defines).to_owned();
    let uses = tr_relations!(cell_uses).to_owned();
    assert!(all.contains(&defines) && all.contains(&uses));
    let filtered = texts(&report, &|item| item.id == "open");
    assert!(filtered.contains(&uses) && !filtered.contains(&defines));
}

#[test]
fn a_page_with_many_findings_asks_about_each_surface_once() {
    let mut report = report();
    let finding = |topic: usize| SurfaceFinding {
        kind: SurfaceFindingKind::OverlapCandidate,
        left: "open".into(),
        right: Some("closed".into()),
        topic: Some(topic.to_string()),
    };
    report.findings = (0..5).map(finding).collect();
    let asked = Cell::new(0);
    let texts = texts(&report, &|_| {
        asked.set(asked.get() + 1);
        true
    });
    assert_eq!(asked.get(), report.surfaces.len());
    let pair = format!(tr_relations!(pair_fmt), left = "OPEN", right = "CLOSED");
    assert!(texts.iter().any(|text| text.contains(&pair)), "{texts:?}");
}
