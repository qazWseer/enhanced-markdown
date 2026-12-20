//! Component registry: maps tag names to component implementations.

use std::collections::HashMap;
use std::sync::Arc;

use crate::Component;

/// Standard HTML element names. Registering a component under one of these
/// names would shadow raw HTML in the source, so it requires an explicit
/// override (built-ins such as `<video>` use it deliberately).
pub const RESERVED_HTML_TAGS: &[&str] = &[
    "html",
    "head",
    "body",
    "title",
    "meta",
    "link",
    "base",
    "div",
    "span",
    "p",
    "a",
    "img",
    "picture",
    "source",
    "ul",
    "ol",
    "li",
    "dl",
    "dt",
    "dd",
    "table",
    "thead",
    "tbody",
    "tr",
    "td",
    "th",
    "form",
    "input",
    "button",
    "label",
    "select",
    "option",
    "textarea",
    "strong",
    "em",
    "b",
    "i",
    "u",
    "s",
    "small",
    "sub",
    "sup",
    "code",
    "pre",
    "blockquote",
    "q",
    "cite",
    "br",
    "hr",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "footer",
    "main",
    "section",
    "article",
    "aside",
    "nav",
    "figure",
    "figcaption",
    "details",
    "summary",
    "template",
    "script",
    "style",
    "noscript",
    "iframe",
    "object",
    "embed",
    "canvas",
    "svg",
    "path",
    "video",
    "audio",
    "track",
    "meter",
    "progress",
];

pub fn is_reserved_html_tag(name: &str) -> bool {
    RESERVED_HTML_TAGS.contains(&name.to_ascii_lowercase().as_str())
}

fn valid_component_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Registry of components keyed by tag name.
#[derive(Default, Clone)]
pub struct Registry {
    components: HashMap<String, Arc<dyn Component>>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registry pre-populated with all built-in components.
    pub fn with_builtins() -> Self {
        let mut r = Self::new();
        crate::builtins::register_all(&mut r);
        r
    }

    /// Register a component under a tag name. Fails for invalid names and
    /// for reserved standard HTML tag names (see [`Registry::register_override`]).
    pub fn register(
        &mut self,
        tag_name: &str,
        component: Arc<dyn Component>,
    ) -> Result<(), String> {
        self.add(tag_name, component, false)
    }

    /// Register a component, allowing it to shadow a standard HTML tag.
    pub fn register_override(
        &mut self,
        tag_name: &str,
        component: Arc<dyn Component>,
    ) -> Result<(), String> {
        self.add(tag_name, component, true)
    }

    fn add(
        &mut self,
        tag_name: &str,
        component: Arc<dyn Component>,
        allow_reserved: bool,
    ) -> Result<(), String> {
        let name = tag_name.to_ascii_lowercase();
        if !valid_component_name(&name) {
            return Err(format!("invalid component tag name `{}`", tag_name));
        }
        if !allow_reserved && is_reserved_html_tag(&name) {
            return Err(format!(
                "tag name `{}` is a standard HTML element; use register_override to shadow it deliberately",
                name
            ));
        }
        self.components.insert(name, component);
        Ok(())
    }

    pub fn get(&self, tag_name: &str) -> Option<Arc<dyn Component>> {
        self.components.get(&tag_name.to_ascii_lowercase()).cloned()
    }

    pub fn contains(&self, tag_name: &str) -> bool {
        self.components.contains_key(&tag_name.to_ascii_lowercase())
    }

    /// Machine-readable catalog of every registered tag and its attribute
    /// schema (used by the desktop editor, the LSP server and VS Code).
    pub fn catalog_json(&self) -> serde_json::Value {
        let mut items = Vec::new();
        for name in self.names() {
            let Some(comp) = self.get(&name) else {
                continue;
            };
            let mode = match comp.content_mode() {
                crate::types::ContentMode::Markdown => "markdown",
                crate::types::ContentMode::Raw => "raw",
                crate::types::ContentMode::Plain => "plain",
                crate::types::ContentMode::Leaf => "leaf",
            };
            let attrs: Vec<serde_json::Value> = comp
                .schema()
                .iter()
                .map(|a| {
                    let mut obj = serde_json::json!({
                        "name": a.name,
                        "type": a.ty.to_string(),
                        "required": a.required,
                        "default": a.default,
                        "min": a.min,
                        "max": a.max,
                    });
                    if let crate::types::AttrType::Enum(values) = &a.ty {
                        obj["values"] = serde_json::json!(values);
                    }
                    obj
                })
                .collect();
            items.push(serde_json::json!({
                "tag": name,
                "component": comp.name(),
                "content_mode": mode,
                "attributes": attrs,
            }));
        }
        serde_json::Value::Array(items)
    }

    /// Human-readable Markdown documentation generated from all schemas.
    pub fn catalog_markdown(&self) -> String {
        let mut out = String::from("# Tag catalog (generated from schemas)\n");
        for name in self.names() {
            let Some(comp) = self.get(&name) else {
                continue;
            };
            let mode = match comp.content_mode() {
                crate::types::ContentMode::Markdown => "markdown",
                crate::types::ContentMode::Raw => "raw",
                crate::types::ContentMode::Plain => "plain",
                crate::types::ContentMode::Leaf => "leaf",
            };
            out.push_str(&format!("\n## `<{}>`\n\nContent mode: `{}`.\n", name, mode));
            let schema = comp.schema();
            if schema.is_empty() {
                out.push_str("\nNo attributes.\n");
                continue;
            }
            out.push_str("\n| Attribute | Type | Required | Default |\n|---|---|---|---|\n");
            for a in &schema {
                out.push_str(&format!(
                    "| `{}` | {} | {} | {} |\n",
                    a.name,
                    a.ty,
                    if a.required { "yes" } else { "no" },
                    a.default.as_deref().unwrap_or("—")
                ));
            }
        }
        out
    }

    /// All registered tag names, sorted.
    pub fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.components.keys().cloned().collect();
        v.sort();
        v
    }

    pub fn len(&self) -> usize {
        self.components.len()
    }

    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }
}
