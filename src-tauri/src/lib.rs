//! Tauri desktop shell.
//!
//! The window only shows the editor/preview UI (see `../ui`). All Markdown
//! work happens in the `enhanced-markdown` core library, exposed here as a
//! set of small commands: render text to HTML, read/write files, pick files
//! with native dialogs, search a project, keep snapshots, save pasted
//! images and export DOCX/EPUB documents.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use enhanced_markdown::{
    config::registry_with_config_from_dir, DiagnosticLevel, Engine, RenderOptions,
};
use serde::Serialize;
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize)]
struct DiagnosticDto {
    level: String,
    code: String,
    message: String,
    line: usize,
    col: usize,
}

#[derive(Serialize)]
struct RenderOutput {
    html: String,
    diagnostics: Vec<DiagnosticDto>,
    metadata: HashMap<String, String>,
}

#[derive(Serialize)]
struct FileInfoDto {
    modified_ms: i64,
    len: u64,
}

#[derive(Serialize)]
struct ProjectFileDto {
    path: String,
    name: String,
    relative: String,
}

#[derive(Serialize)]
struct SearchMatchDto {
    path: String,
    line: usize,
    col: usize,
    text: String,
}

#[derive(Serialize)]
struct SnapshotDto {
    path: String,
    name: String,
    modified_ms: i64,
    len: u64,
}

#[derive(Serialize)]
struct ExportDto {
    filename: String,
    content_base64: String,
    mime: String,
}

fn engine_for(base_dir: Option<String>) -> (Engine, Vec<enhanced_markdown::Diagnostic>) {
    let dir = base_dir
        .as_deref()
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));
    let (registry, mut diags, cfg, _) = registry_with_config_from_dir(&dir);
    let variables = cfg
        .as_ref()
        .map(|c| c.variables.clone())
        .unwrap_or_default();
    let options = RenderOptions {
        standalone: true,
        base_dir: Some(dir),
        allow_include: true,
        variables,
        ..RenderOptions::default()
    };
    let _ = &mut diags;
    (Engine::with_registry(registry, options), diags)
}

fn to_dtos(diags: Vec<enhanced_markdown::Diagnostic>) -> Vec<DiagnosticDto> {
    diags
        .iter()
        .map(|d| DiagnosticDto {
            level: match d.level {
                DiagnosticLevel::Error => "error".to_string(),
                DiagnosticLevel::Warning => "warning".to_string(),
            },
            code: d.code.clone(),
            message: d.message.clone(),
            line: d.line,
            col: d.col,
        })
        .collect()
}

/// Render enhanced Markdown to a standalone HTML document.
#[tauri::command]
fn render_markdown(
    source: String,
    with_js: bool,
    title: String,
    theme: String,
    base_dir: Option<String>,
) -> RenderOutput {
    let (mut engine, config_diags) = engine_for(base_dir);
    engine.options_mut().with_js = with_js;
    engine.options_mut().title = title;
    engine.options_mut().theme = theme;
    let result = engine.render(&source);
    let mut all = config_diags;
    all.extend(result.diagnostics.clone());
    RenderOutput {
        html: result.html,
        diagnostics: to_dtos(all),
        metadata: result.metadata,
    }
}

/// Tag/attribute catalog for editor completion (built-ins + config tags).
#[tauri::command]
fn tag_catalog(base_dir: Option<String>) -> serde_json::Value {
    let (engine, _) = engine_for(base_dir);
    engine.registry().catalog_json()
}

#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("cannot read `{}`: {}", path, e))
}

#[tauri::command]
fn write_text_file(path: String, content: String) -> Result<(), String> {
    let p = Path::new(&path);
    if let Some(parent) = p.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(p, content).map_err(|e| format!("cannot write `{}`: {}", path, e))
}

#[tauri::command]
fn file_info(path: String) -> Option<FileInfoDto> {
    let md = std::fs::metadata(&path).ok()?;
    let modified_ms = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    Some(FileInfoDto {
        modified_ms,
        len: md.len(),
    })
}

fn is_skipped_dir(name: &str) -> bool {
    matches!(
        name,
        "target" | ".git" | "node_modules" | "dist" | ".enhanced-markdown"
    ) || name.starts_with('.')
}

fn walk_files(root: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        // Files are discovered in a stable order.
        let mut dirs = Vec::new();
        for path in paths {
            if path.is_dir() {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if !is_skipped_dir(&name) {
                    dirs.push(path);
                }
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| extensions.iter().any(|x| e.eq_ignore_ascii_case(x)))
                .unwrap_or(false)
            {
                out.push(path);
            }
        }
        stack.extend(dirs.into_iter().rev());
    }
    out.sort();
    out
}

#[tauri::command]
fn list_project_files(dir: String) -> Result<Vec<ProjectFileDto>, String> {
    let root = PathBuf::from(&dir);
    if !root.is_dir() {
        return Err(format!("folder `{}` does not exist", dir));
    }
    let files = walk_files(&root, &["md", "markdown", "txt"]);
    Ok(files
        .iter()
        .map(|p| ProjectFileDto {
            path: p.to_string_lossy().into_owned(),
            name: p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            relative: p
                .strip_prefix(&root)
                .unwrap_or(p)
                .to_string_lossy()
                .replace('\\', "/"),
        })
        .collect())
}

#[tauri::command]
async fn pick_open_file(app: tauri::AppHandle) -> Option<String> {
    let picked = app
        .dialog()
        .file()
        .add_filter("Markdown", &["md", "markdown", "txt"])
        .blocking_pick_file()?;
    picked.as_path().map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
async fn pick_save_file(app: tauri::AppHandle, default_name: String) -> Option<String> {
    let picked = app
        .dialog()
        .file()
        .set_file_name(&default_name)
        .blocking_save_file()?;
    picked.as_path().map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
async fn pick_folder(app: tauri::AppHandle) -> Option<String> {
    let picked = app.dialog().file().blocking_pick_folder()?;
    picked.as_path().map(|p| p.to_string_lossy().into_owned())
}

fn build_regex(query: &str, use_regex: bool, case_sensitive: bool) -> Result<regex::Regex, String> {
    let pattern = if use_regex {
        query.to_string()
    } else {
        regex::escape(query)
    };
    regex::RegexBuilder::new(&pattern)
        .case_insensitive(!case_sensitive)
        .build()
        .map_err(|e| format!("invalid search pattern: {}", e))
}

#[tauri::command]
fn search_project(
    dir: String,
    query: String,
    use_regex: bool,
    case_sensitive: bool,
) -> Result<Vec<SearchMatchDto>, String> {
    let root = PathBuf::from(&dir);
    if !root.is_dir() {
        return Err(format!("folder `{}` does not exist", dir));
    }
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let re = build_regex(&query, use_regex, case_sensitive)?;
    let mut out = Vec::new();
    for file in walk_files(
        &root,
        &[
            "md", "markdown", "txt", "toml", "json", "html", "css", "js", "rs",
        ],
    ) {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        for (idx, line) in text.lines().enumerate() {
            if let Some(m) = re.find(line) {
                let col = line[..m.start()].chars().count() + 1;
                out.push(SearchMatchDto {
                    path: file.to_string_lossy().into_owned(),
                    line: idx + 1,
                    col,
                    text: line.trim().chars().take(160).collect(),
                });
                if out.len() >= 500 {
                    return Ok(out);
                }
            }
        }
    }
    Ok(out)
}

fn save_snapshot_inner(path: &Path, content: &str) -> Result<PathBuf, String> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let history = parent.join(".enhanced-markdown").join("history");
    std::fs::create_dir_all(&history).map_err(|e| e.to_string())?;
    let stamp = snapshot_stamp();
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "document".to_string());
    let target = history.join(format!("{}-{}.md", stem, stamp));
    std::fs::write(&target, content).map_err(|e| e.to_string())?;
    Ok(target)
}

fn snapshot_stamp() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs() as i64;
    let days = secs.div_euclid(86400);
    let tod = secs.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}-{:03}",
        y,
        m,
        d,
        tod / 3600,
        (tod % 3600) / 60,
        tod % 60,
        now.subsec_millis()
    )
}

fn civil_from_days(z_in: i64) -> (i64, u32, u32) {
    let z = z_in + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[tauri::command]
fn save_snapshot(path: String, content: String) -> Result<String, String> {
    let target = save_snapshot_inner(Path::new(&path), &content)?;
    Ok(target.to_string_lossy().into_owned())
}

#[tauri::command]
fn list_snapshots(path: String) -> Vec<SnapshotDto> {
    let parent = Path::new(&path)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let history = parent.join(".enhanced-markdown").join("history");
    let Ok(entries) = std::fs::read_dir(&history) else {
        return Vec::new();
    };
    let mut out: Vec<SnapshotDto> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter_map(|p| {
            let md = std::fs::metadata(&p).ok()?;
            let modified_ms = md
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            Some(SnapshotDto {
                name: p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                path: p.to_string_lossy().into_owned(),
                modified_ms,
                len: md.len(),
            })
        })
        .collect();
    out.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms));
    out
}

#[tauri::command]
fn delete_snapshot(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    let check = p.to_string_lossy().replace('\\', "/");
    if !check.contains("/.enhanced-markdown/history/") {
        return Err("only snapshot files can be deleted here".to_string());
    }
    std::fs::remove_file(&p).map_err(|e| format!("cannot delete snapshot: {}", e))
}

#[tauri::command]
fn replace_project(
    dir: String,
    query: String,
    replacement: String,
    use_regex: bool,
    case_sensitive: bool,
) -> Result<usize, String> {
    let root = PathBuf::from(&dir);
    if !root.is_dir() {
        return Err(format!("folder `{}` does not exist", dir));
    }
    let re = build_regex(&query, use_regex, case_sensitive)?;
    let mut changed_files = 0usize;
    for file in walk_files(&root, &["md", "markdown", "txt"]) {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let new_text = if use_regex {
            re.replace_all(&text, replacement.as_str()).into_owned()
        } else {
            re.replace_all(&text, regex::NoExpand(&replacement))
                .into_owned()
        };
        if new_text != text {
            let _ = save_snapshot_inner(&file, &text);
            std::fs::write(&file, &new_text).map_err(|e| e.to_string())?;
            changed_files += 1;
        }
    }
    Ok(changed_files)
}

#[tauri::command]
fn copy_asset(source_path: String, dest_dir: String) -> Result<String, String> {
    let src = Path::new(&source_path);
    let dir = PathBuf::from(&dest_dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file_name = src
        .file_name()
        .ok_or_else(|| "source has no file name".to_string())?
        .to_string_lossy()
        .into_owned();
    let stem = Path::new(&file_name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "asset".to_string());
    let ext = Path::new(&file_name)
        .extension()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut candidate = dir.join(&file_name);
    let mut n = 1usize;
    while candidate.exists() {
        let name = if ext.is_empty() {
            format!("{}-{}", stem, n)
        } else {
            format!("{}-{}.{}", stem, n, ext)
        };
        candidate = dir.join(name);
        n += 1;
    }
    std::fs::copy(src, &candidate).map_err(|e| format!("cannot copy asset: {}", e))?;
    Ok(candidate
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or(file_name))
}

#[tauri::command]
fn save_binary_asset(
    dest_dir: String,
    extension: String,
    content_base64: String,
) -> Result<String, String> {
    let dir = PathBuf::from(&dest_dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let ext: String = extension
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let ext = if ext.is_empty() {
        "png".to_string()
    } else {
        ext
    };
    let bytes = STANDARD
        .decode(content_base64.as_bytes())
        .map_err(|e| format!("cannot decode image data: {}", e))?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut candidate = dir.join(format!("pasted-{}.{}", nanos, ext));
    let mut n = 1usize;
    while candidate.exists() {
        candidate = dir.join(format!("pasted-{}-{}.{}", nanos, n, ext));
        n += 1;
    }
    std::fs::write(&candidate, bytes).map_err(|e| e.to_string())?;
    Ok(candidate
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default())
}

/// Export the current document as HTML/DOCX/EPUB bytes encoded as base64.
#[tauri::command]
fn export_binary(
    source: String,
    format: String,
    title: String,
    base_dir: Option<String>,
) -> Result<ExportDto, String> {
    let fmt = format.to_ascii_lowercase();
    if !matches!(fmt.as_str(), "html" | "docx" | "epub") {
        return Err(format!("unknown export format `{}`", format));
    }
    let dir = base_dir
        .as_deref()
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));
    let (registry, _diags, cfg, _) = registry_with_config_from_dir(&dir);
    let variables = cfg
        .as_ref()
        .map(|c| c.variables.clone())
        .unwrap_or_default();
    let fragment_engine = Engine::with_registry(
        registry,
        RenderOptions {
            base_dir: Some(dir.clone()),
            allow_include: true,
            variables,
            ..RenderOptions::default()
        },
    );
    let fragment = fragment_engine.render(&source).html;
    let stem = if title.trim().is_empty() {
        "document".to_string()
    } else {
        title.trim().to_string()
    };
    let (bytes, ext, mime): (Vec<u8>, &str, &str) = match fmt.as_str() {
        "docx" => (
            enhanced_markdown::export::html_to_docx(&fragment, &stem)?,
            "docx",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        ),
        "epub" => (
            enhanced_markdown::export::html_to_epub(&fragment, &stem)?,
            "epub",
            "application/epub+zip",
        ),
        _ => (
            {
                let (mut engine, _) = engine_for(base_dir.clone());
                engine.options_mut().title = stem.clone();
                engine.render(&source).html.into_bytes()
            },
            "html",
            "text/html;charset=utf-8",
        ),
    };
    Ok(ExportDto {
        filename: format!("{}.{}", stem, ext),
        content_base64: STANDARD.encode(bytes),
        mime: mime.to_string(),
    })
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            render_markdown,
            tag_catalog,
            read_text_file,
            write_text_file,
            file_info,
            list_project_files,
            pick_open_file,
            pick_save_file,
            pick_folder,
            search_project,
            replace_project,
            save_snapshot,
            list_snapshots,
            delete_snapshot,
            copy_asset,
            save_binary_asset,
            export_binary
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Enhanced Markdown desktop app");
}
