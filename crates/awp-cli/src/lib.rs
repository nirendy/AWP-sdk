mod cli;
mod commands;
mod delivery;
mod import;
mod input;
mod lsp;
mod policies;
mod reports;
mod scope;

pub use cli::try_run_cli_from_args;
pub use lsp::{run_lsp, run_lsp_stdio};

pub fn usage_error(error: &anyhow::Error) -> bool {
    error.is::<clap::Error>()
}
