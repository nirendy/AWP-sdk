use serde_json::{Value, json};
use std::{fs, io::Cursor, path::Path};

const RULES: &str = "module rules\npremise Drift \"Notes go stale.\" { status accepted when_false \"Notes never change.\" }\nprinciple Check from Drift { status accepted rule \"Check the notes.\" }\n";
const GUIDE: &str = "module guide\nskill Review : rule { trigger \"𝄞 Review\" use rules.Check }\n";

fn frame(message: &Value) -> Vec<u8> {
    let body = message.to_string();
    format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

fn frames(mut output: &[u8]) -> Vec<Value> {
    let mut messages = Vec::new();
    while !output.is_empty() {
        let split = output.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let header = std::str::from_utf8(&output[..split]).unwrap();
        let length: usize = header
            .strip_prefix("Content-Length: ")
            .unwrap()
            .parse()
            .unwrap();
        let body = &output[split + 4..][..length];
        messages.push(serde_json::from_slice(body).unwrap());
        output = &output[split + 4 + length..];
    }
    messages
}

fn exchange(messages: &[Value]) -> (Vec<Value>, anyhow::Result<()>) {
    let input: Vec<u8> = messages.iter().flat_map(frame).collect();
    let mut output = Vec::new();
    let result = awp_cli::run_lsp(Cursor::new(input), &mut output);
    (frames(&output), result)
}

fn request(id: u64, method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

fn notice(method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": method, "params": params})
}

fn uri(root: &Path, file: &str) -> String {
    let root = fs::canonicalize(root).unwrap();
    format!("file://{}/{file}", root.display()).replace(' ', "%20")
}

fn result(messages: &[Value], id: u64) -> &Value {
    let reply = messages.iter().find(|message| message["id"] == id).unwrap();
    assert!(reply.get("error").is_none(), "{reply}");
    &reply["result"]
}

fn published<'a>(messages: &'a [Value], uri: &str) -> Vec<&'a Value> {
    messages
        .iter()
        .filter(|message| {
            message["method"] == "textDocument/publishDiagnostics"
                && message["params"]["uri"] == uri
        })
        .map(|message| &message["params"]["diagnostics"])
        .collect()
}

#[test]
fn an_editor_session_works_from_open_to_shutdown() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("my notes");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("rules.awp"), RULES).unwrap();
    fs::write(root.join("guide.awp"), GUIDE).unwrap();
    let (guide, rules) = (uri(&root, "guide.awp"), uri(&root, "rules.awp"));
    let utf16 = |needle: &str| {
        let line = GUIDE.lines().nth(1).unwrap();
        line[..line.find(needle).unwrap()].encode_utf16().count()
    };
    let start = utf16("Check");
    let at = |character: usize| json!({"textDocument": {"uri": guide}, "position": {"line": 1, "character": character}});
    let with = |mut params: Value, key: &str, value: Value| {
        params[key] = value;
        params
    };
    let broken = GUIDE.replace("rules.Check", "rules.Absent");
    let (messages, outcome) = exchange(&[
        request(1, "initialize", json!({"rootUri": uri(&root, "")})),
        notice("initialized", json!({})),
        notice(
            "textDocument/didOpen",
            json!({"textDocument": {"uri": guide, "languageId": "awp", "version": 1, "text": GUIDE}}),
        ),
        request(2, "textDocument/definition", at(start + 1)),
        request(3, "textDocument/hover", at(start + 1)),
        request(
            4,
            "textDocument/references",
            with(at(start), "context", json!({"includeDeclaration": true})),
        ),
        request(5, "textDocument/completion", at(start + 2)),
        request(
            6,
            "textDocument/rename",
            with(at(start), "newName", json!("Verify")),
        ),
        request(
            7,
            "textDocument/rename",
            with(at(start), "newName", json!("two words")),
        ),
        notice(
            "textDocument/didChange",
            json!({"textDocument": {"uri": guide, "version": 2}, "contentChanges": [{"text": broken}]}),
        ),
        notice(
            "textDocument/didSave",
            json!({"textDocument": {"uri": guide}}),
        ),
        notice(
            "textDocument/didClose",
            json!({"textDocument": {"uri": guide}}),
        ),
        request(8, "workspace/unknown", json!({})),
        request(9, "shutdown", Value::Null),
        notice("exit", Value::Null),
    ]);
    outcome.unwrap();
    assert!(messages.iter().all(|message| message["jsonrpc"] == "2.0"));
    let capabilities = &result(&messages, 1)["capabilities"];
    assert_eq!(capabilities["renameProvider"], true);

    let definition = result(&messages, 2);
    assert_eq!(definition["uri"], rules);
    assert_eq!(
        definition["range"]["start"],
        json!({"line": 2, "character": 10})
    );
    let card = result(&messages, 3);
    assert!(
        card["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("Check the notes.")
    );
    assert_eq!(
        card["range"],
        json!({"start": {"line": 1, "character": start}, "end": {"line": 1, "character": start + 5}})
    );
    assert_eq!(result(&messages, 4).as_array().unwrap().len(), 2);
    let item = &result(&messages, 5)[0];
    assert_eq!(item["textEdit"]["newText"], "rules.Check");
    assert_eq!(
        item["textEdit"]["range"]["start"]["character"],
        utf16("rules.Check")
    );
    let changes = &result(&messages, 6)["changes"];
    assert_eq!(changes[&guide][0]["newText"], "Verify");
    assert_eq!(changes[&guide][0]["range"], card["range"]);
    assert_eq!(changes[&rules].as_array().unwrap().len(), 1);
    let failure = |id: u64| {
        messages.iter().find(|message| message["id"] == id).unwrap()["error"]["code"].clone()
    };
    assert_eq!(failure(7), -32803);
    assert_eq!(failure(8), -32601);
    assert!(result(&messages, 9).is_null());

    let reports = published(&messages, &guide);
    assert_eq!(reports.len(), 3, "{reports:#?}");
    assert_eq!(reports[0], &json!([]));
    assert_eq!(reports[1][0]["severity"], 1);
    assert_eq!(reports[1][0]["range"]["start"]["character"], start);
    assert_eq!(reports[2], &json!([]));
    assert_eq!(fs::read_to_string(root.join("guide.awp")).unwrap(), GUIDE);
}

#[test]
fn protocol_errors_get_a_reply_and_do_not_end_the_session() {
    let mut input = b"Content-Length: 5\r\n\r\n{bad}".to_vec();
    input.extend(frame(&request(1, "textDocument/hover", json!({}))));
    input.extend(frame(&notice("exit", Value::Null)));
    let mut output = Vec::new();
    let outcome = awp_cli::run_lsp(Cursor::new(input), &mut output);
    assert!(outcome.is_err());
    let codes: Vec<_> = frames(&output)
        .iter()
        .map(|message| message["error"]["code"].clone())
        .collect();
    assert_eq!(codes, [json!(-32700), json!(-32002)]);
    assert!(awp_cli::run_lsp(Cursor::new(b"Content-Length: 9\r\n\r\n{}"), Vec::new()).is_err());
}

#[test]
fn an_invalid_position_gets_an_error_and_the_session_continues() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("rules.awp"), RULES).unwrap();
    let rules = uri(temp.path(), "rules.awp");
    let hover = |id: u64, line: Value, character: Value| {
        request(
            id,
            "textDocument/hover",
            json!({"textDocument": {"uri": rules}, "position": {"line": line, "character": character}}),
        )
    };
    let (messages, outcome) = exchange(&[
        request(1, "initialize", json!({"rootUri": uri(temp.path(), "")})),
        hover(2, json!(u64::MAX), json!(0)),
        hover(3, json!(0), json!(u64::MAX)),
        hover(4, json!(-1), json!(0)),
        hover(5, Value::Null, json!(0)),
        hover(6, json!(u32::MAX), json!(u32::MAX)),
        hover(7, json!(2), json!(10)),
        request(8, "shutdown", Value::Null),
        notice("exit", Value::Null),
    ]);
    outcome.unwrap();
    for id in 2..=5 {
        let reply = messages.iter().find(|message| message["id"] == id).unwrap();
        assert_eq!(reply["error"]["code"], -32602, "{reply}");
    }
    assert!(result(&messages, 6).is_null());
    assert!(result(&messages, 7)["contents"].is_object());
}

#[test]
fn shutdown_silences_notifications_and_rejects_requests() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("rules.awp"), RULES).unwrap();
    let document = json!({"uri": uri(temp.path(), "rules.awp"), "text": "broken"});
    let (messages, outcome) = exchange(&[
        request(1, "initialize", json!({"rootUri": uri(temp.path(), "")})),
        request(2, "shutdown", Value::Null),
        notice("textDocument/didOpen", json!({"textDocument": document})),
        notice(
            "textDocument/didChange",
            json!({"textDocument": document, "contentChanges": [{"text": "broken"}]}),
        ),
        notice("textDocument/didSave", json!({"textDocument": document})),
        request(3, "textDocument/hover", json!({"textDocument": document})),
        notice("exit", Value::Null),
    ]);
    outcome.unwrap();
    let ids: Vec<_> = messages.iter().map(|message| &message["id"]).collect();
    assert_eq!(ids, [1, 2, 3], "{messages:#?}");
    assert_eq!(messages[2]["error"]["code"], -32600);
}
