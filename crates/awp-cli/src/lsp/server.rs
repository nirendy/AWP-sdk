use super::{
    documents::{Documents, root},
    protocol::*,
    text,
};
use awp_core::*;
use awp_workspace::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

type Answer = Result<Value, Failure>;

pub(super) enum Flow {
    Continue,
    Exit { clean: bool },
}

#[derive(Default)]
pub(super) struct Server {
    documents: Option<Documents>,
    published: BTreeMap<FileId, (String, Value)>,
    stopped: bool,
}

impl Server {
    pub fn handle(&mut self, message: &Value) -> (Vec<Value>, Flow) {
        let method = message["method"].as_str();
        let params = &message["params"];
        let Some(id) = message.get("id") else {
            return match method {
                Some("exit") => (
                    Vec::new(),
                    Flow::Exit {
                        clean: self.stopped,
                    },
                ),
                Some(method) if !self.stopped => (self.notify(method, params), Flow::Continue),
                _ => (Vec::new(), Flow::Continue),
            };
        };
        let Some(method) = method else {
            return (Vec::new(), Flow::Continue);
        };
        let reply = match self.request(method, params) {
            Ok(result) => json!({"id": id, "result": result}),
            Err(Failure { code, message }) => {
                json!({"id": id, "error": {"code": code, "message": message}})
            }
        };
        (vec![reply], Flow::Continue)
    }

    fn request(&mut self, method: &str, params: &Value) -> Answer {
        if self.stopped {
            return Err(Failure::new(INVALID_REQUEST, "The server is shut down"));
        }
        if method == "initialize" {
            return self.initialize(params);
        }
        let documents = self
            .documents
            .as_ref()
            .ok_or_else(|| Failure::new(NOT_INITIALIZED, "Send initialize first"))?;
        match method {
            "textDocument/definition" => definition(documents, params),
            "textDocument/hover" => hover_card(documents, params),
            "textDocument/references" => references(documents, params),
            "textDocument/completion" => complete(documents, params),
            "textDocument/rename" => rename(documents, params),
            "shutdown" => {
                self.stopped = true;
                Ok(Value::Null)
            }
            _ => Err(Failure::new(METHOD_NOT_FOUND, method)),
        }
    }

    fn initialize(&mut self, params: &Value) -> Answer {
        if self.documents.is_some() {
            return Err(Failure::new(INVALID_REQUEST, "Already initialized"));
        }
        let failed = |error: anyhow::Error| Failure::new(REQUEST_FAILED, format!("{error:#}"));
        let vault = params["initializationOptions"]["vault"].as_str();
        let options = LoadOptions {
            root: root(params).map_err(failed)?,
            vault: vault.map(Into::into),
        };
        self.documents = Some(Documents::load(options).map_err(failed)?);
        Ok(json!({
            "capabilities": {
                "positionEncoding": "utf-16",
                "textDocumentSync": {"openClose": true, "change": 1, "save": true},
                "definitionProvider": true,
                "hoverProvider": true,
                "referencesProvider": true,
                "completionProvider": {"triggerCharacters": ["."]},
                "renameProvider": true,
            },
            "serverInfo": {"name": "awp", "version": env!("CARGO_PKG_VERSION")},
        }))
    }

    fn notify(&mut self, method: &str, params: &Value) -> Vec<Value> {
        let Some(documents) = &mut self.documents else {
            return Vec::new();
        };
        let document = &params["textDocument"];
        let uri = document["uri"].as_str().unwrap_or_default();
        let mut edited = None;
        let outcome = match method {
            "initialized" => Ok(()),
            "textDocument/didOpen" => {
                if let Some(text) = document["text"].as_str() {
                    edited = documents.edit(uri, text.to_owned());
                }
                Ok(())
            }
            "textDocument/didChange" => {
                let last = params["contentChanges"].as_array().and_then(|c| c.last());
                if let Some(text) = last.and_then(|change| change["text"].as_str()) {
                    edited = documents.edit(uri, text.to_owned());
                }
                Ok(())
            }
            "textDocument/didSave" | "workspace/didChangeWatchedFiles" => documents.reload(),
            "textDocument/didClose" => documents.close(uri),
            _ => return Vec::new(),
        };
        let mut messages = self.publish(edited.as_ref());
        if let Err(error) = outcome {
            messages.push(json!({
                "method": "window/showMessage",
                "params": {"type": 1, "message": format!("{error:#}")},
            }));
        }
        messages
    }

    fn publish(&mut self, edited: Option<&FileId>) -> Vec<Value> {
        let Some(documents) = &self.documents else {
            return Vec::new();
        };
        let mut current = BTreeMap::new();
        for source in &documents.snapshot.files {
            let items: Vec<_> = documents
                .snapshot
                .diagnostics_for_file(&source.id)
                .map(|item| report(source, item))
                .collect();
            if !items.is_empty() || documents.is_open(&source.id) {
                current.insert(source.id.clone(), (documents.uri(source), json!(items)));
            }
        }
        let cleared = self
            .published
            .iter()
            .filter(|(file, _)| !current.contains_key(file))
            .map(|(_, (uri, _))| diagnostics_message(uri, &json!([])));
        let changed = current
            .iter()
            .filter(|(file, entry)| {
                Some(*file) == edited || self.published.get(*file) != Some(*entry)
            })
            .map(|(_, (uri, items))| diagnostics_message(uri, items));
        let messages = cleared.chain(changed).collect();
        self.published = current;
        messages
    }
}

fn diagnostics_message(uri: &str, items: &Value) -> Value {
    json!({
        "method": "textDocument/publishDiagnostics",
        "params": {"uri": uri, "diagnostics": items},
    })
}

fn report(source: &SourceFile, item: &Diagnostic) -> Value {
    let severity = match item.severity {
        DiagnosticSeverity::Error => 1,
        DiagnosticSeverity::Warning => 2,
        DiagnosticSeverity::Info => 3,
    };
    json!({
        "range": text::range(source, &item.span),
        "severity": severity,
        "source": "awp",
        "message": awp_lang::diagnostic_message(&item.code),
    })
}

fn cursor<'a>(
    documents: &'a Documents,
    params: &Value,
) -> Result<(&'a SourceFile, usize, usize), Failure> {
    let uri = params["textDocument"]["uri"].as_str().unwrap_or_default();
    let source = documents
        .source(uri)
        .ok_or_else(|| Failure::new(INVALID_PARAMS, format!("Not in this workspace: {uri}")))?;
    let (line, col) = text::line_col(source, &params["position"])
        .ok_or_else(|| Failure::new(INVALID_PARAMS, "Expected a position"))?;
    Ok((source, line, col))
}

fn location(documents: &Documents, span: &Span) -> Option<Value> {
    let source = documents.snapshot.file(&span.file)?;
    Some(json!({"uri": documents.uri(source), "range": text::range(source, span)}))
}

fn definition(documents: &Documents, params: &Value) -> Answer {
    let (source, line, col) = cursor(documents, params)?;
    let span = goto_definition(&documents.snapshot, &source.id, line, col);
    Ok(json!(span.and_then(|span| location(documents, &span))))
}

fn hover_card(documents: &Documents, params: &Value) -> Answer {
    let (source, line, col) = cursor(documents, params)?;
    let Some(info) = hover(&documents.snapshot, &source.id, line, col) else {
        return Ok(Value::Null);
    };
    let mut lines = vec![format!("**{} {}**", info.kind, info.symbol), info.summary];
    let details = info.details.iter();
    lines.push(
        details
            .map(|(key, value)| format!("- `{key}` {value}"))
            .collect::<Vec<_>>()
            .join("\n"),
    );
    Ok(json!({
        "contents": {"kind": "markdown", "value": lines.join("\n\n")},
        "range": text::range(source, &info.span),
    }))
}

fn references(documents: &Documents, params: &Value) -> Answer {
    let (source, line, col) = cursor(documents, params)?;
    let include = params["context"]["includeDeclaration"]
        .as_bool()
        .unwrap_or_default();
    let spans = symbol_at(&documents.snapshot, &source.id, line, col)
        .map(|id| find_references(&documents.snapshot, &id, include))
        .unwrap_or_default();
    let locations: Vec<_> = spans
        .iter()
        .filter_map(|span| location(documents, span))
        .collect();
    Ok(json!(locations))
}

fn complete(documents: &Documents, params: &Value) -> Answer {
    let (source, line, col) = cursor(documents, params)?;
    let range = text::word_range(source, line, col);
    let items: Vec<_> = completions(&documents.snapshot, &source.id, line, col)
        .into_iter()
        .map(|item| {
            let keyword = awp_lang::keywords().contains(&item.label.as_str());
            json!({
                "label": item.label,
                "kind": if keyword { 14 } else { 18 },
                "detail": item.detail,
                "textEdit": {"range": range, "newText": item.insert_text},
            })
        })
        .collect();
    Ok(json!(items))
}

fn rename(documents: &Documents, params: &Value) -> Answer {
    let (source, line, col) = cursor(documents, params)?;
    let name = params["newName"]
        .as_str()
        .ok_or_else(|| Failure::new(INVALID_PARAMS, "Expected newName"))?;
    let id = symbol_at(&documents.snapshot, &source.id, line, col)
        .ok_or_else(|| Failure::new(REQUEST_FAILED, "No symbol at this position"))?;
    let edits = plan_rename(&documents.snapshot, &id, name)
        .map_err(|error| Failure::new(REQUEST_FAILED, format!("{error:#}")))?;
    let mut changes: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for edit in &edits {
        if let Some(source) = documents.snapshot.file(&edit.file) {
            changes
                .entry(documents.uri(source))
                .or_default()
                .push(json!({
                    "range": text::range(source, &edit.span),
                    "newText": edit.new_text,
                }));
        }
    }
    Ok(json!({"changes": changes}))
}
