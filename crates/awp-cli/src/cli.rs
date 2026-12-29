use crate::{commands, lsp::run_lsp_stdio};
use anyhow::{Result, anyhow, bail};
use awp_workspace::LoadOptions;
use clap::{Args, Parser, Subcommand};
use std::{
    io::{Write, stdout},
    path::PathBuf,
};

#[derive(Parser)]
#[command(
    name = "awp",
    version,
    about = "Check, compile and trace AWP workspaces",
    disable_help_subcommand = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Report errors and warnings")]
    Check {
        #[command(flatten)]
        workspace: Workspace,
        #[arg(long, help = "Print JSON")]
        json: bool,
    },
    #[command(about = "Write each SKILL.md and graph.json")]
    Compile {
        #[command(flatten)]
        workspace: Workspace,
        #[arg(long, value_name = "DIR", help = "Output directory")]
        out: PathBuf,
        #[arg(long, help = "Compare the output with the source. Write nothing.")]
        check_drift: bool,
    },
    #[command(about = "Print the lineage graph as JSON")]
    Graph {
        #[command(flatten)]
        workspace: Workspace,
    },
    #[command(
        about = "Show what depends on a premise",
        override_usage = "awp what-if [OPTIONS] [ROOT] <PREMISE>"
    )]
    WhatIf {
        #[arg(required = true, num_args = 1..=2, value_name = "ROOT PREMISE", help = "Workspace root (default: .), then the premise name or ID")]
        target: Vec<String>,
        #[command(flatten)]
        vault: Vault,
        #[arg(long, help = "Print JSON")]
        json: bool,
    },
    #[command(about = "Show token budgets and grades")]
    Measure {
        #[command(flatten)]
        workspace: Workspace,
        #[arg(long, help = "Print JSON")]
        json: bool,
    },
    #[command(
        about = "List the declaration and references of a symbol",
        override_usage = "awp refs [OPTIONS] [ROOT] <SYMBOL>"
    )]
    Refs {
        #[arg(required = true, num_args = 1..=2, value_name = "ROOT SYMBOL", help = "Workspace root (default: .), then the symbol name or ID")]
        target: Vec<String>,
        #[command(flatten)]
        vault: Vault,
        #[arg(long, help = "Print JSON")]
        json: bool,
    },
    #[command(
        about = "Preview or apply a rename",
        override_usage = "awp rename [OPTIONS] [ROOT] <SYMBOL> <NEW_NAME>"
    )]
    Rename {
        #[arg(required = true, num_args = 2..=3, value_name = "ROOT SYMBOL NEW_NAME", help = "Workspace root (default: .), the symbol name or ID, then the new name")]
        target: Vec<String>,
        #[command(flatten)]
        vault: Vault,
        #[arg(long, help = "Write the changes")]
        apply: bool,
    },
    #[command(about = "Run the Language Server on stdin and stdout")]
    Lsp,
}

#[derive(Args)]
struct Workspace {
    #[arg(default_value = ".", help = "Workspace root")]
    root: PathBuf,
    #[command(flatten)]
    vault: Vault,
}

#[derive(Args)]
struct Vault {
    #[arg(
        long = "vault",
        value_name = "DIR",
        help = "Import YAML records. They stay read-only."
    )]
    path: Option<PathBuf>,
}

impl Workspace {
    fn options(self) -> LoadOptions {
        self.vault.options(self.root)
    }
}

impl Vault {
    fn options(self, root: impl Into<PathBuf>) -> LoadOptions {
        LoadOptions {
            root: root.into(),
            vault: self.path,
        }
    }
}

pub fn try_run_cli_from_args(args: &[String]) -> Option<Result<()>> {
    match args.get(1)?.as_str() {
        "check" | "compile" | "graph" | "what-if" | "measure" | "refs" | "rename" | "lsp"
        | "--help" | "-h" | "--version" | "-V" => Some(run(args, &mut stdout().lock())),
        _ => None,
    }
}

fn run(args: &[String], out: &mut impl Write) -> Result<()> {
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(error) if error.use_stderr() => {
            let message = error.to_string();
            bail!("{}", message.trim_start_matches("error: ").trim_end());
        }
        Err(help) => {
            write!(out, "{help}")?;
            return Ok(());
        }
    };
    match cli.command {
        Command::Check { workspace, json } => commands::check(&workspace.options(), json, out),
        Command::Compile {
            workspace,
            out: directory,
            check_drift,
        } => {
            if check_drift {
                commands::drift(&workspace.options(), &directory, out)
            } else {
                commands::compile(&workspace.options(), &directory, out)
            }
        }
        Command::Graph { workspace } => commands::graph(&workspace.options(), out),
        Command::WhatIf {
            target,
            vault,
            json,
        } => {
            let (root, [premise]) = rooted(target)?;
            commands::what_if(&vault.options(root), &premise, json, out)
        }
        Command::Measure { workspace, json } => commands::measure(&workspace.options(), json, out),
        Command::Refs {
            target,
            vault,
            json,
        } => {
            let (root, [symbol]) = rooted(target)?;
            commands::refs(&vault.options(root), &symbol, json, out)
        }
        Command::Rename {
            target,
            vault,
            apply,
        } => {
            let (root, [symbol, name]) = rooted(target)?;
            commands::rename(&vault.options(root), &symbol, &name, apply, out)
        }
        Command::Lsp => run_lsp_stdio(),
    }
}

fn rooted<const N: usize>(mut values: Vec<String>) -> Result<(String, [String; N])> {
    let root = if values.len() > N {
        values.remove(0)
    } else {
        ".".to_owned()
    };
    let values = values
        .try_into()
        .map_err(|_| anyhow!("Expected {N} values after the workspace root"))?;
    Ok((root, values))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const RULES: &str = "module rules\npremise Drift \"Notes go stale.\" { when_false \"Notes never change.\" }\npremise Speed \"Readers hurry.\" { when_false \"Readers wait.\" }\nprinciple Check from Drift { rule \"Check the notes.\" }\nprinciple Trim from any Drift, Speed { rule \"Trim the notes.\" }\n";
    const GUIDE: &str = "module guide\nskill Check : prompt { trigger \"Check\" body \"Check it.\" }\nskill Review : rule { trigger \"Review\" use rules.Check }\n";

    fn call(args: &[&str]) -> (String, Result<()>) {
        let args: Vec<_> = ["awp"]
            .iter()
            .chain(args)
            .map(|arg| (*arg).to_owned())
            .collect();
        let mut out = Vec::new();
        let result = run(&args, &mut out);
        (String::from_utf8(out).unwrap(), result)
    }

    fn workspace() -> (tempfile::TempDir, String) {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("rules.awp"), RULES).unwrap();
        fs::write(root.path().join("guide.awp"), GUIDE).unwrap();
        let path = root.path().to_str().unwrap().to_owned();
        (root, path)
    }

    #[test]
    fn only_known_commands_replace_the_window() {
        let dispatched = |args: &[&str]| {
            let args: Vec<_> = args.iter().map(|arg| (*arg).to_owned()).collect();
            try_run_cli_from_args(&args).is_some()
        };
        assert!(!dispatched(&["awp"]));
        assert!(!dispatched(&["awp", "some/folder"]));
        assert!(!dispatched(&["awp", "--unknown"]));
        assert!(dispatched(&["awp", "--version"]));
        assert!(dispatched(&["awp", "what-if"]));
    }

    #[test]
    fn check_fails_on_errors_and_keeps_json_readable() {
        let (root, path) = workspace();
        let (text, result) = call(&["check", &path]);
        assert!(result.is_ok());
        assert_eq!(text, "2 files, 0 errors, 0 warnings\n");
        fs::write(root.path().join("bad.awp"), "module bad\nskill").unwrap();
        let (text, result) = call(&["check", &path]);
        assert!(result.is_err());
        assert!(text.starts_with("bad.awp:2:6 error: "), "{text}");
        let (text, result) = call(&["check", &path, "--json"]);
        assert!(result.is_err());
        let report: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(report["stats"]["error_count"], 1);
        assert_eq!(report["diagnostics"][0]["span"]["start_line"], 2);
    }

    #[test]
    fn what_if_separates_what_falls_from_what_weakens() {
        let (_root, path) = workspace();
        let (text, result) = call(&["what-if", &path, "Drift"]);
        result.unwrap();
        let (falls, weakened) = text.split_once("Weakened (1)").unwrap();
        assert!(falls.contains("guide#skill:review"));
        assert!(!falls.contains("rules#principle:trim"));
        assert!(weakened.contains("rules#principle:trim"));
        assert!(call(&["what-if", &path, "rules.Check"]).1.is_err());
    }

    #[test]
    fn a_drift_check_never_writes() {
        let (_root, path) = workspace();
        let out = tempfile::tempdir().unwrap();
        let out = out.path().join("skills");
        let directory = out.to_str().unwrap();
        let checked = ["compile", &path, "--out", directory, "--check-drift"];
        let (text, result) = call(&checked);
        assert!(result.is_err());
        assert!(text.contains("missing review/SKILL.md"), "{text}");
        assert!(!out.exists());
        call(&["compile", &path, "--out", directory]).1.unwrap();
        call(&checked).1.unwrap();
        let printed = call(&["graph", &path]).0;
        assert_eq!(printed, fs::read_to_string(out.join("graph.json")).unwrap());
    }

    #[test]
    fn rename_needs_one_symbol_and_writes_only_with_apply() {
        let (root, path) = workspace();
        let (_, ambiguous) = call(&["refs", &path, "Check"]);
        let ambiguous = ambiguous.unwrap_err().to_string();
        assert!(ambiguous.contains("guide#skill:check"), "{ambiguous}");
        assert!(ambiguous.contains("rules#principle:check"), "{ambiguous}");
        let (text, result) = call(&["refs", &path, "rules.Check"]);
        result.unwrap();
        assert_eq!(
            text,
            "rules.awp:4:11 declaration rules#principle:check\nguide.awp:3:50 reference\n"
        );
        let guide = root.path().join("guide.awp");
        call(&["rename", &path, "rules.Check", "Verify"]).1.unwrap();
        assert_eq!(fs::read_to_string(&guide).unwrap(), GUIDE);
        call(&["rename", &path, "rules.Check", "Verify", "--apply"])
            .1
            .unwrap();
        assert_eq!(
            fs::read_to_string(&guide).unwrap(),
            GUIDE.replace("rules.Check", "rules.Verify")
        );
        assert!(call(&["check", &path]).1.is_ok());
    }
}
