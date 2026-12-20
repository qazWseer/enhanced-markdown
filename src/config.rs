//! Project configuration (`emd.toml`): rendering defaults, document
//! variables, and user-defined tag components described by templates.
//!
//! Template placeholders:
//! - `{{content}}` — prepared inner content (rendered HTML for Markdown
//!   mode, escaped text for Raw/Plain modes),
//! - `{{content_raw}}` — raw inner source, HTML-escaped,
//! - `{{attr:name}}` — attribute value, HTML-attribute-escaped,
//! - `{{tag}}` — the tag name as written.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Deserialize;

use crate::registry::Registry;
use crate::renderer::RenderCtx;
use crate::renderer::{escape_attr, escape_html};
use crate::types::{AttrSpec, AttrType, Component, ComponentInput, ContentMode};

/// Rendering defaults that can be set in `emd.toml`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct RenderSettings {
    pub title: Option<String>,
    pub standalone: Option<bool>,
    #[serde(alias = "js")]
    pub with_js: Option<bool>,
    pub strict: Option<bool>,
    pub theme: Option<String>,
    pub minify: Option<bool>,
}

/// One user-defined component from the config file.
#[derive(Debug, Clone, Deserialize)]
pub struct ComponentConfig {
    pub name: String,
    #[serde(default)]
    pub content_mode: Option<String>,
    pub template: String,
    #[serde(default)]
    pub schema: Vec<AttrConfig>,
}

/// One attribute description inside a component config entry.
#[derive(Debug, Clone, Deserialize)]
pub struct AttrConfig {
    pub name: String,
    /// text|integer|number|boolean|url|date|enum|list<...>
    #[serde(rename = "type", default = "default_attr_type")]
    pub ty: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub default: Option<String>,
    /// Allowed values for `enum` attributes.
    #[serde(default)]
    pub values: Vec<String>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
}

fn default_attr_type() -> String {
    "text".to_string()
}

/// Whole `emd.toml` file.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProjectConfig {
    #[serde(flatten)]
    pub settings: RenderSettings,
    /// `[variables]` table available to `<var>` / `<if>`.
    #[serde(default)]
    pub variables: HashMap<String, String>,
    /// `[[components]]` template components.
    #[serde(default)]
    pub components: Vec<ComponentConfig>,
}

impl ProjectConfig {
    pub fn from_toml(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("invalid emd.toml: {}", e))
    }

    pub fn load_from(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
        Self::from_toml(&text)
    }
}

/// Find `emd.toml` walking up from `start_dir` (at most 20 levels).
/// Returns the config and its directory.
pub fn find_project_config(start_dir: &Path) -> Option<(ProjectConfig, PathBuf)> {
    let mut dir = Some(start_dir.to_path_buf());
    for _ in 0..20 {
        let current = dir?;
        let candidate = current.join("emd.toml");
        if candidate.is_file() {
            if let Ok(cfg) = ProjectConfig::load_from(&candidate) {
                return Some((cfg, current));
            }
            return None;
        }
        dir = current.parent().map(|p| p.to_path_buf());
    }
    None
}

fn parse_content_mode(s: Option<&str>) -> ContentMode {
    match s.unwrap_or("markdown").to_ascii_lowercase().as_str() {
        "raw" => ContentMode::Raw,
        "plain" => ContentMode::Plain,
        "leaf" => ContentMode::Leaf,
        _ => ContentMode::Markdown,
    }
}

fn parse_attr_type(cfg: &AttrConfig) -> AttrType {
    let t = cfg.ty.trim().to_ascii_lowercase();
    if let Some(inner) = t.strip_prefix("list<").and_then(|s| s.strip_suffix('>')) {
        let inner_cfg = AttrConfig {
            name: cfg.name.clone(),
            ty: inner.to_string(),
            required: false,
            default: None,
            values: cfg.values.clone(),
            min: cfg.min,
            max: cfg.max,
        };
        return AttrType::List(Box::new(parse_attr_type(&inner_cfg)));
    }
    match t.as_str() {
        "integer" | "int" => AttrType::Integer,
        "number" | "float" => AttrType::Number,
        "boolean" | "bool" => AttrType::Bool,
        "url" => AttrType::Url,
        "date" => AttrType::Date,
        "enum" => AttrType::Enum(cfg.values.clone()),
        "list" => AttrType::List(Box::new(AttrType::Text)),
        _ => AttrType::Text,
    }
}

fn to_spec(cfg: &AttrConfig) -> AttrSpec {
    let mut spec = AttrSpec {
        name: cfg.name.clone(),
        ty: parse_attr_type(cfg),
        required: cfg.required,
        default: cfg.default.clone(),
        min: cfg.min,
        max: cfg.max,
    };
    if spec.ty == AttrType::Bool && spec.default.is_none() {
        spec.default = Some("false".to_string());
    }
    spec
}

/// A component defined by an HTML template in the config file.
pub struct TemplateComponent {
    name: String,
    mode: ContentMode,
    schema: Vec<AttrSpec>,
    template: String,
}

impl Component for TemplateComponent {
    fn name(&self) -> &str {
        &self.name
    }
    fn content_mode(&self) -> ContentMode {
        self.mode
    }
    fn schema(&self) -> Vec<AttrSpec> {
        self.schema.clone()
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let mut out = String::with_capacity(self.template.len() + input.html.len());
        let mut rest = self.template.as_str();
        loop {
            match rest.find("{{") {
                None => {
                    out.push_str(rest);
                    break;
                }
                Some(start) => {
                    out.push_str(&rest[..start]);
                    let after = &rest[start + 2..];
                    let Some(end) = after.find("}}") else {
                        return Err("unclosed {{ }} placeholder in template".to_string());
                    };
                    let key = after[..end].trim();
                    let value = match key {
                        "tag" => escape_attr(&input.tag_name),
                        "content" => match self.mode {
                            ContentMode::Markdown | ContentMode::Plain => input.html.clone(),
                            _ => escape_html(&input.content),
                        },
                        "content_raw" => escape_html(&input.content),
                        _ => match key.strip_prefix("attr:") {
                            Some(attr) => {
                                let v = input
                                    .attrs
                                    .get_str(attr)
                                    .map(|s| s.to_string())
                                    .or_else(|| input.attrs.get(attr).map(|_| "true".to_string()))
                                    .unwrap_or_default();
                                escape_attr(&v)
                            }
                            None => {
                                return Err(format!("unknown template placeholder {{{{{}}}}}", key))
                            }
                        },
                    };
                    out.push_str(&value);
                    rest = &after[end + 2..];
                }
            }
        }
        Ok(out)
    }
}

/// Build template components from one config entry.
pub fn template_component(cfg: &ComponentConfig) -> Arc<dyn Component> {
    Arc::new(TemplateComponent {
        name: cfg.name.to_ascii_lowercase(),
        mode: parse_content_mode(cfg.content_mode.as_deref()),
        schema: cfg.schema.iter().map(to_spec).collect(),
        template: cfg.template.clone(),
    })
}

/// Registry with built-ins plus template components from `emd.toml`,
/// searching upward from `start_dir`. Returns diagnostics for config
/// problems instead of failing hard.
pub fn registry_with_config_from_dir(
    start_dir: &Path,
) -> (
    Registry,
    Vec<crate::types::Diagnostic>,
    Option<ProjectConfig>,
    Option<PathBuf>,
) {
    let mut registry = Registry::with_builtins();
    let mut diagnostics = Vec::new();
    let Some((config, dir)) = find_project_config(start_dir) else {
        return (registry, diagnostics, None, None);
    };
    for comp in &config.components {
        let component: Arc<dyn Component> = template_component(comp);
        if let Err(e) = registry.register(&comp.name, component) {
            diagnostics.push(crate::types::Diagnostic::coded(
                crate::types::DiagnosticLevel::Error,
                format!("config component `{}`: {}", comp.name, e),
                1,
                1,
                "DM201",
            ));
        }
    }
    (registry, diagnostics, Some(config), Some(dir))
}
