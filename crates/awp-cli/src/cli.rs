mod audit;

use crate::{
    commands,
    import::{Import, import_external},
    input::Input,
    lsp::run_lsp_stdio,
    scope::ScopeFilter,
};
use anyhow::{Result, anyhow, bail};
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
    after_help = "Studio: awp guide --help    Generate the interactive tutorial reference",
    disable_help_subcommand = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum PolicyAction {
    #[command(about = "Check a repository against the policy packs and verify their fixtures")]
    Run {
        #[command(flatten)]
        workspace: Workspace,
        #[arg(long, help = "Repository to check")]
        repo: Option<PathBuf>,
        #[arg(long, help = "Policy name or canonical ID")]
        policy: Vec<String>,
        #[arg(long, help = "Print JSON")]
        json: bool,
    },
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Audit lineage, policies, unused items, conflicts, reviews and delivery")]
    Audit(audit::Audit),
    #[command(about = "Search file contents")]
    Search {
        input: PathBuf,
        query: String,
        #[arg(long)]
        case_sensitive: bool,
        #[arg(long)]
        source: Option<awp_core::SourceId>,
        #[arg(long)]
        file: Option<String>,
        #[arg(long)]
        glob: Option<String>,
        #[arg(long)]
        wildcard: bool,
        #[arg(long)]
        json: bool,
    },
    #[command(
        about = "List policy rules, or run their repository checks",
        args_conflicts_with_subcommands = true
    )]
    Policies {
        #[command(flatten)]
        workspace: Workspace,
        #[arg(long)]
        json: bool,
        #[command(subcommand)]
        action: Option<PolicyAction>,
    },
    #[command(about = "Trace direct relationships and glossary usages")]
    Relations {
        #[command(flatten)]
        workspace: Workspace,
        #[arg(long, help = "Symbol or canonical ID")]
        target: String,
        #[arg(long, help = "Print JSON")]
        json: bool,
    },
    #[command(about = "Show instruction owners, overlap and drift")]
    Surfaces {
        #[command(flatten)]
        workspace: Workspace,
        #[arg(long, help = "Print JSON")]
        json: bool,
    },
    #[command(about = "Report errors and warnings")]
    Check {
        #[command(flatten)]
        workspace: Workspace,
        #[command(flatten)]
        view: View,
    },
    #[command(about = "Show what reaches an agent and why")]
    Delivery {
        #[command(flatten)]
        workspace: Workspace,
        #[arg(
            long,
            value_name = "ID",
            help = "Profile, loadout, project, adviser or harness"
        )]
        receiver: Option<String>,
        #[arg(
            long,
            value_name = "ID",
            help = "Choose a harness from the workspace manifest"
        )]
        harness: Option<String>,
        #[arg(long, help = "Print JSON")]
        json: bool,
    },
    #[command(about = "Fetch every source of a manifest")]
    Sync {
        #[arg(help = "Workspace manifest (.yaml)")]
        manifest: PathBuf,
        #[arg(long, help = "Print JSON")]
        json: bool,
    },
    #[command(about = "Write each SKILL.md and graph.json")]
    Compile {
        #[command(flatten)]
        workspace: Workspace,
        #[arg(long, value_name = "DIR", help = "Output directory")]
        out: Option<PathBuf>,
        #[arg(long, conflicts_with = "out", help = "Named manifest output target")]
        target: Option<String>,
        #[arg(long, help = "Compare the output with the source. Write nothing.")]
        check_drift: bool,
    },
    #[command(about = "Print the lineage graph as JSON")]
    Graph {
        #[command(flatten)]
        workspace: Workspace,
        #[command(flatten)]
        scopes: Scopes,
    },
    #[command(about = "Preview or add an external skill")]
    ImportExternal {
        #[command(flatten)]
        workspace: Workspace,
        #[command(flatten)]
        import: Box<Import>,
    },
    #[command(
        about = "Show what depends on a premise",
        override_usage = "awp what-if [OPTIONS] [ROOT] <PREMISE>"
    )]
    WhatIf {
        #[arg(required = true, num_args = 1..=2, value_name = "ROOT PREMISE", help = "Workspace folder or manifest (default: .), then the premise name or ID")]
        target: Vec<String>,
        #[command(flatten)]
        source: Source,
        #[arg(long, help = "Print JSON")]
        json: bool,
    },
    #[command(about = "Show token budgets and grades")]
    Measure {
        #[command(flatten)]
        workspace: Workspace,
        #[command(flatten)]
        view: View,
    },
    #[command(
        about = "List the declaration and references of a symbol",
        override_usage = "awp refs [OPTIONS] [ROOT] <SYMBOL>"
    )]
    Refs {
        #[arg(required = true, num_args = 1..=2, value_name = "ROOT SYMBOL", help = "Workspace folder or manifest (default: .), then the symbol name or ID")]
        target: Vec<String>,
        #[command(flatten)]
        source: Source,
        #[arg(long, help = "Print JSON")]
        json: bool,
    },
    #[command(
        about = "Preview or apply a rename",
        override_usage = "awp rename [OPTIONS] [ROOT] <SYMBOL> <NEW_NAME>"
    )]
    Rename {
        #[arg(required = true, num_args = 2..=3, value_name = "ROOT SYMBOL NEW_NAME", help = "Workspace folder or manifest (default: .), the symbol name or ID, then the new name")]
        target: Vec<String>,
        #[command(flatten)]
        source: Source,
        #[arg(long, help = "Write the changes")]
        apply: bool,
    },
    #[command(about = "Run the Language Server on stdin and stdout")]
    Lsp,
}

#[derive(Args)]
struct Workspace {
    #[arg(default_value = ".", help = "Workspace folder or manifest (.yaml)")]
    root: PathBuf,
    #[command(flatten)]
    source: Source,
}

#[derive(Args)]
struct Scopes {
    #[arg(
        long = "scope",
        value_name = "SCOPE",
        help = "all, global, project:<slug>, profile:<slug>, adviser:<slug>, loadout:<slug> or an exact ID such as source#project:<slug>. Repeat to combine scopes. (default: all)"
    )]
    chosen: Vec<ScopeFilter>,
}

#[derive(Args)]
struct View {
    #[command(flatten)]
    scopes: Scopes,
    #[arg(long, help = "Print JSON")]
    json: bool,
}

#[derive(Args)]
struct Source {
    #[arg(
        long,
        value_name = "DIR",
        help = "Import YAML records. They stay read-only."
    )]
    vault: Option<PathBuf>,
    #[arg(long, help = "Fetch the sources of the manifest first")]
    sync: bool,
}

impl Workspace {
    fn input(self) -> Input {
        self.source.input(self.root)
    }
}

impl Source {
    fn input(self, root: impl Into<PathBuf>) -> Input {
        Input {
            root: root.into(),
            vault: self.vault,
            sync: self.sync,
        }
    }
}

pub fn try_run_cli_from_args(args: &[String]) -> Option<Result<()>> {
    match args.get(1)?.as_str() {
        "audit" | "search" | "policies" | "relations" | "surfaces" | "check" | "delivery"
        | "sync" | "compile" | "graph" | "what-if" | "measure" | "refs" | "rename"
        | "import-external" | "lsp" | "--help" | "-h" | "--version" | "-V" => {
            Some(run(args, &mut stdout().lock()))
        }
        _ => None,
    }
}

fn run(args: &[String], out: &mut impl Write) -> Result<()> {
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(error) if error.use_stderr() => return Err(error.into()),
        Err(help) => {
            write!(out, "{help}")?;
            return Ok(());
        }
    };
    match cli.command {
        Command::Audit(audit) => audit.run(out),
        Command::Search {
            input,
            query,
            case_sensitive,
            source,
            file,
            glob,
            wildcard,
            json,
        } => crate::reports::search(
            Input {
                root: input,
                vault: None,
                sync: false,
            },
            awp_workspace::ContentSearchQuery {
                query,
                case_sensitive,
                source,
                path_contains: file,
                glob,
                wildcard,
                limit: None,
            },
            json,
            out,
        ),
        Command::Policies {
            action:
                Some(PolicyAction::Run {
                    workspace,
                    repo,
                    policy,
                    json,
                }),
            ..
        } => crate::policies::run(workspace.input(), repo.as_deref(), &policy, json, out),
        Command::Policies {
            workspace, json, ..
        } => crate::policies::list(workspace.input(), json, out),
        Command::Relations {
            workspace,
            target,
            json,
        } => crate::reports::relations(workspace.input(), &target, json, out),
        Command::Surfaces { workspace, json } => {
            crate::reports::surfaces(workspace.input(), json, out)
        }
        Command::Check { workspace, view } => {
            commands::check(workspace.input(), &view.scopes.chosen, view.json, out)
        }
        Command::Delivery {
            workspace,
            receiver,
            harness,
            json,
        } => crate::delivery::print(
            workspace.input(),
            receiver.as_deref(),
            harness.as_deref(),
            json,
            out,
        ),
        Command::Sync { manifest, json } => commands::sync(&manifest, json, out),
        Command::Compile {
            workspace,
            out: directory,
            target,
            check_drift,
        } => commands::compile(
            workspace.input(),
            directory.as_deref(),
            target.as_deref(),
            check_drift,
            out,
        ),
        Command::Graph { workspace, scopes } => {
            commands::graph(workspace.input(), &scopes.chosen, out)
        }
        Command::ImportExternal { workspace, import } => {
            import_external(workspace.input(), &import, out)
        }
        Command::WhatIf {
            target,
            source,
            json,
        } => {
            let (root, [premise]) = rooted(target)?;
            commands::what_if(source.input(root), &premise, json, out)
        }
        Command::Measure { workspace, view } => {
            commands::measure(workspace.input(), &view.scopes.chosen, view.json, out)
        }
        Command::Refs {
            target,
            source,
            json,
        } => {
            let (root, [symbol]) = rooted(target)?;
            commands::refs(source.input(root), &symbol, json, out)
        }
        Command::Rename {
            target,
            source,
            apply,
        } => {
            let (root, [symbol, name]) = rooted(target)?;
            commands::rename(source.input(root), &symbol, &name, apply, out)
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
mod tests;
