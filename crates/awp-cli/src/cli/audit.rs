use super::{Args, Result, View, Workspace, Write, bail};
use crate::scope::Selection;
use awp_core::{
    AnyEntityId, AuditCategory, AuditFinding, AuditReport, AuditSeverity, Scope, WorkspaceSnapshot,
    today_utc, valid_review_date,
};
use awp_workspace::audit_workspace;

#[derive(Args)]
pub(super) struct Audit {
    #[command(flatten)]
    workspace: Workspace,
    #[command(flatten)]
    view: View,
    #[arg(long, value_parser = category, help = "workspace, lineage, policy, orphan, conflict, staleness or harness. Repeat to combine categories. Workspace errors always appear.")]
    category: Vec<AuditCategory>,
    #[arg(long, value_name = "YYYY-MM-DD", value_parser = date, help = "Override today's UTC date")]
    today: Option<String>,
    #[arg(long, help = "Fail on warnings as well as errors")]
    strict: bool,
}

fn category(value: &str) -> Result<AuditCategory, String> {
    serde_json::from_value(serde_json::Value::String(value.to_lowercase()))
        .map_err(|error| error.to_string())
}

fn date(value: &str) -> Result<String, String> {
    valid_review_date(value)
        .then(|| value.to_owned())
        .ok_or_else(|| "Use a valid YYYY-MM-DD date".into())
}

fn selected(scope: &Selection, s: &WorkspaceSnapshot, finding: &AuditFinding) -> bool {
    if let Some(receiver) = &finding.receiver {
        let included = scope.profiles.iter().any(|id| id.as_str() == receiver)
            || scope.scopes.iter().any(|s| match s {
                Scope::Project(id) => id.as_str() == receiver,
                Scope::Loadout(id) => id.as_str() == receiver,
                Scope::Adviser(id) => id.as_str() == receiver,
                _ => false,
            });
        if included || !scope.scopes.contains(&Scope::Global) {
            return included;
        }
    }
    if finding
        .span
        .as_ref()
        .is_some_and(|span| scope.files.contains(&span.file))
    {
        return true;
    }
    let Some(id) = &finding.entity_id else {
        return false;
    };
    if s.symbol(id)
        .is_some_and(|info| scope.holds(info) || scope.scopes.contains(&info.scope))
    {
        return true;
    }
    let AnyEntityId::Policy(key) = id else {
        return false;
    };
    s.policy(key).is_some_and(|p| {
        p.shared_in_loadouts
            .iter()
            .any(|loadout| scope.scopes.contains(&Scope::Loadout(loadout.clone())))
    })
}

impl Audit {
    pub(super) fn run(self, out: &mut impl Write) -> Result<()> {
        let snapshot = self.workspace.input().load()?;
        let scopes = &self.view.scopes.chosen;
        let selection = Selection::audit(scopes, &snapshot)
            .map_err(|error| clap::Error::raw(clap::error::ErrorKind::InvalidValue, error))?;
        let mut report = audit_workspace(&snapshot, &self.today.unwrap_or_else(today_utc));
        report.filters.categories = self.category;
        report.filters.scopes = scopes.iter().map(|s| s.label()).collect();
        report.filters.strict = self.strict;
        report.findings.retain(|f| {
            f.category == AuditCategory::Workspace
                || (report.filters.categories.is_empty()
                    || report.filters.categories.contains(&f.category))
                    && selection
                        .as_ref()
                        .is_none_or(|scope| selected(scope, &snapshot, f))
        });
        if self.view.json {
            serde_json::to_writer_pretty(&mut *out, &report)?;
            writeln!(out)?;
        } else {
            print(out, &report)?;
        }
        if report.fails(self.strict) {
            bail!("Audit failed");
        }
        Ok(())
    }
}

fn print(out: &mut impl Write, report: &AuditReport) -> Result<()> {
    for group in report.findings.chunk_by(|a, b| a.category == b.category) {
        writeln!(out, "{:?} ({})", group[0].category, group.len())?;
        for finding in group {
            write!(out, "  {:?}", finding.severity)?;
            if let Some(span) = &finding.span {
                write!(out, " {}:{}:{}", span.file, span.start_line, span.start_col)?;
            }
            if let Some(id) = &finding.entity_id {
                write!(out, " [{id}]")?;
            }
            if let Some(receiver) = &finding.receiver {
                write!(out, " receiver={receiver}")?;
            }
            if let Some(harness) = &finding.harness {
                write!(out, " harness={harness}")?;
            }
            writeln!(out, "  {}", finding.message)?;
            if let Some(chain) = &finding.lineage {
                let path = chain.path.iter().map(|id| id.as_str()).collect::<Vec<_>>();
                writeln!(out, "    {}", path.join(" → "))?;
            }
            writeln!(out, "    {}", finding.why)?;
            writeln!(out, "    {}", finding.remediation)?;
        }
        writeln!(out)?;
    }
    let count = |severity| {
        report
            .findings
            .iter()
            .filter(|f| f.severity == severity)
            .count()
    };
    writeln!(
        out,
        "Audit {}  {} errors, {} warnings, {} informational",
        report.today_iso,
        count(AuditSeverity::Error),
        count(AuditSeverity::Warning),
        count(AuditSeverity::Info)
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn call(args: &[&str]) -> (String, bool) {
        let argv: Vec<_> = ["awp", "audit"]
            .into_iter()
            .chain(args.iter().copied())
            .map(str::to_owned)
            .collect();
        let mut out = Vec::new();
        let result = super::super::run(&argv, &mut out);
        (String::from_utf8(out).unwrap(), result.is_ok())
    }

    #[test]
    fn examples_succeed_and_strict_only_fails_on_selected_findings() {
        let starter = "../../examples/starter";
        let manifest = "../../examples/delivery.yaml";
        for path in [starter, manifest] {
            let (text, success) = call(&[path, "--today", "2026-12-30"]);
            assert!(success && text.contains("0 errors"), "{text}");
            assert!(text.contains("Staleness ("));
            assert!(!call(&[path, "--strict"]).1);
            assert!(call(&[path, "--strict", "--category", "lineage"]).1);
        }
        let (text, success) = call(&[
            manifest,
            "--json",
            "--category",
            "staleness",
            "--today",
            "2027-04-02",
        ]);
        let report: AuditReport = serde_json::from_str(&text).unwrap();
        assert!(success);
        assert_eq!(report.today_iso, "2027-04-02");
        assert!(
            report
                .findings
                .iter()
                .all(|f| f.category == AuditCategory::Staleness)
        );
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.message.contains("archive-notes"))
        );
        let (text, ok) = call(&[
            manifest,
            "--category",
            "policy",
            "--scope",
            "loadout:review",
        ]);
        assert!(ok && text.contains("cite-reviewed-sources"), "{text}");
        let (json, ok) = call(&[manifest, "--json", "--category", "harness"]);
        assert!(ok);
        let report: AuditReport = serde_json::from_str(&json).unwrap();
        assert!(report.findings.iter().any(|f| {
            f.receiver.as_deref() == Some("writing#profile:everyday")
                && f.harness.as_deref() == Some("a")
                && f.message.contains("review-draft")
                && f.message.contains("drifted")
        }));
        assert!(!call(&[starter, "--today", "2026-02-29"]).1);
        assert!(!call(&[starter, "--category", "unknown"]).1);
        assert!(!call(&[starter, "--scope", "loadout:absent"]).1);
    }

    #[test]
    fn json_survives_errors_and_scope_filtering_preserves_external_evidence() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_str().unwrap();
        fs::write(
            dir.path().join("base.awp"),
            "module base\npremise Old \"Old.\" { status falsified }",
        )
        .unwrap();
        fs::write(dir.path().join("client.awp"), "module client\nskill Report : rule { trigger \"Report.\" }\nloadout Desk { include Report }\ndecision Use { title \"Use\" status accepted serves base.Old }").unwrap();
        let (json, success) = call(&[path, "--scope", "loadout:desk", "--json"]);
        let report: AuditReport = serde_json::from_str(&json).unwrap();
        assert!(!success);
        assert_eq!(report.findings.len(), 1);
        let f = &report.findings[0];
        assert_eq!(f.severity, AuditSeverity::Error);
        assert_eq!(f.span.as_ref().unwrap().file.as_str(), "client.awp");
        assert_eq!(
            f.lineage.as_ref().unwrap().path[1].as_str(),
            "base#premise:old"
        );
        assert!(call(&[path, "--scope", "global"]).1);
    }

    #[test]
    fn syntax_errors_survive_scope_and_category_filters() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("broken.awp"), "module broken\nskill").unwrap();
        let (json, ok) = call(&[
            root.path().to_str().unwrap(),
            "--json",
            "--scope",
            "global",
            "--category",
            "orphan",
        ]);
        assert!(!ok);
        let report: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(report["findings"][0]["span"]["file"], "broken.awp");
        assert_eq!(report["findings"][0]["severity"], "error");
    }

    #[test]
    fn scoped_projects_and_profiles_include_nested_loadout_policies() {
        let root = tempfile::tempdir().unwrap();
        for (path, data) in [
            (
                "sources.yaml",
                r#"{"version":1,"name":"Tools","cache_dir":"cache","sources":[{"id":"local","kind":"local","label":"Local","path":"data","layout":{"marketplace_root":".","projects_dir":"projects","awp_roots":["."]}}]}"#,
            ),
            ("data/catalog/catalog.json", r#"{"assets":[]}"#),
            (
                "data/catalog/policy.json",
                r#"{"profiles":[{"id":"desk","members":[{"kind":"loadout","ref":"outer"}]}]}"#,
            ),
            (
                "data/catalog/loadouts/outer/.awp/loadout.json",
                r#"{"loadout":{"members":[{"kind":"loadout","ref":"inner"}]}}"#,
            ),
            (
                "data/catalog/loadouts/inner/.awp/loadout.json",
                r#"{"loadout":{"policies":["checks"],"members":[]}}"#,
            ),
            (
                "data/projects/bound/marketplace.json",
                r#"{"project":{"name":"Bound"},"profiles":["desk"]}"#,
            ),
            (
                "data/projects/direct/marketplace.json",
                r#"{"project":{"name":"Direct"},"members":[{"kind":"loadout","ref":"outer"}]}"#,
            ),
            (
                "data/policies/checks.yaml",
                "rules:\n  - {id: publish, description: Test}",
            ),
        ] {
            let file = root.path().join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, data).unwrap();
        }
        let manifest = root.path().join("sources.yaml");
        for scope in [
            "project:direct",
            "project:bound",
            "profile:desk",
            "loadout:outer",
        ] {
            let (json, ok) = call(&[
                manifest.to_str().unwrap(),
                "--scope",
                scope,
                "--category",
                "orphan",
                "--category",
                "policy",
                "--json",
            ]);
            assert!(ok, "{scope} {json}");
            let report: serde_json::Value = serde_json::from_str(&json).unwrap();
            assert_eq!(report["schema_version"], 1);
            assert_eq!(
                report["filters"]["categories"],
                serde_json::json!(["orphan", "policy"])
            );
            assert_eq!(report["filters"]["scopes"][0], scope);
            assert_eq!(
                report["findings"][0]["rule_id"], "publish",
                "{scope} {json}"
            );
        }
    }
}
