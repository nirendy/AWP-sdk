use super::{Entry, Space, revision};
use crate::{RemoteSourceSpec, ToolOverrides, command, publish::Change};
use anyhow::{Context, Result, ensure};
use awp_core::{PublishMode, PublishResult, SourceOrigin};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::BTreeMap, path::Path, process::Command};

#[derive(Deserialize)]
struct Ticket {
    id: String,
    #[serde(default)]
    before: Value,
}

#[derive(Deserialize)]
struct Receipt {
    id: String,
    state: String,
    after: BTreeMap<String, String>,
    commit: Option<String>,
}

impl Space<'_> {
    fn verify(&self, change: &Change<'_>, expected: &str) -> Result<Option<String>> {
        let path = change.relative;
        let SourceOrigin::SilverBullet {
            revision: loaded, ..
        } = &change.file.origin
        else {
            anyhow::bail!("Missing SilverBullet origin for {path}");
        };
        let current = self.query(&mut self.command("read", path))?;
        let actual = current.as_ref().map(revision).transpose()?;
        match actual {
            Some(rev) => {
                let unquoted = rev.strip_prefix('"').and_then(|s| s.strip_suffix('"'));
                ensure!(
                    expected != "absent" && (rev == expected || unquoted == Some(expected)),
                    "Ticket revision mismatch for {path}"
                );
            }
            None => ensure!(expected == "absent", "Missing remote file {path}"),
        }
        ensure!(
            loaded.as_deref() == actual,
            "Loaded revision mismatch for {path}"
        );
        Ok(actual.map(str::to_owned))
    }

    fn save(&self, change: &Change<'_>, previous: Option<&str>) -> Result<Entry> {
        let mut cmd = self.command("write", change.relative);
        if let Some(rev) = previous {
            cmd.args(["--revision", rev]);
        } else {
            cmd.arg("--create");
        }
        let content = change.file.content.as_bytes();
        let output = command::pipe(cmd.arg("--json"), content)?;
        let saved: Value = serde_json::from_slice(&output.stdout)?;
        Ok(Entry {
            size: content.len() as u64,
            last_modified: saved
                .get("lastModified")
                .or_else(|| saved.get("last_modified"))
                .cloned()
                .unwrap_or_default(),
            revision: revision(&saved)?.to_owned(),
        })
    }
}

pub(crate) fn publish(
    spec: &RemoteSourceSpec,
    root: &Path,
    changes: &[Change<'_>],
    message: &str,
    tools: &ToolOverrides,
) -> Result<PublishResult> {
    let RemoteSourceSpec::SilverBullet { commit_prefix, .. } = spec else {
        anyhow::bail!("Expected a SilverBullet source");
    };
    let space = Space::new(spec, root, tools)?;
    let mut index = space.index()?.unwrap_or_default();
    let bin = &tools.vault_commit;
    let paths: Vec<_> = changes
        .iter()
        .map(|change| format!("{commit_prefix}{}", change.relative))
        .collect();
    let begin = command::run(Command::new(bin).args(["begin", "--"]).args(&paths))?;
    let ticket: Ticket = serde_json::from_slice(&begin.stdout).context("Invalid vault ticket")?;
    let mut after = BTreeMap::new();
    let finish = || -> Result<PublishResult> {
        ensure!(
            !ticket.id.trim().is_empty()
                && !ticket.id.starts_with('-')
                && !ticket.id.contains(char::is_control),
            "Invalid vault ticket ID"
        );
        let verified = changes
            .iter()
            .zip(&paths)
            .map(|(change, path)| {
                let expected = ticket.before[path]
                    .as_str()
                    .with_context(|| format!("Ticket missing {path}"))?;
                space
                    .verify(change, expected)
                    .with_context(|| format!("Cannot verify {path}"))
            })
            .collect::<Result<Vec<_>>>()?;
        let mut submit = Command::new(bin);
        submit.args(["submit", &ticket.id, "-m", message]);
        for ((change, path), rev) in changes.iter().zip(&paths).zip(verified) {
            let entry = space
                .save(change, rev.as_deref())
                .with_context(|| format!("Cannot write {path}"))?;
            submit
                .arg("--after")
                .arg(format!("{path}={}", entry.revision));
            after.insert(path.clone(), entry.revision.clone());
            index.insert(change.relative.to_owned(), entry);
        }
        let output = command::run(&mut submit).context("Submission failed")?;
        let receipt: Receipt =
            serde_json::from_slice(&output.stdout).context("Invalid submit receipt")?;
        ensure!(receipt.id == ticket.id, "Receipt has a different ticket ID");
        ensure!(receipt.state == "committed", "Ticket was not committed");
        ensure!(
            receipt.after == after,
            "Receipt paths or revisions differ from the submitted changes"
        );
        let updates = changes
            .iter()
            .map(|change| (change.relative, change.file.content.as_bytes()))
            .collect();
        space
            .store(index, updates)
            .context("Ticket committed but cache update failed. Sync again.")?;
        Ok(PublishResult {
            mode: PublishMode::VaultCommit,
            commit: receipt.commit,
            pr_url: None,
            branch: None,
            files: changes
                .iter()
                .map(|change| change.relative.to_owned())
                .collect(),
        })
    };
    finish().map_err(|error| {
        let completed = after
            .iter()
            .map(|(path, rev)| format!("{path}={rev}"))
            .collect::<Vec<_>>()
            .join(", ");
        anyhow::anyhow!(
            "Check ticket {} before retrying. Completed writes [{completed}]. {error:#}",
            ticket.id
        )
    })
}
