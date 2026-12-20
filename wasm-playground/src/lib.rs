//! WebAssembly entry points for the single-file browser playground.
//!
//! The JavaScript side calls `render_markdown` with the editor text and
//! receives a JSON string: `{ html, diagnostics }`. Rendering uses the same
//! core `Engine` as the CLI/desktop, minus filesystem features
//! (`<include>` and local `<file>` size checks stay disabled because the
//! browser sandbox has no project folder).

use wasm_bindgen::prelude::*;

/// Render enhanced Markdown to an HTML fragment plus diagnostics (JSON).
/// `today_days` is the browser's current date as days since 1970-01-01
/// (pass -1 to let the core use the system clock).
#[wasm_bindgen]
pub fn render_markdown(
    source: &str,
    with_js_theme: &str,
    today_days: f64,
) -> String {
    let theme = match with_js_theme {
        "dark" | "sepia" | "contrast" => with_js_theme.to_string(),
        _ => "light".to_string(),
    };
    let options = enhanced_markdown::RenderOptions {
        standalone: false,
        with_js: false,
        theme,
        allow_include: false,
        today_days: if today_days >= 0.0 {
            Some(today_days as i64)
        } else {
            None
        },
        ..enhanced_markdown::RenderOptions::default()
    };
    let result = enhanced_markdown::Engine::with_options(options).render(source);
    let diagnostics: Vec<serde_json::Value> = result
        .diagnostics
        .iter()
        .map(|d| {
            serde_json::json!({
                "level": match d.level {
                    enhanced_markdown::DiagnosticLevel::Error => "error",
                    enhanced_markdown::DiagnosticLevel::Warning => "warning",
                },
                "code": d.code,
                "message": d.message,
                "line": d.line,
                "col": d.col,
            })
        })
        .collect();
    serde_json::json!({
        "html": result.html,
        "diagnostics": diagnostics,
    })
    .to_string()
}

/// Core version string for the playground footer.
#[wasm_bindgen]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
