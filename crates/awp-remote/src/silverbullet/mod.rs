mod cache;
mod inventory;
mod publish;

use crate::{RemoteSourceSpec, ToolOverrides, command, disk};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path, process::Command};

pub(crate) use cache::current;
pub(crate) use publish::publish;

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Entry {
    size: u64,
    #[serde(default, alias = "lastModified")]
    last_modified: Value,
    pub(crate) revision: String,
}

type Index = BTreeMap<String, Entry>;

struct Space<'a> {
    name: &'a str,
    executable: &'a Path,
    root: &'a Path,
    cache: &'a Path,
}

impl<'a> Space<'a> {
    fn new(spec: &'a RemoteSourceSpec, root: &'a Path, tools: &'a ToolOverrides) -> Result<Self> {
        let RemoteSourceSpec::SilverBullet { space, .. } = spec else {
            anyhow::bail!("Expected a SilverBullet source");
        };
        let cache = root.parent().context("Missing cache directory")?;
        let identity = disk::target(cache, "space")?;
        if identity.try_exists()? {
            ensure!(
                fs::read_to_string(identity)? == *space,
                "Cache belongs to another SilverBullet space"
            );
        }
        Ok(Self {
            name: space,
            executable: &tools.sb,
            root,
            cache,
        })
    }

    fn command(&self, action: &str, path: &str) -> Command {
        let mut cmd = Command::new(self.executable);
        cmd.args(["-s", self.name, "fs", action, path]);
        cmd
    }

    fn query(&self, cmd: &mut Command) -> Result<Option<Value>> {
        let output = cmd
            .arg("--json")
            .output()
            .with_context(|| format!("Cannot run {}", self.executable.display()))?;
        if !output.status.success() {
            for stream in [&output.stderr, &output.stdout] {
                if serde_json::from_slice::<Value>(stream)
                    .is_ok_and(|err| err["error"]["code"] == "not_found")
                {
                    return Ok(None);
                }
            }
        }
        Ok(Some(serde_json::from_slice(
            &command::checked(cmd, output)?.stdout,
        )?))
    }
}

fn revision(response: &Value) -> Result<&str> {
    response["revision"]
        .as_str()
        .filter(|rev| {
            !rev.trim().is_empty()
                && !rev.starts_with('-')
                && *rev != "absent"
                && !rev.contains(char::is_control)
        })
        .context("Missing or invalid SilverBullet revision")
}

pub(crate) fn cached(spec: &RemoteSourceSpec, root: &Path) -> Result<Option<Index>> {
    Space::new(spec, root, &ToolOverrides::default())?.index()
}

pub(crate) fn sync(spec: &RemoteSourceSpec, root: &Path, tools: &ToolOverrides) -> Result<()> {
    let RemoteSourceSpec::SilverBullet { layout, globs, .. } = spec else {
        anyhow::bail!("Expected a SilverBullet source");
    };
    Space::new(spec, root, tools)?.refresh(layout, globs)
}
