//! `<run>` / `<playground>`: a code block with a Run button.
//!
//! JavaScript and HTML run locally in a sandboxed `<iframe>` (no
//! `allow-same-origin`, so the snippet cannot touch the hosting page).
//! Python runs through Pyodide and Rust through the Rust Playground API —
//! both only after an explicit click and only with network access; the
//! generated HTML shows a clear hint. Other languages are display-only:
//! running shell commands from a rendered page would be unsafe.

use std::sync::Arc;

use crate::registry::Registry;
use crate::renderer::{escape_attr, escape_html, RenderCtx};
use crate::types::{AttrSpec, Component, ComponentInput, ContentMode};

pub struct RunComponent;

struct LangInfo {
    canonical: &'static str,
    label: &'static str,
    hl_class: &'static str,
    supported: bool,
    hint: &'static str,
}

fn lang_info(raw: &str) -> LangInfo {
    match raw.trim().to_ascii_lowercase().as_str() {
        "js" | "javascript" | "node" => LangInfo {
            canonical: "js",
            label: "JavaScript",
            hl_class: "javascript",
            supported: true,
            hint: "Нажмите «Запустить» — вывод появится ниже.",
        },
        "html" | "xhtml" | "htm" => LangInfo {
            canonical: "html",
            label: "HTML",
            hl_class: "html",
            supported: true,
            hint: "Нажмите «Запустить», чтобы показать страницу.",
        },
        "python" | "py" => LangInfo {
            canonical: "python",
            label: "Python",
            hl_class: "python",
            supported: true,
            hint: "Нажмите «Запустить» (при первом запуске нужен интернет для Pyodide).",
        },
        "rust" | "rs" => LangInfo {
            canonical: "rust",
            label: "Rust",
            hl_class: "rust",
            supported: true,
            hint: "Нажмите «Запустить» — код отправится на play.rust-lang.org.",
        },
        _ => LangInfo {
            canonical: "other",
            label: "Код",
            hl_class: "text",
            supported: false,
            hint: "Этот язык не запускается прямо на странице из соображений безопасности. Скопируйте код и выполните его в терминале.",
        },
    }
}

impl Component for RunComponent {
    fn name(&self) -> &str {
        "run"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("lang").with_default("js"),
            AttrSpec::text("title"),
            AttrSpec::text("filename"),
            AttrSpec::boolean("auto"),
            AttrSpec::boolean("copy").with_default("true"),
            AttrSpec::integer("height")
                .with_default("180")
                .range(60.0, 1600.0),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let lang_raw = input.attrs.get_str("lang").unwrap_or("js");
        let info = lang_info(lang_raw);
        let canonical = if info.canonical == "other" {
            // Keep the original word (letters/digits/- only) for data attrs.
            let cleaned: String = lang_raw
                .trim()
                .to_ascii_lowercase()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect();
            if cleaned.is_empty() {
                "other".to_string()
            } else {
                cleaned
            }
        } else {
            info.canonical.to_string()
        };
        let code = input.content.trim();
        let filename = input.attrs.get_str("filename").unwrap_or("").trim();
        let title = input.attrs.get_str("title").unwrap_or("").trim();
        let heading = if !filename.is_empty() {
            filename.to_string()
        } else if !title.is_empty() {
            title.to_string()
        } else {
            format!("Пример: {}", info.label)
        };
        let auto = input.attrs.get_bool("auto", false);
        let height = input.attrs.get_i64("height", 180).clamp(60, 1600);

        let mut out = format!(
            "<figure class=\"emd-run\" data-run data-lang=\"{}\" data-auto=\"{}\">",
            escape_attr(&canonical),
            auto
        );
        out.push_str("<figcaption class=\"emd-run__head\">");
        out.push_str(&format!(
            "<span class=\"emd-run__title\">{}</span>",
            escape_html(&heading)
        ));
        out.push_str("<span class=\"emd-run__actions\">");
        if input.attrs.get_bool("copy", true) {
            out.push_str(&format!(
                "<button type=\"button\" class=\"emd-copy-inline\" data-copy-value=\"{}\"><span data-copy-label>Копировать</span></button>",
                escape_attr(code)
            ));
        }
        if info.supported {
            out.push_str("<button type=\"button\" class=\"emd-run__button\" data-run-button>▶ Запустить</button>");
        }
        out.push_str("</span></figcaption>");
        out.push_str(&format!(
            "<pre class=\"emd-run__code\"><code class=\"language-{}\">{}</code></pre>",
            escape_attr(info.hl_class),
            escape_html(code)
        ));
        if matches!(info.canonical, "js" | "html") {
            out.push_str(&format!(
                "<iframe class=\"emd-run__frame\" sandbox=\"allow-scripts\" title=\"Результат: {}\" style=\"height:{}px\"{}></iframe>",
                escape_attr(&heading),
                height,
                if auto { "" } else { " hidden" }
            ));
        }
        out.push_str(&format!(
            "<div class=\"emd-run__output\" data-run-output aria-live=\"polite\">{}</div>",
            escape_html(info.hint)
        ));
        out.push_str("</figure>");
        Ok(out)
    }
}

macro_rules! reg {
    ($r:expr, $name:expr) => {
        $r.register($name, Arc::new(RunComponent))
            .expect("run component registration failed")
    };
}

pub fn register_all(r: &mut Registry) {
    reg!(r, "run");
    reg!(r, "playground");
}
