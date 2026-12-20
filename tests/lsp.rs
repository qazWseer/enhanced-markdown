use std::io::Write;
use std::process::{Command, Stdio};

fn frame(value: &serde_json::Value) -> String {
    let body = serde_json::to_string(value).unwrap();
    format!("Content-Length: {}\r\n\r\n{}", body.len(), body)
}

fn parse_messages(bytes: &[u8]) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    let mut rest = bytes;
    loop {
        let text = String::from_utf8_lossy(rest);
        let Some(header_end) = text.find("\r\n\r\n") else {
            break;
        };
        let header = &text[..header_end];
        let mut len = 0usize;
        for line in header.lines() {
            if let Some((name, value)) = line.split_once(':') {
                if name.trim().eq_ignore_ascii_case("content-length") {
                    len = value.trim().parse().unwrap_or(0);
                }
            }
        }
        let body_start = header_end + 4;
        if rest.len() < body_start + len {
            break;
        }
        if let Ok(value) = serde_json::from_slice(&rest[body_start..body_start + len]) {
            out.push(value);
        }
        rest = &rest[body_start + len..];
    }
    out
}

fn run_session(messages: &[serde_json::Value]) -> Vec<serde_json::Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_emd-lsp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn emd-lsp");
    {
        let mut stdin = child.stdin.take().unwrap();
        for m in messages {
            write!(stdin, "{}", frame(m)).unwrap();
        }
        stdin.flush().unwrap();
    }
    let output = child.wait_with_output().expect("wait emd-lsp");
    assert!(
        output.status.success(),
        "lsp exited with {:?}",
        output.status
    );
    parse_messages(&output.stdout)
}

#[test]
fn lsp_initialize_diagnostics_completion_hover() {
    let uri = "file:///C:/tmp/test.md";
    let doc = "# Title\n\n<callout type=\"note\">forgot close\n\nText <ca";
    let values = run_session(&[
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":doc,"version":1}}}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/completion","params":{"textDocument":{"uri":uri},"position":{"line":4,"character":8}}}),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"textDocument/hover","params":{"textDocument":{"uri":uri},"position":{"line":2,"character":3}}}),
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"shutdown","params":null}),
        serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}),
    ]);
    let init = values
        .iter()
        .find(|v| v.get("id") == Some(&serde_json::json!(1)))
        .expect("init response");
    assert!(init["result"]["capabilities"]["completionProvider"].is_object());

    let diag = values
        .iter()
        .find(|v| v.get("method") == Some(&serde_json::json!("textDocument/publishDiagnostics")))
        .expect("diagnostics notification");
    let items = diag["params"]["diagnostics"]
        .as_array()
        .expect("diagnostics array");
    assert!(
        items
            .iter()
            .any(|d| d.get("code") == Some(&serde_json::json!("DM001"))),
        "expected unclosed-tag diagnostic, got {:?}",
        items
    );

    let completion = values
        .iter()
        .find(|v| v.get("id") == Some(&serde_json::json!(2)))
        .expect("completion response");
    let labels: Vec<String> = completion["result"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|i| i["label"].as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    assert!(
        labels.iter().any(|l| l == "callout"),
        "labels: {:?}",
        labels
    );
    assert!(labels.iter().any(|l| l == "card"), "labels: {:?}", labels);

    let hover = values
        .iter()
        .find(|v| v.get("id") == Some(&serde_json::json!(3)))
        .expect("hover response");
    let text = hover["result"]["contents"]["value"].as_str().unwrap_or("");
    assert!(text.contains("callout"), "hover: {}", text);
    assert!(
        text.contains("type"),
        "hover should list attributes: {}",
        text
    );
}

#[test]
fn lsp_definition_for_include() {
    let dir = std::env::temp_dir().join(format!("emd-lsp-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("part.md"), "included\n").unwrap();
    let main_path = dir.join("main.md");
    let uri = format!("file:///{}", main_path.to_string_lossy().replace('\\', "/"));
    let doc = "<include src=\"part.md\" />\n";
    let values = run_session(&[
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":doc,"version":1}}}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/definition","params":{"textDocument":{"uri":uri},"position":{"line":0,"character":16}}}),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"shutdown","params":null}),
        serde_json::json!({"jsonrpc":"2.0","method":"exit","params":null}),
    ]);
    let def = values
        .iter()
        .find(|v| v.get("id") == Some(&serde_json::json!(2)))
        .expect("definition response");
    let target = def["result"]["uri"].as_str().unwrap_or("");
    assert!(target.contains("part.md"), "definition target: {}", target);
    let _ = std::fs::remove_dir_all(&dir);
}
