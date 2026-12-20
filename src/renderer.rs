//! Rendering engine: walks a source fragment, renders plain Markdown spans
//! with pulldown-cmark (extracting math first), and dispatches registered
//! tag components recursively.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::markdown::{find_math_spans, markdown_to_html};
use crate::parser::{
    find_next_component_with_protected, protected_ranges, resolve_component, split_children,
    ChildNode,
};
use crate::registry::Registry;
use crate::types::{AttrProblem, ComponentInput, ContentMode, Diagnostic, DiagnosticLevel};

/// Escape text for HTML content.
pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Escape a value for a double-quoted HTML attribute.
pub fn escape_attr(s: &str) -> String {
    escape_html(s)
}

/// Strip a single outer `<p>...</p>` wrapper if the whole fragment is one
/// paragraph (useful for inline components rendered from Markdown mode).
pub fn strip_paragraph(html: &str) -> &str {
    let t = html.trim();
    if let Some(rest) = t.strip_prefix("<p>") {
        if let Some(inner) = rest.strip_suffix("</p>") {
            return inner;
        }
    }
    html
}

/// Render options.
#[derive(Debug, Clone)]
pub struct RenderOptions {
    /// If true, the CLI exits non-zero when error diagnostics are present
    /// (rendering itself is identical).
    pub strict: bool,
    /// Append/include the progressive-enhancement script (mermaid/math/copy).
    pub with_js: bool,
    /// Wrap the fragment into a standalone HTML document.
    pub standalone: bool,
    /// Document title used when `standalone` is true (empty = auto:
    /// frontmatter `title`, otherwise "Document").
    pub title: String,
    /// Theme name for standalone output: light, dark, sepia, contrast.
    pub theme: String,
    /// Variables available to `<var>` and `<if>` (frontmatter wins on conflict).
    pub variables: HashMap<String, String>,
    /// Directory that relative `<include src>` paths resolve against.
    pub base_dir: Option<PathBuf>,
    /// Allow `<include>` to read files under `base_dir`.
    pub allow_include: bool,
    /// Minify the inlined CSS/JS in standalone output.
    pub minify: bool,
    /// Override "today" (days since 1970-01-01) for relative dates.
    /// Used by the WebAssembly build, where the browser supplies the date.
    pub today_days: Option<i64>,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            strict: false,
            with_js: false,
            standalone: false,
            title: "Document".to_string(),
            theme: "light".to_string(),
            variables: HashMap::new(),
            base_dir: None,
            allow_include: false,
            minify: false,
            today_days: None,
        }
    }
}

/// Result of rendering a document.
#[derive(Debug, Clone)]
pub struct RenderResult {
    pub html: String,
    pub diagnostics: Vec<Diagnostic>,
    /// Frontmatter metadata (`key: value` lines between `---` markers).
    pub metadata: HashMap<String, String>,
}

/// A heading (or `<section>`) collected from the whole document, for `<toc>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadingInfo {
    pub level: u8,
    pub text: String,
    pub id: String,
}

impl RenderResult {
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.level == DiagnosticLevel::Error)
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Anchor {
    pub line: usize,
    pub col: usize,
}

pub(crate) fn anchor_at(text: &str, byte: usize, base: Anchor) -> Anchor {
    let upto = text.get(..byte.min(text.len())).unwrap_or(text);
    let newlines = upto.matches('\n').count();
    if newlines == 0 {
        Anchor {
            line: base.line,
            col: base.col + upto.chars().count(),
        }
    } else {
        let last = upto.rsplit('\n').next().unwrap_or("");
        Anchor {
            line: base.line + newlines,
            col: last.chars().count() + 1,
        }
    }
}

/// Turn arbitrary heading text into a URL anchor id.
pub fn slugify(text: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true; // also trims leading dashes
    for c in text.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
            last_dash = false;
        } else if (c.is_whitespace() || c == '-' || c == '_') && !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "section".to_string()
    } else {
        out
    }
}

fn dedupe_id(id: &str, seen: &mut HashMap<String, usize>) -> String {
    let count = seen.entry(id.to_string()).or_insert(0);
    *count += 1;
    if *count == 1 {
        id.to_string()
    } else {
        format!("{}-{}", id, count)
    }
}

/// Parsed YAML-ish frontmatter (`key: value` lines between `---` markers).
#[derive(Debug, Clone, Default)]
pub struct Frontmatter {
    pub metadata: HashMap<String, String>,
    /// Byte offset where the document body starts.
    pub body_start: usize,
    /// Number of lines before the body (for diagnostic line numbers).
    pub line_offset: usize,
}

/// Parse frontmatter at the very start of `source`. Without a closing
/// marker the text is treated as ordinary Markdown.
pub fn parse_frontmatter(source: &str) -> Frontmatter {
    let mut segments = source.split_inclusive('\n').peekable();
    let Some(first) = segments.next() else {
        return Frontmatter::default();
    };
    if first.trim() != "---" {
        return Frontmatter::default();
    }
    let mut metadata = HashMap::new();
    let mut offset = first.len();
    let mut line_index = 1usize; // lines already consumed (0-based next line)
    for segment in segments {
        let line = segment.trim_end_matches(['\n', '\r']);
        if line.trim() == "---" || line.trim() == "..." {
            return Frontmatter {
                metadata,
                body_start: offset + segment.len(),
                line_offset: line_index + 1,
            };
        }
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim().to_string();
            let mut value = value.trim().to_string();
            if value.len() >= 2
                && ((value.starts_with('"') && value.ends_with('"'))
                    || (value.starts_with('\'') && value.ends_with('\'')))
            {
                value = value[1..value.len() - 1].to_string();
            }
            if !key.is_empty() {
                metadata.insert(key, value);
            }
        }
        offset += segment.len();
        line_index += 1;
        if line_index > 200 {
            break;
        }
    }
    Frontmatter::default()
}

fn explicit_heading_id(text: &str) -> Option<String> {
    let start = text.rfind("{#")?;
    let rest = &text[start + 2..];
    let end = rest.find('}')?;
    Some(rest[..end].trim().to_string())
}

fn atx_heading(line: &str) -> Option<(u8, String)> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 {
        return None;
    }
    let level = trimmed.bytes().take_while(|b| *b == b'#').count();
    if level == 0 || level > 6 {
        return None;
    }
    let rest = &trimmed[level..];
    if !rest.is_empty() && !rest.starts_with(' ') && !rest.starts_with('\t') {
        return None;
    }
    let mut text = rest.trim().to_string();
    while text.ends_with('#') {
        text.pop();
        text = text.trim_end().to_string();
    }
    Some((level as u8, text))
}

/// Collect headings and `<section>` titles from a whole document.
pub fn collect_headings(source: &str) -> Vec<HeadingInfo> {
    let protected = protected_ranges(source);
    let body_start = parse_frontmatter(source).body_start;
    let mut found: Vec<(usize, HeadingInfo)> = Vec::new();

    let mut offset = body_start;
    for line in source[body_start..].lines() {
        if !crate::parser::is_in_ranges(offset, &protected) {
            if let Some((level, mut text)) = atx_heading(line) {
                let id = match explicit_heading_id(&text) {
                    Some(id) => {
                        if let Some(pos) = text.rfind("{#") {
                            text = text[..pos].trim_end().to_string();
                        }
                        id
                    }
                    None => slugify(&text),
                };
                found.push((offset, HeadingInfo { level, text, id }));
            }
        }
        offset += line.len() + 1;
    }

    let bytes = source.as_bytes();
    let mut i = body_start;
    while i + 8 < bytes.len() {
        if source.get(i..i + 8) == Some("<section")
            && !crate::parser::is_in_ranges(i, &protected)
            && !crate::parser::is_escaped(source, i)
        {
            if let Some(tag) = crate::parser::parse_open_tag(source, i) {
                if tag.name == "section" {
                    if let Some(title) = tag.attrs.get_str("title") {
                        let level = tag.attrs.get_i64("level", 2).clamp(1, 6) as u8;
                        let id = tag
                            .attrs
                            .get_str("id")
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| slugify(title));
                        found.push((
                            i,
                            HeadingInfo {
                                level,
                                text: title.to_string(),
                                id,
                            },
                        ));
                    }
                }
                i = tag.end;
                continue;
            }
        }
        i += 1;
    }

    found.sort_by_key(|(pos, _)| *pos);
    let mut seen: HashMap<String, usize> = HashMap::new();
    found
        .into_iter()
        .map(|(_, mut info)| {
            info.id = dedupe_id(&info.id, &mut seen);
            info
        })
        .collect()
}

/// Give ATX headings explicit anchor ids (`{#slug}`) so table-of-contents
/// links work in plain HTML. Used when a document uses `<toc>` and by the
/// documentation generator for its own page navigation.
pub fn add_heading_ids(source: &str) -> String {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut out_lines: Vec<String> = Vec::new();
    let mut fence: Option<(u8, usize)> = None;
    for line in source.lines() {
        let trimmed = line.trim_start_matches(' ');
        let first = trimmed.as_bytes().first().copied();
        let run = first
            .map(|c| trimmed.bytes().take_while(|b| *b == c).count())
            .unwrap_or(0);
        if fence.is_none() && (first == Some(b'`') || first == Some(b'~')) && run >= 3 {
            fence = Some((first.unwrap(), run));
            out_lines.push(line.to_string());
            continue;
        }
        if fence.is_some() {
            out_lines.push(line.to_string());
            if run >= fence.unwrap().1 && first == Some(fence.unwrap().0) {
                fence = None;
            }
            continue;
        }
        if let Some((_, text)) = atx_heading(line) {
            if explicit_heading_id(&text).is_none() {
                let id = dedupe_id(&slugify(&text), &mut seen);
                out_lines.push(format!("{} {{#{}}}", line.trim_end(), id));
                continue;
            }
        }
        out_lines.push(line.to_string());
    }
    let mut prepared = out_lines.join("\n");
    if source.ends_with('\n') {
        prepared.push('\n');
    }
    prepared
}

/// Convert GitHub alert syntax (`> [!NOTE]` blockquotes) into `<callout>`
/// components, so one source works both on GitHub (native alerts) and here.
/// Line counts are preserved for diagnostics.
fn convert_github_alerts(source: &str) -> String {
    let mut out_lines: Vec<String> = Vec::new();
    let mut fence: Option<(u8, usize)> = None;
    let lines: Vec<&str> = source.lines().collect();
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start_matches(' ');
        let first = trimmed.as_bytes().first().copied();
        let run = first
            .map(|c| trimmed.bytes().take_while(|b| *b == c).count())
            .unwrap_or(0);
        if fence.is_none() && (first == Some(b'`') || first == Some(b'~')) && run >= 3 {
            fence = Some((first.unwrap(), run));
            out_lines.push(line.to_string());
            i += 1;
            continue;
        }
        if fence.is_some() {
            out_lines.push(line.to_string());
            if run >= fence.unwrap().1 && first == Some(fence.unwrap().0) {
                fence = None;
            }
            i += 1;
            continue;
        }

        let alert = trimmed.strip_prefix('>').and_then(|rest| {
            let rest = rest.strip_prefix(' ').unwrap_or(rest);
            let inner = rest.strip_prefix("[!")?;
            let close = inner.find(']')?;
            let ty = &inner[..close];
            let mapped = match ty.to_ascii_uppercase().as_str() {
                "NOTE" => Some(("note", None)),
                "TIP" => Some(("tip", None)),
                "WARNING" => Some(("warning", None)),
                "IMPORTANT" => Some(("important", None)),
                "CAUTION" => Some(("danger", Some("Caution"))),
                _ => None,
            }?;
            Some((mapped, inner[close + 1..].trim_start().to_string()))
        });

        if let Some(((ty, title), first_rest)) = alert {
            let title_attr = title
                .map(|t| format!(" title=\"{}\"", t))
                .unwrap_or_default();
            out_lines.push(format!(
                "<callout type=\"{}\"{}>{}",
                ty, title_attr, first_rest
            ));
            i += 1;
            let mut last_was_opening = true;
            while i < lines.len() {
                let cont = lines[i].trim_start_matches(' ');
                let Some(rest) = cont.strip_prefix('>') else {
                    break;
                };
                let rest = rest.strip_prefix(' ').unwrap_or(rest);
                out_lines.push(rest.to_string());
                last_was_opening = false;
                i += 1;
            }
            if let Some(last) = out_lines.last_mut() {
                last.push_str("</callout>");
            }
            let _ = last_was_opening;
            continue;
        }

        out_lines.push(line.to_string());
        i += 1;
    }
    let mut prepared = out_lines.join("\n");
    if source.ends_with('\n') {
        prepared.push('\n');
    }
    prepared
}

fn prepare_toc_source(source: &str) -> String {
    if !source.to_lowercase().contains("<toc") {
        return source.to_string();
    }
    add_heading_ids(source)
}

const MAX_DEPTH: usize = 64;

/// Rendering context handed to components.
pub struct RenderCtx<'a> {
    registry: &'a Registry,
    options: &'a RenderOptions,
    diagnostics: &'a mut Vec<Diagnostic>,
    id_counter: usize,
    depth: usize,
    variables: HashMap<String, String>,
    include_stack: Vec<PathBuf>,
    headings: Vec<HeadingInfo>,
}

impl<'a> RenderCtx<'a> {
    fn new(
        registry: &'a Registry,
        options: &'a RenderOptions,
        diagnostics: &'a mut Vec<Diagnostic>,
        variables: HashMap<String, String>,
        headings: Vec<HeadingInfo>,
    ) -> Self {
        Self {
            registry,
            options,
            diagnostics,
            id_counter: 0,
            depth: 0,
            variables,
            include_stack: Vec::new(),
            headings,
        }
    }

    /// Value of a document variable (options + frontmatter), if set.
    pub fn variable(&self, name: &str) -> Option<&str> {
        self.variables.get(name).map(|s| s.as_str())
    }

    pub fn variables(&self) -> &HashMap<String, String> {
        &self.variables
    }

    /// Headings collected from the whole document (for `<toc>`).
    pub fn headings(&self) -> &[HeadingInfo] {
        &self.headings
    }

    pub(crate) fn include_contains(&self, path: &std::path::Path) -> bool {
        self.include_stack.iter().any(|p| p == path)
    }

    pub(crate) fn push_include(&mut self, path: PathBuf) {
        self.include_stack.push(path);
    }

    pub(crate) fn pop_include(&mut self) {
        self.include_stack.pop();
    }

    pub fn options(&self) -> &RenderOptions {
        self.options
    }

    /// Unique id fragment, e.g. `emd-tabs-1` (for radio groups / aria wiring).
    pub fn next_id(&mut self, prefix: &str) -> String {
        self.id_counter += 1;
        format!("{}-{}", prefix, self.id_counter)
    }

    /// Report a diagnostic at an explicit position.
    pub fn report(
        &mut self,
        level: DiagnosticLevel,
        line: usize,
        col: usize,
        message: impl Into<String>,
    ) {
        self.diagnostics.push(Diagnostic {
            level,
            message: message.into(),
            line,
            col,
            code: String::new(),
        });
    }

    pub fn report_problems(&mut self, problems: &[AttrProblem], line: usize, col: usize) {
        for p in problems {
            self.diagnostics.push(Diagnostic {
                level: p.level,
                message: p.message.clone(),
                line,
                col,
                code: p.code.clone(),
            });
        }
    }

    /// Render a Markdown fragment (with components and math) to HTML.
    /// Intended for custom components that need to render sub-content.
    /// Diagnostic positions inside this fragment are relative to its start.
    pub fn render_markdown(&mut self, text: &str) -> String {
        self.render_fragment(text, Anchor { line: 1, col: 1 })
    }

    /// Split raw container content into direct child components.
    pub fn split_children(&self, raw: &str) -> Vec<ChildNode> {
        split_children(raw, self.registry)
    }

    /// Render one direct child component found inside `raw_container`
    /// (used by container components such as `<gallery>` or `<grid>`).
    pub fn render_child_in(&mut self, raw_container: &str, child: &ChildNode) -> String {
        let Some(comp) = self.registry.get(&child.name) else {
            return escape_html(&child.content);
        };
        let (attrs, problems) = child.attrs.validated(&comp.schema());
        let base = Anchor { line: 1, col: 1 };
        let tag_anchor = anchor_at(raw_container, child.tag_start, base);
        self.report_problems(&problems, tag_anchor.line, tag_anchor.col);
        let content_anchor = anchor_at(raw_container, child.content_start, base);
        self.invoke_component(
            comp,
            &child.name,
            attrs,
            &child.content,
            content_anchor,
            tag_anchor,
        )
    }

    fn invoke_component(
        &mut self,
        comp: Arc<dyn crate::types::Component>,
        tag_name: &str,
        attrs: crate::types::Attributes,
        raw: &str,
        content_anchor: Anchor,
        tag_anchor: Anchor,
    ) -> String {
        let html = match comp.content_mode() {
            ContentMode::Markdown => {
                if self.depth >= MAX_DEPTH {
                    self.diagnostics.push(Diagnostic::coded(
                        DiagnosticLevel::Error,
                        format!("maximum nesting depth exceeded in `<{}>`", tag_name),
                        tag_anchor.line,
                        tag_anchor.col,
                        "DM002",
                    ));
                    escape_html(raw)
                } else {
                    self.depth += 1;
                    let rendered = self.render_fragment(raw, content_anchor);
                    self.depth -= 1;
                    rendered
                }
            }
            ContentMode::Plain => escape_html(raw.trim()),
            ContentMode::Raw => raw.to_string(),
            ContentMode::Leaf => String::new(),
        };

        let input = ComponentInput {
            tag_name: tag_name.to_string(),
            attrs,
            content: raw.to_string(),
            html,
        };
        match comp.render(self, &input) {
            Ok(fragment) => fragment,
            Err(msg) => {
                self.diagnostics.push(Diagnostic::coded(
                    DiagnosticLevel::Error,
                    msg.clone(),
                    tag_anchor.line,
                    tag_anchor.col,
                    "DM003",
                ));
                format!(
                    "<div class=\"emd-component-error\" data-component=\"{}\">{}</div>",
                    escape_attr(tag_name),
                    escape_html(&input.html),
                )
            }
        }
    }

    pub(crate) fn render_fragment(&mut self, text: &str, anchor: Anchor) -> String {
        let mut out = String::with_capacity(text.len() + 32);
        let mut pos = 0usize;
        let mut segment_start = 0usize;
        // Computed once per fragment (not once per tag) to avoid quadratic rescans.
        let protected = protected_ranges(text);
        let has_components =
            find_next_component_with_protected(text, 0, self.registry, &protected).is_some();

        loop {
            let Some(open) =
                find_next_component_with_protected(text, pos, self.registry, &protected)
            else {
                break;
            };
            let Some(parsed) = resolve_component(text, open.clone(), &protected) else {
                // Unclosed component tag: report and treat the opening tag
                // as ordinary text, then keep scanning after it.
                let a = anchor_at(text, open.start, anchor);
                self.diagnostics.push(Diagnostic::coded(
                    DiagnosticLevel::Error,
                    format!("unclosed tag `<{}>`", open.name),
                    a.line,
                    a.col,
                    "DM001",
                ));
                pos = open.end;
                continue;
            };

            // Flush preceding plain Markdown. When the fragment has
            // components and this segment has no blank line, it is a
            // partial paragraph around an inline component: render it
            // inline so the surrounding text stays in one paragraph.
            let before = &text[segment_start..open.start];
            let inline_before = has_components && !before.contains("\n\n");
            out.push_str(&render_plain_segment(before, inline_before));

            let comp = self
                .registry
                .get(&open.name)
                .expect("find_next_component returns only registered tags");
            let (attrs, problems) = open.attrs.validated(&comp.schema());
            let tag_anchor = anchor_at(text, open.start, anchor);
            self.report_problems(&problems, tag_anchor.line, tag_anchor.col);

            let raw = &text[parsed.content_start..parsed.content_end];
            let content_anchor = anchor_at(text, parsed.content_start, anchor);
            let fragment =
                self.invoke_component(comp, &open.name, attrs, raw, content_anchor, tag_anchor);
            out.push_str(&fragment);

            pos = parsed.end;
            segment_start = parsed.end;
            if pos >= text.len() {
                break;
            }
        }

        let tail = &text[segment_start..];
        let inline_tail = has_components && !tail.contains("\n\n");
        out.push_str(&render_plain_segment(tail, inline_tail));
        out
    }
}

/// Render a component-free segment: Markdown with math spans extracted.
/// In `inline` mode a single-paragraph result loses its `<p>` wrapper so
/// text around inline components stays in one flowing paragraph.
fn render_plain_segment(text: &str, inline: bool) -> String {
    fn md(text: &str, inline: bool) -> String {
        let html = markdown_to_html(text);
        if inline {
            // Block rendering eats edge whitespace; at a component boundary
            // that whitespace is the separator between words, so restore it.
            let stripped = strip_paragraph(&html);
            if stripped.is_empty() {
                return String::new();
            }
            let mut out = String::new();
            if text.starts_with(|c: char| c.is_whitespace()) {
                out.push(' ');
            }
            out.push_str(stripped);
            if text.ends_with(|c: char| c.is_whitespace()) {
                out.push(' ');
            }
            out
        } else {
            html
        }
    }
    let spans = find_math_spans(text);
    if spans.is_empty() {
        return md(text, inline);
    }
    let mut out = String::new();
    let mut last = 0usize;
    for sp in &spans {
        out.push_str(&md(&text[last..sp.start], inline));
        let tex_attr = escape_attr(&sp.tex);
        if sp.display {
            out.push_str(&format!(
                "<div class=\"emd-math emd-math--display\" data-tex=\"{}\">$${}$$</div>",
                tex_attr,
                escape_html(&sp.tex)
            ));
        } else {
            out.push_str(&format!(
                "<span class=\"emd-math\" data-tex=\"{}\">\\({}\\)</span>",
                tex_attr,
                escape_html(&sp.tex)
            ));
        }
        last = sp.end;
    }
    out.push_str(&md(&text[last..], inline));
    out
}

/// The rendering engine: a registry plus options.
pub struct Engine {
    registry: Registry,
    options: RenderOptions,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    /// Engine with all built-in components and default options.
    pub fn new() -> Self {
        Self {
            registry: Registry::with_builtins(),
            options: RenderOptions::default(),
        }
    }

    pub fn with_options(options: RenderOptions) -> Self {
        Self {
            registry: Registry::with_builtins(),
            options,
        }
    }

    pub fn with_registry(registry: Registry, options: RenderOptions) -> Self {
        Self { registry, options }
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    pub fn registry_mut(&mut self) -> &mut Registry {
        &mut self.registry
    }

    pub fn options(&self) -> &RenderOptions {
        &self.options
    }

    pub fn options_mut(&mut self) -> &mut RenderOptions {
        &mut self.options
    }

    /// Render a whole document.
    pub fn render(&self, source: &str) -> RenderResult {
        let frontmatter = parse_frontmatter(source);
        let body = &source[frontmatter.body_start..];
        let with_alerts = convert_github_alerts(body);
        let prepared = prepare_toc_source(&with_alerts);
        let headings = collect_headings(&prepared);

        let mut variables = self.options.variables.clone();
        for (k, v) in &frontmatter.metadata {
            variables.insert(k.clone(), v.clone());
        }

        let base_line = frontmatter.line_offset + 1;
        let mut diagnostics = Vec::new();
        let mut ctx = RenderCtx::new(
            &self.registry,
            &self.options,
            &mut diagnostics,
            variables,
            headings,
        );
        let fragment = ctx.render_fragment(
            &prepared,
            Anchor {
                line: base_line,
                col: 1,
            },
        );
        let mut html = fragment;
        if self.options.standalone {
            let title = if !self.options.title.is_empty() && self.options.title != "Document" {
                self.options.title.clone()
            } else if let Some(t) = frontmatter.metadata.get("title") {
                t.clone()
            } else if self.options.title.is_empty() {
                "Document".to_string()
            } else {
                self.options.title.clone()
            };
            html = crate::assets::wrap_standalone_with_options(
                &html,
                &title,
                self.options.with_js,
                &self.options.theme,
                self.options.minify,
            );
        } else if self.options.with_js {
            html.push_str("\n<script>\n");
            html.push_str(crate::assets::DEFAULT_JS);
            html.push_str("\n</script>\n");
        }
        RenderResult {
            html,
            diagnostics,
            metadata: frontmatter.metadata,
        }
    }
}

/// Convenience one-shot rendering with built-ins and default options.
pub fn render_default(source: &str) -> RenderResult {
    Engine::new().render(source)
}
