mod cli;
mod commands;
mod lsp;

pub use cli::try_run_cli_from_args;
pub use lsp::{run_lsp, run_lsp_stdio};
