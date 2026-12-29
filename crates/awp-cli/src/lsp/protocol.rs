use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::io::{BufRead, Read, Write};

pub(super) const PARSE_ERROR: i64 = -32700;
pub(super) const INVALID_REQUEST: i64 = -32600;
pub(super) const METHOD_NOT_FOUND: i64 = -32601;
pub(super) const INVALID_PARAMS: i64 = -32602;
pub(super) const NOT_INITIALIZED: i64 = -32002;
pub(super) const REQUEST_FAILED: i64 = -32803;

pub(super) struct Failure {
    pub code: i64,
    pub message: String,
}

impl Failure {
    pub fn new(code: i64, message: impl ToString) -> Self {
        Self {
            code,
            message: message.to_string(),
        }
    }
}

pub(super) enum Incoming {
    Message(Value),
    Malformed(String),
}

pub(super) fn read_message(reader: &mut impl BufRead) -> Result<Option<Incoming>> {
    let mut length: Option<u64> = None;
    let mut started = false;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            if started {
                bail!("The stream ended inside a message header");
            }
            return Ok(None);
        }
        let line = line.trim_end();
        if line.is_empty() {
            if started {
                break;
            }
            continue;
        }
        started = true;
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("Content-Length")
        {
            length = Some(value.trim().parse().context("Invalid Content-Length")?);
        }
    }
    let length = length.context("Missing Content-Length header")?;
    let mut body = Vec::new();
    if reader.take(length).read_to_end(&mut body)? as u64 != length {
        bail!("The stream ended inside a message body");
    }
    Ok(Some(match serde_json::from_slice(&body) {
        Ok(message) => Incoming::Message(message),
        Err(error) => Incoming::Malformed(error.to_string()),
    }))
}

pub(super) fn write_message(writer: &mut impl Write, message: &Value) -> Result<()> {
    let mut message = message.clone();
    message["jsonrpc"] = "2.0".into();
    let body = serde_json::to_string(&message)?;
    write!(writer, "Content-Length: {}\r\n\r\n{body}", body.len())?;
    writer.flush()?;
    Ok(())
}
