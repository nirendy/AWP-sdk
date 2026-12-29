mod documents;
mod protocol;
mod server;
mod text;

use anyhow::{Result, bail};
use protocol::{Incoming, read_message, write_message};
use serde_json::json;
use server::{Flow, Server};
use std::io::{BufRead, Write, stdin, stdout};

pub fn run_lsp_stdio() -> Result<()> {
    run_lsp(stdin().lock(), stdout().lock())
}

pub fn run_lsp<R: BufRead, W: Write>(mut reader: R, mut writer: W) -> Result<()> {
    let mut server = Server::default();
    while let Some(incoming) = read_message(&mut reader)? {
        let message = match incoming {
            Incoming::Message(message) => message,
            Incoming::Malformed(detail) => {
                let error = json!({"code": protocol::PARSE_ERROR, "message": detail});
                write_message(&mut writer, &json!({"id": null, "error": error}))?;
                continue;
            }
        };
        let (replies, flow) = server.handle(&message);
        for reply in replies {
            write_message(&mut writer, &reply)?;
        }
        match flow {
            Flow::Continue => {}
            Flow::Exit { clean: true } => return Ok(()),
            Flow::Exit { clean: false } => bail!("The client sent exit before shutdown"),
        }
    }
    Ok(())
}
