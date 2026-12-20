//! `emd` CLI: convert enhanced Markdown to HTML/DOCX/EPUB, check documents,
//! watch/serve files, initialise projects and print shell completions.
//!
//! ```text
//! emd convert <input.md|dir|-> [-o out] [--format html|docx|epub]
//!             [--standalone] [--with-js] [--strict] [--title T] [--theme T]
//!             [--minify] [--no-include] [--check-links] [--config emd.toml]
//!             [--diagnostics text|json]
//! emd check <input.md|-> [--strict] [--config emd.toml] [--diagnostics text|json]
//! emd watch <input.md|dir> [-o out.html|outdir] [convert options]
//! emd serve <input.md> [--port 8000] [convert options]
//! emd init [dir] [--force]
//! emd completions <powershell|bash|zsh>
//! ```
//! Exit codes: 0 ok, 1 diagnostics errors, 2 usage/IO errors.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use enhanced_markdown::config::{
    find_project_config, registry_with_config_from_dir, ProjectConfig,
};
use enhanced_markdown::{Diagnostic, DiagnosticLevel, Engine, RenderOptions};

const USAGE: &str = "emd — enhanced-markdown converter\n\
\n\
USAGE:\n\
  emd convert <input.md|dir|-> [-o <output>] [--format html|docx|epub]\n\
        [--standalone] [--with-js] [--strict] [--minify] [--check-links]\n\
        [--title <text>] [--theme light|dark|sepia|contrast] [--no-include]\n\
        [--config <emd.toml>] [--diagnostics text|json]\n\
  emd check <input.md|-> [--strict] [--check-links] [--config <emd.toml>] [--diagnostics text|json]\n\
  emd watch <input.md|dir> [-o <output>] [convert options]\n\
  emd serve <input.md> [--port 8000] [convert options]\n\
  emd init [dir] [--force]\n\
  emd completions <powershell|bash|zsh>\n\
  emd docs <input-dir> [output-dir] [--title <text>] [--theme <name>] [--no-js] [--strict] [--clean] [--config <emd.toml>]\n\
\n\
OPTIONS:\n\
  -o, --output <path>     Output file (convert) or directory (watch/batch)\n\
  --format <fmt>          html (default), docx or epub\n\
  --standalone            Full HTML document with inlined CSS\n\
  --with-js               Include progressive-enhancement script\n\
  --strict                Fail on error diagnostics\n\
  --theme <name>          light | dark | sepia | contrast\n\
  --minify                Minify inlined CSS/JS in standalone output\n\
  --check-links           Warn/error on broken local links, images, includes\n\
  --no-include            Disable <include> file insertion\n\
  --config <path>         Config file (default: emd.toml searched upward)\n\
  --diagnostics <fmt>     text (default) or json\n\
  --port <n>              Port for serve (default 8000)\n";

#[derive(Debug, Default, Clone)]
struct CommonArgs {
    input: Option<String>,
    output: Option<String>,
    standalone: bool,
    with_js: bool,
    strict: bool,
    title: Option<String>,
    theme: Option<String>,
    format: Option<String>,
    minify: bool,
    check_links: bool,
    no_include: bool,
    config: Option<String>,
    diagnostics_format: Option<String>,
    port: Option<u16>,
    force: bool,
}

fn parse_args(args: &[String], allow_output: bool) -> Result<CommonArgs, String> {
    let mut out = CommonArgs::default();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let take_value = |i: &mut usize, flag: &str| -> Result<String, String> {
            *i += 1;
            args.get(*i)
                .cloned()
                .ok_or_else(|| format!("missing value for {}", flag))
        };
        match a.as_str() {
            "-o" | "--output" => {
                if !allow_output {
                    return Err(format!("option {} is not supported by this command", a));
                }
                out.output = Some(take_value(&mut i, a)?);
            }
            "--standalone" => out.standalone = true,
            "--with-js" => out.with_js = true,
            "--strict" => out.strict = true,
            "--minify" => out.minify = true,
            "--check-links" => out.check_links = true,
            "--no-include" => out.no_include = true,
            "--force" => out.force = true,
            "--title" => out.title = Some(take_value(&mut i, a)?),
            "--theme" => out.theme = Some(take_value(&mut i, a)?),
            "--format" => out.format = Some(take_value(&mut i, a)?),
            "--diagnostics" => out.diagnostics_format = Some(take_value(&mut i, a)?),
            "--config" => out.config = Some(take_value(&mut i, a)?),
            "--port" => {
                let v = take_value(&mut i, a)?;
                out.port = Some(v.parse().map_err(|_| format!("invalid port `{}`", v))?);
            }
            _ if a.starts_with("--output=") => {
                if !allow_output {
                    return Err("option --output is not supported by this command".into());
                }
                out.output = Some(a["--output=".len()..].to_string());
            }
            _ if a.starts_with("--title=") => out.title = Some(a["--title=".len()..].to_string()),
            _ if a.starts_with("--theme=") => out.theme = Some(a["--theme=".len()..].to_string()),
            _ if a.starts_with("--format=") => {
                out.format = Some(a["--format=".len()..].to_string())
            }
            _ if a.starts_with("--diagnostics=") => {
                out.diagnostics_format = Some(a["--diagnostics=".len()..].to_string())
            }
            _ if a.starts_with("--config=") => {
                out.config = Some(a["--config=".len()..].to_string())
            }
            _ if a.starts_with("--port=") => {
                let v = &a["--port=".len()..];
                out.port = Some(v.parse().map_err(|_| format!("invalid port `{}`", v))?);
            }
            _ if a.starts_with('-') && a != "-" => {
                return Err(format!("unknown option `{}`", a));
            }
            _ => {
                if out.input.is_some() {
                    return Err(format!("unexpected argument `{}`", a));
                }
                out.input = Some(a.clone());
            }
        }
        i += 1;
    }
    Ok(out)
}

fn read_input(path: &str) -> Result<String, String> {
    if path == "-" {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("failed to read stdin: {}", e))?;
        Ok(buf)
    } else {
        std::fs::read_to_string(path).map_err(|e| format!("failed to read `{}`: {}", path, e))
    }
}

fn diagnostics_json(diagnostics: &[Diagnostic]) -> String {
    let items: Vec<serde_json::Value> = diagnostics
        .iter()
        .map(|d| {
            serde_json::json!({
                "level": match d.level { DiagnosticLevel::Error => "error", DiagnosticLevel::Warning => "warning" },
                "code": d.code,
                "message": d.message,
                "line": d.line,
                "col": d.col,
            })
        })
        .collect();
    serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".to_string())
}

fn print_diagnostics(diagnostics: &[Diagnostic], format: &str, to_stdout: bool) {
    if format == "json" {
        let text = diagnostics_json(diagnostics);
        if to_stdout {
            println!("{}", text);
        } else {
            eprintln!("{}", text);
        }
        return;
    }
    for d in diagnostics {
        eprintln!("{}", d);
    }
}

fn diag_format(parsed: &CommonArgs) -> String {
    match parsed.diagnostics_format.as_deref() {
        Some("json") => "json".to_string(),
        Some(other) => other.to_string(),
        None => "text".to_string(),
    }
}

/// Find/load project config for an input path.
/// Returns (config, config_dir). Explicit --config wins.
fn load_config_for(
    parsed: &CommonArgs,
    input_path: &str,
) -> Result<(Option<ProjectConfig>, Option<PathBuf>), String> {
    if let Some(cfg_path) = &parsed.config {
        let cfg = ProjectConfig::load_from(Path::new(cfg_path))?;
        let dir = Path::new(cfg_path)
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        return Ok((Some(cfg), Some(dir)));
    }
    let start_dir = if input_path == "-" {
        std::env::current_dir().map_err(|e| e.to_string())?
    } else {
        let p = Path::new(input_path);
        let dir = if p.is_dir() {
            p.to_path_buf()
        } else {
            p.parent()
                .map(|parent| {
                    if parent.as_os_str().is_empty() {
                        PathBuf::from(".")
                    } else {
                        parent.to_path_buf()
                    }
                })
                .unwrap_or_else(|| PathBuf::from("."))
        };
        if dir.is_absolute() {
            dir
        } else {
            std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join(dir)
        }
    };
    let (cfg, dir) = match find_project_config(&start_dir) {
        Some(pair) => pair,
        None => (ProjectConfig::default(), start_dir),
    };
    Ok((Some(cfg), Some(dir)))
}

fn build_engine(
    parsed: &CommonArgs,
    input_path: &str,
) -> Result<(Engine, Vec<Diagnostic>, ProjectConfig, PathBuf), String> {
    let (config, config_dir) = load_config_for(parsed, input_path)?;
    let config = config.unwrap_or_default();
    let config_dir = config_dir.unwrap_or_else(|| PathBuf::from("."));

    // Registry: built-ins + template components from the found config.
    // registry_with_config_from_dir searches upward itself; when an explicit
    // --config was given we add its components manually.
    let input_dir = if input_path == "-" {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    } else {
        config_dir.clone()
    };
    let (mut registry, mut diags, found_cfg, _) = registry_with_config_from_dir(&input_dir);
    if parsed.config.is_some() {
        for comp in &config.components {
            let component = enhanced_markdown::config::template_component(comp);
            if let Err(e) = registry.register(&comp.name, component) {
                diags.push(Diagnostic::coded(
                    DiagnosticLevel::Error,
                    format!("config component `{}`: {}", comp.name, e),
                    1,
                    1,
                    "DM201",
                ));
            }
        }
    }
    let effective_cfg = if parsed.config.is_some() {
        config.clone()
    } else {
        found_cfg.unwrap_or_else(|| config.clone())
    };

    let stdin = input_path == "-";
    let base_dir = if stdin {
        Some(std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
    } else {
        Some(config_dir.clone())
    };

    let settings = &effective_cfg.settings;
    let mut options = RenderOptions {
        strict: parsed.strict || settings.strict.unwrap_or(false),
        with_js: parsed.with_js || settings.with_js.unwrap_or(false),
        standalone: parsed.standalone || settings.standalone.unwrap_or(false),
        theme: parsed
            .theme
            .clone()
            .or_else(|| settings.theme.clone())
            .unwrap_or_else(|| "light".to_string()),
        title: parsed
            .title
            .clone()
            .or_else(|| settings.title.clone())
            .unwrap_or_default(),
        variables: effective_cfg.variables.clone(),
        base_dir,
        allow_include: !parsed.no_include,
        minify: parsed.minify || settings.minify.unwrap_or(false),
        ..RenderOptions::default()
    };
    if options.title.is_empty() && !stdin && effective_cfg.settings.title.is_none() {
        // Keep the empty sentinel: Engine falls back to frontmatter title.
        options.title = String::new();
    }
    Ok((
        Engine::with_registry(registry, options),
        diags,
        effective_cfg,
        config_dir,
    ))
}

fn check_links(source: &str, base_dir: &Path) -> Vec<Diagnostic> {
    use enhanced_markdown::parser::{is_in_ranges, parse_open_tag, protected_ranges};
    let mut diags = Vec::new();
    let frontmatter = enhanced_markdown::parse_frontmatter(source);
    let body = &source[frontmatter.body_start..];
    let headings = enhanced_markdown::collect_headings(body);
    let ids: std::collections::HashSet<&str> = headings.iter().map(|h| h.id.as_str()).collect();
    let protected = protected_ranges(body);

    let check_target = |target: &str, line: usize, col: usize, diags: &mut Vec<Diagnostic>| {
        let target = target.trim().trim_matches(|c| c == '<' || c == '>');
        if target.is_empty() || target.starts_with("mailto:") || target.starts_with("tel:") {
            return;
        }
        if let Some(anchor) = target.strip_prefix('#') {
            if !ids.contains(anchor) {
                diags.push(Diagnostic::coded(
                    DiagnosticLevel::Warning,
                    format!("link anchor `#{}...` not found in this document", anchor),
                    line,
                    col,
                    "DM301",
                ));
            }
            return;
        }
        let is_url = target.contains("://") || target.starts_with("data:");
        if is_url {
            return;
        }
        let path_part = target.split(['?', '#']).next().unwrap_or(target);
        if path_part.is_empty() {
            return;
        }
        let decoded = path_part.replace("%20", " ");
        let full = base_dir.join(&decoded);
        if !full.exists() {
            diags.push(Diagnostic::coded(
                DiagnosticLevel::Warning,
                format!("linked file `{}` was not found", target),
                line,
                col,
                "DM302",
            ));
        }
    };

    // Markdown links/images: ](target)
    let mut search = 0usize;
    while let Some(pos) = body[search..].find("](") {
        let start = search + pos;
        if !is_in_ranges(start, &protected) {
            if let Some(end_rel) = body[start + 2..].find(')') {
                let inside = &body[start + 2..start + 2 + end_rel];
                let target = inside.split_whitespace().next().unwrap_or("");
                let before = &body[..start];
                let line = before.matches('\n').count() + 1 + frontmatter.line_offset;
                let col = before
                    .rsplit('\n')
                    .next()
                    .map(|l| l.chars().count() + 1)
                    .unwrap_or(1);
                check_target(target, line, col, &mut diags);
            }
        }
        search = start + 2;
    }

    // Component attributes: src/href/url/before/after/image/poster
    let bytes = body.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'<' && !is_in_ranges(i, &protected) {
            if let Some(tag) = parse_open_tag(body, i) {
                for attr in ["src", "href", "url", "before", "after", "image", "poster"] {
                    if let Some(v) = tag.attrs.get_str(attr) {
                        let before = &body[..i];
                        let line = before.matches('\n').count() + 1 + frontmatter.line_offset;
                        let col = before
                            .rsplit('\n')
                            .next()
                            .map(|l| l.chars().count() + 1)
                            .unwrap_or(1);
                        check_target(v, line, col, &mut diags);
                    }
                }
                i = tag.end;
                continue;
            }
        }
        i += 1;
    }
    diags
}

fn hash_source(parts: &[&str]) -> u64 {
    let mut h = DefaultHasher::new();
    for p in parts {
        p.hash(&mut h);
        0u8.hash(&mut h);
    }
    h.finish()
}

struct ConvertOutcome {
    code: i32,
}

fn render_fragment_for_export(
    parsed: &CommonArgs,
    input_path: &str,
    source: &str,
) -> Result<String, String> {
    let mut p = parsed.clone();
    p.standalone = false;
    p.with_js = false;
    p.format = Some("html".to_string());
    let (engine, _diags, _cfg, _dir) = build_engine(&p, input_path)?;
    Ok(engine.render(source).html)
}

/// Convert one input (file or stdin) and write the result. `cache` enables
/// skipping unchanged work inside a single watch/batch process.
fn convert_one(
    parsed: &CommonArgs,
    input_path: &str,
    output: Option<&Path>,
    mut cache: Option<&mut HashMap<PathBuf, u64>>,
) -> ConvertOutcome {
    let source = match read_input(input_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {}", e);
            return ConvertOutcome { code: 2 };
        }
    };
    let format = parsed.format.clone().unwrap_or_else(|| "html".to_string());
    let (engine, mut diags, _cfg, base_dir) = match build_engine(parsed, input_path) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {}", e);
            return ConvertOutcome { code: 2 };
        }
    };

    if parsed.check_links {
        diags.extend(check_links(&source, &base_dir));
    }

    // Cache key: source + relevant rendering choices.
    let cache_key = hash_source(&[
        &source,
        &format,
        if engine_options_standalone(parsed) {
            "1"
        } else {
            "0"
        },
        parsed.theme.as_deref().unwrap_or(""),
        if parsed.minify { "1" } else { "0" },
    ]);
    if let (Some(map), Some(out_path)) = (cache.as_ref(), output) {
        if map.get(Path::new(input_path)) == Some(&cache_key) && out_path.exists() {
            return ConvertOutcome { code: 0 };
        }
    }

    let result = engine.render(&source);
    diags.extend(result.diagnostics.clone());
    let fmt = diag_format(parsed);
    print_diagnostics(&diags, &fmt, false);

    let strict = engine.options().strict || parsed.strict;
    let has_errors = diags.iter().any(|d| d.level == DiagnosticLevel::Error);
    if strict && has_errors {
        return ConvertOutcome { code: 1 };
    }

    let title = result
        .metadata
        .get("title")
        .cloned()
        .or_else(|| parsed.title.clone())
        .unwrap_or_else(|| "Document".to_string());

    let bytes: Vec<u8> = match format.as_str() {
        "docx" => {
            let fragment = match render_fragment_for_export(parsed, input_path, &source) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("error: {}", e);
                    return ConvertOutcome { code: 2 };
                }
            };
            match enhanced_markdown::export::html_to_docx(&fragment, &title) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("error: docx export failed: {}", e);
                    return ConvertOutcome { code: 2 };
                }
            }
        }
        "epub" => {
            let fragment = match render_fragment_for_export(parsed, input_path, &source) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("error: {}", e);
                    return ConvertOutcome { code: 2 };
                }
            };
            match enhanced_markdown::export::html_to_epub(&fragment, &title) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("error: epub export failed: {}", e);
                    return ConvertOutcome { code: 2 };
                }
            }
        }
        "html" => {
            if output.is_some() {
                result.html.into_bytes()
            } else {
                result.html.into_bytes()
            }
        }
        other => {
            eprintln!("error: unknown format `{}` (use html, docx or epub)", other);
            return ConvertOutcome { code: 2 };
        }
    };

    if let (Some(map), Some(out_path)) = (cache.as_mut(), output) {
        map.insert(PathBuf::from(input_path), cache_key);
        let _ = out_path;
    }

    match output {
        Some(path) => {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = std::fs::create_dir_all(parent);
                }
            }
            match std::fs::write(path, &bytes) {
                Ok(()) => ConvertOutcome { code: 0 },
                Err(e) => {
                    eprintln!("error: failed to write `{}`: {}", path.display(), e);
                    ConvertOutcome { code: 2 }
                }
            }
        }
        None => {
            let stdout = std::io::stdout();
            let mut lock = stdout.lock();
            let _ = lock.write_all(&bytes);
            if format == "html" && !bytes.ends_with(b"\n") {
                let _ = lock.write_all(b"\n");
            }
            ConvertOutcome { code: 0 }
        }
    }
}

fn engine_options_standalone(parsed: &CommonArgs) -> bool {
    parsed.standalone
}

fn engine_base_dir(parsed: &CommonArgs, input_path: &str) -> Option<PathBuf> {
    if input_path == "-" {
        return std::env::current_dir().ok();
    }
    let _ = parsed;
    let p = Path::new(input_path);
    let dir = p.parent().filter(|x| !x.as_os_str().is_empty());
    match dir {
        Some(d) if d.is_absolute() => Some(d.to_path_buf()),
        Some(d) => std::env::current_dir().ok().map(|cwd| cwd.join(d)),
        None => std::env::current_dir().ok(),
    }
}

fn collect_markdown_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                stack.push(path);
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| matches!(e.to_ascii_lowercase().as_str(), "md" | "markdown" | "txt"))
                .unwrap_or(false)
            {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn default_output_for(input: &Path, format: &str) -> PathBuf {
    let ext = match format {
        "docx" => "docx",
        "epub" => "epub",
        _ => "html",
    };
    input.with_extension(ext)
}

fn run_convert(args: &[String]) -> i32 {
    let parsed = match parse_args(args, true) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {}\n\n{}", e, USAGE);
            return 2;
        }
    };
    let Some(input_path) = parsed.input.clone() else {
        eprintln!("error: missing input\n\n{}", USAGE);
        return 2;
    };
    let format = parsed.format.clone().unwrap_or_else(|| "html".to_string());
    if !matches!(format.as_str(), "html" | "docx" | "epub") {
        eprintln!(
            "error: unknown format `{}` (use html, docx or epub)",
            format
        );
        return 2;
    }
    let diag_fmt = diag_format(&parsed);
    if diag_fmt != "text" && diag_fmt != "json" {
        eprintln!("error: unknown diagnostics format `{}`", diag_fmt);
        return 2;
    }

    let input = Path::new(&input_path);
    if input_path != "-" && input.is_dir() {
        // Batch mode: directory in, directory out.
        let out_dir = match &parsed.output {
            Some(o) => PathBuf::from(o),
            None => {
                let mut p = input.to_path_buf();
                let name = p
                    .file_name()
                    .map(|n| format!("{}-html", n.to_string_lossy()))
                    .unwrap_or_else(|| "output".into());
                p.set_file_name(name);
                p
            }
        };
        let files = collect_markdown_files(input);
        if files.is_empty() {
            eprintln!("warning: no Markdown files found in `{}`", input.display());
            return 0;
        }
        let mut cache: HashMap<PathBuf, u64> = HashMap::new();
        let mut ok = 0usize;
        let mut failed = 0usize;
        for file in &files {
            let rel = file.strip_prefix(input).unwrap_or(file);
            let out_path = out_dir.join(default_output_for(rel, &format));
            let outcome = convert_one(
                &parsed,
                &file.to_string_lossy(),
                Some(&out_path),
                Some(&mut cache),
            );
            if outcome.code == 0 {
                ok += 1;
            } else {
                failed += 1;
            }
        }
        eprintln!("converted {} file(s), {} failed", ok, failed);
        return if failed > 0 { 1 } else { 0 };
    }

    let output_path = parsed.output.as_deref().map(Path::new);
    convert_one(&parsed, &input_path, output_path, None).code
}

fn run_check(args: &[String]) -> i32 {
    let parsed = match parse_args(args, false) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {}\n\n{}", e, USAGE);
            return 2;
        }
    };
    let Some(input_path) = parsed.input.clone() else {
        eprintln!("error: missing input\n\n{}", USAGE);
        return 2;
    };
    let source = match read_input(&input_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {}", e);
            return 2;
        }
    };
    let (engine, mut diags, _cfg, base_dir) = match build_engine(&parsed, &input_path) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {}", e);
            return 2;
        }
    };
    if parsed.check_links {
        diags.extend(check_links(&source, &base_dir));
    }
    let result = engine.render(&source);
    diags.extend(result.diagnostics);
    let fmt = diag_format(&parsed);
    let strict = parsed.strict;
    let failed = diags.iter().any(|d| d.level == DiagnosticLevel::Error)
        || (strict && diags.iter().any(|d| d.level == DiagnosticLevel::Warning));
    if fmt == "json" {
        print_diagnostics(&diags, "json", true);
    } else {
        print_diagnostics(&diags, "text", false);
        if !failed {
            if diags.is_empty() {
                println!("{}: OK (no diagnostics)", input_path);
            } else {
                println!("{}: OK with {} warning(s)", input_path, diags.len());
            }
        }
    }
    if failed {
        1
    } else {
        0
    }
}

fn file_stamp(path: &Path) -> Option<(u64, u64)> {
    let md = std::fs::metadata(path).ok()?;
    let modified = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    Some((modified, md.len()))
}

fn run_watch(args: &[String]) -> i32 {
    let parsed = match parse_args(args, true) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {}\n\n{}", e, USAGE);
            return 2;
        }
    };
    let Some(input_path) = parsed.input.clone() else {
        eprintln!("error: missing input\n\n{}", USAGE);
        return 2;
    };
    let format = parsed.format.clone().unwrap_or_else(|| "html".to_string());
    let input = Path::new(&input_path);
    if !input.exists() {
        eprintln!("error: input `{}` does not exist", input_path);
        return 2;
    }
    let mut targets: HashMap<PathBuf, PathBuf> = HashMap::new();
    if input.is_dir() {
        let out_dir: PathBuf = match &parsed.output {
            Some(o) => PathBuf::from(o),
            None => {
                let mut p = input.to_path_buf();
                let name = p
                    .file_name()
                    .map(|n| format!("{}-html", n.to_string_lossy()))
                    .unwrap_or_else(|| "output".into());
                p.set_file_name(name);
                p
            }
        };
        for f in collect_markdown_files(input) {
            let rel = f.strip_prefix(input).unwrap_or(&f).to_path_buf();
            targets.insert(f, out_dir.join(default_output_for(&rel, &format)));
        }
    } else {
        let out = match &parsed.output {
            Some(o) => PathBuf::from(o),
            None => default_output_for(input, &format),
        };
        targets.insert(input.to_path_buf(), out);
    }
    if targets.is_empty() {
        eprintln!("warning: no Markdown files to watch");
        return 0;
    }
    eprintln!("watching {} file(s), press Ctrl+C to stop", targets.len());
    let mut cache: HashMap<PathBuf, u64> = HashMap::new();
    let mut stamps: HashMap<PathBuf, Option<(u64, u64)>> = HashMap::new();
    for (src, dst) in &targets {
        convert_one(&parsed, &src.to_string_lossy(), Some(dst), Some(&mut cache));
        stamps.insert(src.clone(), file_stamp(src));
    }
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let mut changed: Vec<PathBuf> = Vec::new();
        for src in targets.keys() {
            let now = file_stamp(src);
            if stamps.get(src) != Some(&now) {
                stamps.insert(src.clone(), now);
                changed.push(src.clone());
            }
        }
        for src in changed {
            if let Some(dst) = targets.get(&src).cloned() {
                eprintln!("changed: {}", src.display());
                convert_one(
                    &parsed,
                    &src.to_string_lossy(),
                    Some(&dst),
                    Some(&mut cache),
                );
            }
        }
    }
}

fn content_type_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "pdf" => "application/pdf",
        "md" => "text/markdown; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status,
        content_type,
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
}

fn handle_client(mut stream: TcpStream, parsed: &CommonArgs, input_path: &str) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() {
        return;
    }
    // Drain headers (not used beyond the request line in this tiny server).
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                if line.trim().is_empty() {
                    break;
                }
            }
        }
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    let raw_path = parts.get(1).copied().unwrap_or("/");
    let path_only = raw_path.split('?').next().unwrap_or("/");

    if path_only == "/" || path_only == "/index.html" {
        let source = match read_input(input_path) {
            Ok(s) => s,
            Err(e) => {
                respond(
                    &mut stream,
                    "500 Internal Server Error",
                    "text/plain; charset=utf-8",
                    e.as_bytes(),
                );
                return;
            }
        };
        let mut serve_parsed = parsed.clone();
        serve_parsed.standalone = true;
        let (engine, mut diags, _cfg, base_dir) = match build_engine(&serve_parsed, input_path) {
            Ok(v) => v,
            Err(e) => {
                respond(
                    &mut stream,
                    "500 Internal Server Error",
                    "text/plain; charset=utf-8",
                    e.as_bytes(),
                );
                return;
            }
        };
        if serve_parsed.check_links {
            diags.extend(check_links(&source, &base_dir));
        }
        let result = engine.render(&source);
        diags.extend(result.diagnostics);
        print_diagnostics(&diags, "text", false);
        respond(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            result.html.as_bytes(),
        );
        return;
    }
    if path_only == "/favicon.ico" {
        respond(&mut stream, "204 No Content", "image/x-icon", &[]);
        return;
    }
    // Static local assets under the document folder.
    let base = engine_base_dir(parsed, input_path).unwrap_or_else(|| PathBuf::from("."));
    let rel = path_only.trim_start_matches('/');
    let decoded = rel.replace("%20", " ");
    let candidate = base.join(&decoded);
    if let Ok(canon) = candidate.canonicalize() {
        if let Ok(root) = base.canonicalize() {
            if canon.starts_with(&root) && canon.is_file() {
                if let Ok(bytes) = std::fs::read(&canon) {
                    respond(&mut stream, "200 OK", content_type_for(&canon), &bytes);
                    return;
                }
            }
        }
    }
    respond(
        &mut stream,
        "404 Not Found",
        "text/plain; charset=utf-8",
        b"not found",
    );
}

fn run_serve(args: &[String]) -> i32 {
    let parsed = match parse_args(args, false) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {}\n\n{}", e, USAGE);
            return 2;
        }
    };
    let Some(input_path) = parsed.input.clone() else {
        eprintln!("error: missing input\n\n{}", USAGE);
        return 2;
    };
    if input_path == "-" || Path::new(&input_path).is_dir() {
        eprintln!("error: serve needs a single Markdown file");
        return 2;
    }
    let start_port = parsed.port.unwrap_or(8000);
    let mut listener = None;
    for port in start_port..start_port.saturating_add(10) {
        match TcpListener::bind(("127.0.0.1", port)) {
            Ok(l) => {
                listener = Some((l, port));
                break;
            }
            Err(_) => continue,
        }
    }
    let Some((listener, port)) = listener else {
        eprintln!("error: no free port in {}..{}", start_port, start_port + 9);
        return 2;
    };
    println!(
        "serving http://127.0.0.1:{}/ ({}), press Ctrl+C to stop",
        port, input_path
    );
    for stream in listener.incoming() {
        match stream {
            Ok(s) => handle_client(s, &parsed, &input_path),
            Err(e) => eprintln!("connection error: {}", e),
        }
    }
    0
}

const INIT_CONFIG: &str = "# enhanced-markdown project config\n\
# title = \"Мой документ\"\n\
# standalone = true\n\
# with_js = true\n\
# theme = \"light\"\n\
# strict = false\n\
\n\
# [variables]\n\
# version = \"1.0\"\n\
\n\
# Example of a template component (no Rust code needed):\n\
# [[components]]\n\
# name = \"price-card\"\n\
# content_mode = \"markdown\"\n\
# template = \"<article class=\\\"price-card\\\"><h3>{{attr:title}}</h3><b>{{attr:price}} ₽</b>{{content}}</article>\"\n\
# [[components.schema]]\n\
# name = \"title\"\n\
# type = \"text\"\n\
# required = true\n\
# [[components.schema]]\n\
# name = \"price\"\n\
# type = \"integer\"\n\
# required = true\n";

const INIT_DEMO: &str = "# Мой документ\n\n<callout type=\"tip\" title=\"Совет\">Начните писать здесь обычный Markdown.</callout>\n\n<spoiler title=\"Подробности\">Скрытый текст.</spoiler>\n";

fn run_init(args: &[String]) -> i32 {
    let parsed = match parse_args(args, false) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {}\n\n{}", e, USAGE);
            return 2;
        }
    };
    let dir = PathBuf::from(parsed.input.clone().unwrap_or_else(|| ".".to_string()));
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("error: cannot create `{}`: {}", dir.display(), e);
        return 2;
    }
    let mut created = 0usize;
    let mut write_file = |rel: &str, content: &str| -> i32 {
        let path = dir.join(rel);
        if path.exists() && !parsed.force {
            eprintln!("skip (exists): {}", path.display());
            return 0;
        }
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::write(&path, content) {
            Ok(()) => {
                created += 1;
                println!("created {}", path.display());
                0
            }
            Err(e) => {
                eprintln!("error: cannot write {}: {}", path.display(), e);
                2
            }
        }
    };
    let mut code = write_file("emd.toml", INIT_CONFIG);
    code = write_file("examples/demo.md", INIT_DEMO).max(code);
    code = write_file(".gitignore", "/target\n/dist\n").max(code);
    if code == 0 {
        println!(
            "project ready in {} ({} file(s) written)",
            dir.display(),
            created
        );
    }
    code
}

fn run_completions(args: &[String]) -> i32 {
    let shell = args.first().map(|s| s.to_ascii_lowercase());
    let script = match shell.as_deref() {
        Some("powershell") => "# emd completions for PowerShell (generated by emd)\nRegister-ArgumentCompleter -CommandName emd -ScriptBlock {\n  param($wordToComplete, $commandAst, $cursorPosition)\n  @('convert','check','watch','serve','init','completions','--help','--version','--standalone','--with-js','--strict','--format','--output','--title','--theme','--minify','--check-links','--config','--diagnostics','--port') | Where-Object { $_ -like \"$wordToComplete*\" } | ForEach-Object { [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_) }\n}\n",
        Some("bash") => "# emd completions for bash (generated by emd)\n_emd() {\n  local cur=\"${COMP_WORDS[COMP_CWORD]}\"\n  local opts=\"convert check watch serve init completions --help --version --standalone --with-js --strict --format --output --title --theme --minify --check-links --config --diagnostics --port\"\n  COMPREPLY=( $(compgen -W \"$opts\" -- \"$cur\") )\n}\ncomplete -F _emd emd\n",
        Some("zsh") => "#compdef emd\n_emd() {\n  local -a commands=(convert check watch serve init completions)\n  _arguments '1:command:($commands)' '*::arg:_files'\n}\n_emd \"$@\"\n",
        _ => {
            eprintln!("usage: emd completions <powershell|bash|zsh>");
            return 2;
        }
    };
    print!("{}", script);
    0
}

#[derive(Debug, Default)]
struct DocsArgs {
    input: Option<String>,
    output: Option<String>,
    title: Option<String>,
    theme: Option<String>,
    with_js: bool,
    strict: bool,
    clean: bool,
    config: Option<String>,
    diagnostics_format: Option<String>,
}

fn parse_docs_args(args: &[String]) -> Result<DocsArgs, String> {
    let mut out = DocsArgs {
        with_js: true,
        ..DocsArgs::default()
    };
    let mut positionals: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let take = |i: &mut usize, flag: &str| -> Result<String, String> {
            *i += 1;
            args.get(*i)
                .cloned()
                .ok_or_else(|| format!("missing value for {}", flag))
        };
        match a.as_str() {
            "-o" | "--output" => out.output = Some(take(&mut i, a)?),
            "--title" => out.title = Some(take(&mut i, a)?),
            "--theme" => out.theme = Some(take(&mut i, a)?),
            "--config" => out.config = Some(take(&mut i, a)?),
            "--diagnostics" => out.diagnostics_format = Some(take(&mut i, a)?),
            "--with-js" => out.with_js = true,
            "--no-js" => out.with_js = false,
            "--strict" => out.strict = true,
            "--clean" => out.clean = true,
            _ if a.starts_with("--output=") => {
                out.output = Some(a["--output=".len()..].to_string())
            }
            _ if a.starts_with("--title=") => out.title = Some(a["--title=".len()..].to_string()),
            _ if a.starts_with("--theme=") => out.theme = Some(a["--theme=".len()..].to_string()),
            _ if a.starts_with("--config=") => {
                out.config = Some(a["--config=".len()..].to_string())
            }
            _ if a.starts_with("--diagnostics=") => {
                out.diagnostics_format = Some(a["--diagnostics=".len()..].to_string())
            }
            _ if a.starts_with('-') => return Err(format!("unknown option `{}`", a)),
            _ => positionals.push(a.clone()),
        }
        i += 1;
    }
    match positionals.len() {
        0 => return Err("missing input folder".to_string()),
        1 => out.input = Some(positionals[0].clone()),
        2 => {
            out.input = Some(positionals[0].clone());
            if let Some(existing) = &out.output {
                if *existing != positionals[1] {
                    return Err("output given twice (positional and -o)".to_string());
                }
            } else {
                out.output = Some(positionals[1].clone());
            }
        }
        _ => return Err(format!("unexpected argument `{}`", positionals[2])),
    }
    Ok(out)
}

fn run_docs(args: &[String]) -> i32 {
    let parsed = match parse_docs_args(args) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {}\n\n{}", e, USAGE);
            return 2;
        }
    };
    let input = PathBuf::from(parsed.input.clone().unwrap_or_default());
    if !input.is_dir() {
        eprintln!("error: input folder `{}` does not exist", input.display());
        return 2;
    }
    let output = PathBuf::from(parsed.output.clone().unwrap_or_else(|| "docs".to_string()));

    // Registry: built-ins plus template components from emd.toml near the input.
    let (registry, mut config_diags, cfg_from_search) = if let Some(cfg_path) = &parsed.config {
        let cfg = match ProjectConfig::load_from(Path::new(cfg_path)) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("error: {}", e);
                return 2;
            }
        };
        let mut registry = enhanced_markdown::Registry::with_builtins();
        let mut diags = Vec::new();
        for comp in &cfg.components {
            let component = enhanced_markdown::config::template_component(comp);
            if let Err(e) = registry.register(&comp.name, component) {
                diags.push(Diagnostic::coded(
                    DiagnosticLevel::Error,
                    format!("config component `{}`: {}", comp.name, e),
                    1,
                    1,
                    "DM201",
                ));
            }
        }
        (registry, diags, Some(cfg))
    } else {
        let (registry, diags, cfg, _dir) = registry_with_config_from_dir(&input);
        (registry, diags, cfg)
    };
    let cfg = cfg_from_search.unwrap_or_default();
    let variables = cfg.variables.clone();
    let title = parsed.title.clone().or_else(|| cfg.settings.title.clone());
    let theme = parsed
        .theme
        .clone()
        .or_else(|| cfg.settings.theme.clone())
        .unwrap_or_else(|| "light".to_string());

    let options = enhanced_markdown::DocsOptions {
        title,
        theme,
        with_js: parsed.with_js,
        strict: parsed.strict,
        clean: parsed.clean,
        variables,
    };
    let report =
        match enhanced_markdown::generate_docs_with_registry(&input, &output, &registry, options) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("error: {}", e);
                return 2;
            }
        };
    let fmt = parsed.diagnostics_format.as_deref().unwrap_or("text");
    if fmt == "json" {
        let mut all = config_diags.clone();
        all.extend(report.diagnostics.clone());
        eprintln!("{}", diagnostics_json(&all));
    } else {
        print_diagnostics(&config_diags, "text", false);
        print_diagnostics(&report.diagnostics, "text", false);
    }
    config_diags.extend(report.diagnostics.iter().cloned());
    println!(
        "docs ready: {} page(s), {} tag page(s) -> {}",
        report.pages.len(),
        report.tag_pages.len(),
        output.display()
    );
    if parsed.strict
        && config_diags
            .iter()
            .any(|d| d.level == DiagnosticLevel::Error)
    {
        1
    } else {
        0
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(|s| s.as_str()) {
        None | Some("--help") | Some("-h") | Some("help") => {
            print!("{}", USAGE);
            0
        }
        Some("--version") | Some("-V") | Some("version") => {
            println!("emd {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Some("convert") => run_convert(&args[1..]),
        Some("check") => run_check(&args[1..]),
        Some("watch") => run_watch(&args[1..]),
        Some("serve") => run_serve(&args[1..]),
        Some("init") => run_init(&args[1..]),
        Some("completions") => run_completions(&args[1..]),
        Some("docs") => run_docs(&args[1..]),
        Some(other) => {
            eprintln!("error: unknown command `{}`\n\n{}", other, USAGE);
            2
        }
    };
    ExitCode::from(code as u8)
}
