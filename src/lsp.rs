//! `emd-lsp` — a small Language Server (stdio) for enhanced Markdown.
//!
//! Supports diagnostics, tag/attribute completion, hover documentation from
//! component schemas, go-to-definition for `<include>` and heading anchors,
//! and document links. It intentionally has no external LSP framework
//! dependency: JSON-RPC framing is a few dozen lines.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

type Documents = HashMap<String, (String, i64)>;

fn send(out: &mut dyn Write, value: &Value) {
    let body = serde_json::to_string(value).unwrap_or_else(|_| "null".to_string());
    let _ = write!(out, "Content-Length: {}\r\n\r\n{}", body.len(), body);
    let _ = out.flush();
}

fn read_message(input: &mut dyn Read) -> Option<Value> {
    // Read headers byte-wise until the blank line.
    let mut header = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        match input.read(&mut byte) {
            Ok(0) => return None,
            Ok(_) => {
                header.push(byte[0]);
                if header.ends_with(b"\r\n\r\n") || header.ends_with(b"\n\n") {
                    break;
                }
            }
            Err(_) => return None,
        }
    }
    let header_text = String::from_utf8_lossy(&header);
    let mut content_length: Option<usize> = None;
    for line in header_text.lines() {
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().ok();
            }
        }
    }
    let len = content_length?;
    let mut body = vec![0u8; len];
    input.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

fn uri_to_path(uri: &str) -> PathBuf {
    let rest = uri
        .strip_prefix("file://")
        .unwrap_or(uri)
        .strip_prefix('#')
        .unwrap_or(uri);
    let decoded = percent_decode(rest);
    // file:///C:/x -> C:/x ; file://host/x -> /x (good enough for local docs)
    let path = if decoded.len() >= 3 && decoded.as_bytes()[1] == b':' {
        decoded.clone()
    } else if let Some(stripped) = decoded.strip_prefix('/') {
        if stripped.len() >= 2 && stripped.as_bytes()[1] == b':' {
            stripped.to_string()
        } else {
            decoded.clone()
        }
    } else {
        decoded
    };
    PathBuf::from(path.replace('/', "\\"))
}

fn path_to_uri(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let encoded = s.replace(' ', "%20");
    if encoded.starts_with('/') {
        format!("file://{}", encoded)
    } else {
        format!("file:///{}", encoded)
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
            if let Ok(v) = u8::from_str_radix(hex, 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn engine_for_uri(
    uri: &str,
) -> (
    enhanced_markdown::Engine,
    Vec<enhanced_markdown::Diagnostic>,
) {
    let path = uri_to_path(uri);
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let (registry, diags, _cfg, _dir) = enhanced_markdown::registry_with_config_from_dir(&dir);
    let options = enhanced_markdown::RenderOptions {
        base_dir: Some(dir),
        allow_include: true,
        ..enhanced_markdown::RenderOptions::default()
    };
    (
        enhanced_markdown::Engine::with_registry(registry, options),
        diags,
    )
}

fn publish_diagnostics(out: &mut dyn Write, uri: &str, text: &str) {
    let (engine, mut diags) = engine_for_uri(uri);
    let result = engine.render(text);
    diags.extend(result.diagnostics);
    let items: Vec<Value> = diags
        .iter()
        .map(|d| {
            let line = d.line.saturating_sub(1) as u64;
            let col = d.col.saturating_sub(1) as u64;
            let mut item = json!({
                "range": {
                    "start": {"line": line, "character": col},
                    "end": {"line": line, "character": col + 1}
                },
                "severity": match d.level {
                    enhanced_markdown::DiagnosticLevel::Error => 1,
                    enhanced_markdown::DiagnosticLevel::Warning => 2,
                },
                "source": "emd",
                "message": d.message,
            });
            if !d.code.is_empty() {
                item["code"] = json!(d.code);
            }
            item
        })
        .collect();
    send(
        out,
        &json!({
            "jsonrpc": "2.0",
            "method": "textDocument/publishDiagnostics",
            "params": {"uri": uri, "diagnostics": items}
        }),
    );
}

fn position_of(lines: &[&str], line: usize, character: usize) -> Option<String> {
    lines
        .get(line)
        .map(|text| text.chars().take(character).collect::<String>())
}

fn completion_items(text: &str, line_no: usize, character: usize, uri: &str) -> Vec<Value> {
    let lines: Vec<&str> = text.lines().collect();
    let Some(line) = lines.get(line_no) else {
        return Vec::new();
    };
    let prefix: String = line.chars().take(character).collect();
    let Some(lt) = prefix.rfind('<') else {
        return Vec::new();
    };
    let after = &prefix[lt + 1..];
    let (engine, _) = engine_for_uri(uri);
    let registry = engine.registry();

    // Closing tag name: </na|
    if let Some(name_prefix) = after.strip_prefix('/') {
        if name_prefix
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            let start_char = line[..lt].chars().count() + 2;
            return registry
                .names()
                .into_iter()
                .filter(|n| n.starts_with(name_prefix))
                .map(|name| {
                    json!({
                        "label": name,
                        "kind": 7,
                        "textEdit": {
                            "range": {
                                "start": {"line": line_no, "character": start_char},
                                "end": {"line": line_no, "character": character}
                            },
                            "newText": name
                        }
                    })
                })
                .collect();
        }
        return Vec::new();
    }

    // Attribute completion inside a tag.
    if after.contains(' ') || after.contains('\t') {
        let tag_name: String = after
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect::<String>()
            .to_ascii_lowercase();
        let Some(comp) = registry.get(&tag_name) else {
            return Vec::new();
        };
        let already: Vec<String> = after
            .split_whitespace()
            .skip(1)
            .map(|w| w.split('=').next().unwrap_or("").to_ascii_lowercase())
            .collect();
        return comp
            .schema()
            .iter()
            .filter(|a| !already.contains(&a.name.to_ascii_lowercase()))
            .map(|a| {
                let mut item = json!({
                    "label": a.name,
                    "kind": 10,
                    "detail": format!("{} ({} required: {})", a.ty, a.name, a.required),
                    "textEdit": {
                        "range": {
                            "start": {"line": line_no, "character": character},
                            "end": {"line": line_no, "character": character}
                        },
                        "newText": format!("{}=\"${{1}}\"", a.name)
                    },
                    "insertTextFormat": 2,
                });
                if let enhanced_markdown::AttrType::Enum(values) = &a.ty {
                    item["detail"] = json!(values.join(" | "));
                }
                item
            })
            .collect();
    }

    // Tag name completion.
    if after.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        let start_char = line[..lt].chars().count() + 1;
        return registry
            .names()
            .into_iter()
            .filter(|n| n.starts_with(after))
            .map(|name| {
                let comp = registry.get(&name);
                let mode = comp
                    .as_ref()
                    .map(|c| match c.content_mode() {
                        enhanced_markdown::ContentMode::Markdown => "markdown",
                        enhanced_markdown::ContentMode::Raw => "raw",
                        enhanced_markdown::ContentMode::Plain => "plain",
                        enhanced_markdown::ContentMode::Leaf => "leaf",
                    })
                    .unwrap_or("markdown");
                let new_text = if mode == "leaf" {
                    format!("<{} />", name)
                } else {
                    format!("<{}>$0</{}>", name, name)
                };
                json!({
                    "label": name,
                    "kind": 7,
                    "detail": format!("content: {}", mode),
                    "textEdit": {
                        "range": {
                            "start": {"line": line_no, "character": start_char},
                            "end": {"line": line_no, "character": character}
                        },
                        "newText": new_text
                    },
                    "insertTextFormat": 2,
                })
            })
            .collect();
    }
    Vec::new()
}

fn word_at(line: &str, character: usize) -> Option<(String, usize, usize)> {
    let chars: Vec<char> = line.chars().collect();
    let mut start = character.min(chars.len());
    while start > 0 && (chars[start - 1].is_ascii_alphanumeric() || chars[start - 1] == '-') {
        start -= 1;
    }
    let mut end = character.min(chars.len());
    while end < chars.len() && (chars[end].is_ascii_alphanumeric() || chars[end] == '-') {
        end += 1;
    }
    if start >= end {
        // Cursor right after a word.
        if character > 0 && character <= chars.len() {
            let mut s = character;
            while s > 0 && (chars[s - 1].is_ascii_alphanumeric() || chars[s - 1] == '-') {
                s -= 1;
            }
            if s < character {
                return Some((chars[s..character].iter().collect(), s, character));
            }
        }
        return None;
    }
    Some((chars[start..end].iter().collect(), start, end))
}

fn hover_result(text: &str, line_no: usize, character: usize, uri: &str) -> Option<Value> {
    let lines: Vec<&str> = text.lines().collect();
    let line = lines.get(line_no)?;
    let (word, _start, _end) = word_at(line, character)?;
    let lower = word.to_ascii_lowercase();
    let (engine, _) = engine_for_uri(uri);
    let registry = engine.registry();
    let comp = registry.get(&lower)?;
    let mode = match comp.content_mode() {
        enhanced_markdown::ContentMode::Markdown => "markdown",
        enhanced_markdown::ContentMode::Raw => "raw",
        enhanced_markdown::ContentMode::Plain => "plain",
        enhanced_markdown::ContentMode::Leaf => "leaf",
    };
    let mut md = format!("**`<{}>`**\n\nContent mode: `{}`.\n", lower, mode);
    let description = enhanced_markdown::tagdocs::description(&lower).unwrap_or("");
    let description = if description.is_empty() {
        comp.description()
    } else {
        description
    };
    if !description.is_empty() {
        md.push_str(&format!("\n{}\n", description));
    }
    let schema = comp.schema();
    if !schema.is_empty() {
        md.push_str("\n| Attribute | Type | Required | Default |\n|---|---|---|---|\n");
        for a in &schema {
            md.push_str(&format!(
                "| `{}` | {} | {} | {} |\n",
                a.name,
                a.ty,
                if a.required { "yes" } else { "no" },
                a.default.as_deref().unwrap_or("—")
            ));
        }
    }
    Some(json!({
        "contents": {"kind": "markdown", "value": md},
        "range": {
            "start": {"line": line_no, "character": _start},
            "end": {"line": line_no, "character": _end}
        }
    }))
}

fn definition_result(text: &str, uri: &str, line_no: usize, character: usize) -> Option<Value> {
    let lines: Vec<&str> = text.lines().collect();
    let line = *lines.get(line_no)?;
    let col_byte = line
        .char_indices()
        .nth(character)
        .map(|(i, _)| i)
        .unwrap_or(line.len());

    // Heading anchor definition: [text](#anchor)
    if let Some(anchor_pos) = line[..col_byte].rfind("](#") {
        if let Some(end_rel) = line[anchor_pos + 3..].find(')') {
            let anchor = &line[anchor_pos + 3..anchor_pos + 3 + end_rel];
            for h in enhanced_markdown::collect_headings(text) {
                if h.id == anchor {
                    // Find the heading line number by scanning again.
                    for (i, l) in text.lines().enumerate() {
                        if l.trim_start_matches('#').trim().starts_with(&h.text) {
                            return Some(json!({
                                "uri": uri,
                                "range": {
                                    "start": {"line": i, "character": 0},
                                    "end": {"line": i, "character": l.chars().count()}
                                }
                            }));
                        }
                    }
                }
            }
        }
    }

    // <include src="...">
    if let Some(lt) = line[..col_byte].rfind("<include") {
        if let Some(tag) = enhanced_markdown::parser::parse_open_tag(line, lt) {
            if let Some(src) = tag.attrs.get_str("src") {
                let doc_path = uri_to_path(uri);
                let base = doc_path.parent()?.to_path_buf();
                let target = base.join(src);
                let target_uri = path_to_uri(&target);
                return Some(json!({
                    "uri": target_uri,
                    "range": {
                        "start": {"line": 0, "character": 0},
                        "end": {"line": 0, "character": 0}
                    }
                }));
            }
        }
    }
    None
}

fn document_links(text: &str, uri: &str) -> Vec<Value> {
    let doc_path = uri_to_path(uri);
    let base = doc_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let mut links = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        let byte_at = |char_idx: usize| -> usize {
            line.char_indices()
                .nth(char_idx)
                .map(|(i, _)| i)
                .unwrap_or(line.len())
        };
        let mut search = 0usize;
        while let Some(pos) = line[search..].find("](") {
            let start = search + pos;
            if let Some(end_rel) = line[start + 2..].find(')') {
                let target = line[start + 2..start + 2 + end_rel]
                    .split_whitespace()
                    .next()
                    .unwrap_or("");
                if !target.is_empty() {
                    let target_uri = if let Some(anchor) = target.strip_prefix('#') {
                        format!("{}#{}", uri, anchor)
                    } else if target.contains("://") || target.starts_with("mailto:") {
                        target.to_string()
                    } else {
                        path_to_uri(&base.join(target.split('#').next().unwrap_or(target)))
                    };
                    let start_char = line[..start + 2].chars().count();
                    let end_char = start_char + target.chars().count();
                    links.push(json!({
                        "range": {
                            "start": {"line": line_no, "character": start_char},
                            "end": {"line": line_no, "character": end_char}
                        },
                        "target": target_uri
                    }));
                }
            }
            search = start + 2;
        }
        // Component src/href attributes on this line.
        let mut i = 0usize;
        while i < chars.len() {
            if chars[i] == '<' {
                if let Some(tag) = enhanced_markdown::parser::parse_open_tag(line, byte_at(i)) {
                    for attr in ["src", "href", "url", "before", "after", "image", "poster"] {
                        if let Some(v) = tag.attrs.get_str(attr) {
                            if let Some(vpos) = line[byte_at(i)..].find(v) {
                                let vs = byte_at(i) + vpos;
                                let sc = line[..vs].chars().count();
                                let ec = sc + v.chars().count();
                                let target_uri = if v.contains("://") || v.starts_with('#') {
                                    if v.starts_with('#') {
                                        format!("{}#{}", uri, &v[1..])
                                    } else {
                                        v.to_string()
                                    }
                                } else {
                                    path_to_uri(&base.join(v))
                                };
                                links.push(json!({
                                    "range": {
                                        "start": {"line": line_no, "character": sc},
                                        "end": {"line": line_no, "character": ec}
                                    },
                                    "target": target_uri
                                }));
                            }
                        }
                    }
                    i = line[..tag.end].chars().count();
                    continue;
                }
            }
            i += 1;
        }
    }
    links
}

fn main() {
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let mut documents: Documents = HashMap::new();
    let mut shutdown = false;

    while let Some(message) = read_message(&mut input) {
        let method = message.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let id = message.get("id").cloned();
        let params = message.get("params").cloned().unwrap_or(Value::Null);

        let respond = |out: &mut dyn Write, id: &Value, result: Value| {
            send(out, &json!({"jsonrpc": "2.0", "id": id, "result": result}));
        };
        let respond_error = |out: &mut dyn Write, id: &Value, code: i64, text: &str| {
            send(
                out,
                &json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": text}}),
            );
        };

        match method {
            "initialize" => {
                if let Some(id) = &id {
                    respond(
                        &mut out,
                        id,
                        json!({
                            "capabilities": {
                                "textDocumentSync": 1,
                                "completionProvider": {"triggerCharacters": ["<"]},
                                "hoverProvider": true,
                                "definitionProvider": true,
                                "documentLinkProvider": {"resolveProvider": false}
                            },
                            "serverInfo": {"name": "emd-lsp", "version": env!("CARGO_PKG_VERSION")}
                        }),
                    );
                }
            }
            "shutdown" => {
                shutdown = true;
                if let Some(id) = &id {
                    respond(&mut out, id, Value::Null);
                }
            }
            "exit" => {
                std::process::exit(if shutdown { 0 } else { 1 });
            }
            "textDocument/didOpen" => {
                if let Some(td) = params.get("textDocument") {
                    let uri = td
                        .get("uri")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let text = td
                        .get("text")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let version = td.get("version").and_then(|v| v.as_i64()).unwrap_or(0);
                    documents.insert(uri.clone(), (text.clone(), version));
                    publish_diagnostics(&mut out, &uri, &text);
                }
            }
            "textDocument/didChange" => {
                let uri = params
                    .pointer("/textDocument/uri")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let version = params
                    .pointer("/textDocument/version")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                if let Some(changes) = params.get("contentChanges").and_then(|v| v.as_array()) {
                    if let Some(last) = changes.last() {
                        if let Some(text) = last.get("text").and_then(|v| v.as_str()) {
                            documents.insert(uri.clone(), (text.to_string(), version));
                            publish_diagnostics(&mut out, &uri, text);
                        }
                    }
                }
            }
            "textDocument/didClose" => {
                let uri = params
                    .pointer("/textDocument/uri")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                documents.remove(&uri);
                send(
                    &mut out,
                    &json!({
                        "jsonrpc": "2.0",
                        "method": "textDocument/publishDiagnostics",
                        "params": {"uri": uri, "diagnostics": []}
                    }),
                );
            }
            "textDocument/completion" => {
                if let Some(id) = &id {
                    let uri = params
                        .pointer("/textDocument/uri")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let line_no = params
                        .pointer("/position/line")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize;
                    let character = params
                        .pointer("/position/character")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize;
                    let items = documents
                        .get(uri)
                        .map(|(text, _)| completion_items(text, line_no, character, uri))
                        .unwrap_or_default();
                    respond(&mut out, id, Value::Array(items));
                }
            }
            "textDocument/hover" => {
                if let Some(id) = &id {
                    let uri = params
                        .pointer("/textDocument/uri")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let line_no = params
                        .pointer("/position/line")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize;
                    let character = params
                        .pointer("/position/character")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize;
                    let result = documents
                        .get(&uri)
                        .and_then(|(text, _)| hover_result(text, line_no, character, &uri));
                    respond(&mut out, id, result.unwrap_or(Value::Null));
                }
            }
            "textDocument/definition" => {
                if let Some(id) = &id {
                    let uri = params
                        .pointer("/textDocument/uri")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let line_no = params
                        .pointer("/position/line")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize;
                    let character = params
                        .pointer("/position/character")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize;
                    let result = documents
                        .get(&uri)
                        .and_then(|(text, _)| definition_result(text, &uri, line_no, character));
                    respond(&mut out, id, result.unwrap_or(Value::Null));
                }
            }
            "textDocument/documentLink" => {
                if let Some(id) = &id {
                    let uri = params
                        .pointer("/textDocument/uri")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let links = documents
                        .get(&uri)
                        .map(|(text, _)| document_links(text, &uri))
                        .unwrap_or_default();
                    respond(&mut out, id, Value::Array(links));
                }
            }
            _ => {
                if let Some(id) = &id {
                    respond_error(&mut out, id, -32601, "method not found");
                }
            }
        }
        let _ = position_of;
    }
}
