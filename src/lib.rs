//! enhanced-markdown: a Markdown superset with extensible custom tag
//! components.
//!
//! Standard Markdown (CommonMark/GFM via pulldown-cmark) is the base layer.
//! Registered tag components such as `<callout>`, `<tabs>` or a user-defined
//! `<price-card>` are recognised during rendering, validated against a
//! per-component attribute schema, and rendered to HTML through a trait
//! ([`Component`]) so new elements can be added in Rust code — or, at a
//! higher level, mapped from configuration (planned).
//!
//! ```rust
//! use enhanced_markdown::{Engine, RenderOptions};
//!
//! let source = "<callout type=\"warning\" title=\"Careful\">Watch **out**.</callout>\n\n<Kbd>Ctrl+K</Kbd>\n";
//! let result = Engine::with_options(RenderOptions::default()).render(source);
//! assert!(result.html.contains("emd-callout--warning"));
//! assert!(result.html.contains("<kbd"));
//! assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
//! ```
//!
//! Note: in the doc example `<Kbd>` is intentionally upper-cased — tag names
//! are matched case-insensitively, like HTML.

pub mod assets;
pub mod builtins;
pub mod builtins_extra;
pub mod builtins_extra2;
pub mod builtins_run;
pub mod config;
pub mod docsgen;
pub mod export;
pub mod markdown;
pub mod parser;
pub mod registry;
pub mod renderer;
pub mod tagdocs;
pub mod types;

pub use config::{find_project_config, registry_with_config_from_dir, ProjectConfig};
pub use docsgen::{generate_docs, generate_docs_with_registry, DocsOptions, DocsReport};
pub use registry::Registry;
pub use renderer::{
    add_heading_ids, collect_headings, escape_attr, escape_html, parse_frontmatter, render_default,
    slugify, Engine, Frontmatter, HeadingInfo, RenderCtx, RenderOptions, RenderResult,
};
pub use types::{
    AttrProblem, AttrSpec, AttrType, AttrValue, Attributes, Component, ComponentInput, ContentMode,
    Diagnostic, DiagnosticLevel,
};
