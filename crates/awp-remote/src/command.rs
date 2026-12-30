use anyhow::{Context, Result, ensure};
use std::{
    io::Write,
    path::PathBuf,
    process::{Command, Output, Stdio},
};

#[derive(Clone, Debug)]
pub struct ToolOverrides {
    pub sb: PathBuf,
    pub vault_commit: PathBuf,
    pub fj: PathBuf,
    pub gh: PathBuf,
    pub check_command: Option<Vec<String>>,
}

impl Default for ToolOverrides {
    fn default() -> Self {
        Self {
            sb: "sb".into(),
            vault_commit: "vault-commit".into(),
            fj: "fj".into(),
            gh: "gh".into(),
            check_command: None,
        }
    }
}

pub(crate) fn run(cmd: &mut Command) -> Result<Output> {
    let output = cmd
        .output()
        .with_context(|| format!("Cannot run {}", cmd.get_program().to_string_lossy()))?;
    checked(cmd, output)
}

pub(crate) fn checked(cmd: &Command, output: Output) -> Result<Output> {
    ensure!(
        output.status.success(),
        "{} failed ({}): {}",
        cmd.get_program().to_string_lossy(),
        output.status,
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(output)
}

pub(crate) fn pipe(cmd: &mut Command, bytes: &[u8]) -> Result<Output> {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().context("Missing input pipe")?;
    std::thread::scope(|scope| {
        let sender = scope.spawn(move || input.write_all(bytes));
        let output = checked(cmd, child.wait_with_output()?)?;
        sender.join().ok().context("Input writer failed")??;
        Ok(output)
    })
}
