//! Core types: attributes, schemas, components, diagnostics.

use std::fmt;

/// Severity of a diagnostic produced during parsing/validation/rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticLevel {
    Warning,
    Error,
}

/// A single diagnostic with a 1-based line/column position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub level: DiagnosticLevel,
    pub message: String,
    pub line: usize,
    pub col: usize,
    /// Stable machine code such as `DM001` (empty when not applicable).
    pub code: String,
}

impl Diagnostic {
    pub fn warning(message: impl Into<String>, line: usize, col: usize) -> Self {
        Self {
            level: DiagnosticLevel::Warning,
            message: message.into(),
            line,
            col,
            code: String::new(),
        }
    }
    pub fn error(message: impl Into<String>, line: usize, col: usize) -> Self {
        Self {
            level: DiagnosticLevel::Error,
            message: message.into(),
            line,
            col,
            code: String::new(),
        }
    }
    pub fn coded(
        level: DiagnosticLevel,
        message: impl Into<String>,
        line: usize,
        col: usize,
        code: &str,
    ) -> Self {
        Self {
            level,
            message: message.into(),
            line,
            col,
            code: code.to_string(),
        }
    }
    pub fn with_code(mut self, code: &str) -> Self {
        self.code = code.to_string();
        self
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self.level {
            DiagnosticLevel::Warning => "warning",
            DiagnosticLevel::Error => "error",
        };
        if self.code.is_empty() {
            write!(f, "{}:{}: {}: {}", self.line, self.col, kind, self.message)
        } else {
            write!(
                f,
                "{}:{}: {} {}: {}",
                self.line, self.col, self.code, kind, self.message
            )
        }
    }
}

/// One validation problem found while validating attributes against a schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttrProblem {
    pub level: DiagnosticLevel,
    pub message: String,
    /// Stable machine code such as `DM101` (empty when not applicable).
    pub code: String,
}

/// Raw attribute value as parsed from a tag: boolean flag or text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttrValue {
    Flag,
    Text(String),
}

/// Parsed tag attributes. Names are stored lower-cased; lookup is case-insensitive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Attributes(pub Vec<(String, AttrValue)>);

impl Attributes {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    /// Insert or replace an attribute (name is lower-cased).
    pub fn set(&mut self, name: &str, value: AttrValue) {
        let key = name.to_ascii_lowercase();
        if let Some(slot) = self.0.iter_mut().find(|(n, _)| *n == key) {
            slot.1 = value;
        } else {
            self.0.push((key, value));
        }
    }

    pub fn set_str(&mut self, name: &str, value: impl Into<String>) {
        self.set(name, AttrValue::Text(value.into()));
    }

    pub fn get(&self, name: &str) -> Option<&AttrValue> {
        let key = name.to_ascii_lowercase();
        self.0.iter().find(|(n, _)| *n == key).map(|(_, v)| v)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Text value, if present and not a bare flag.
    pub fn get_str(&self, name: &str) -> Option<&str> {
        match self.get(name) {
            Some(AttrValue::Text(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn get_bool(&self, name: &str, default: bool) -> bool {
        match self.get(name) {
            None => default,
            Some(AttrValue::Flag) => true,
            Some(AttrValue::Text(s)) => parse_bool(s).unwrap_or(default),
        }
    }

    pub fn get_i64(&self, name: &str, default: i64) -> i64 {
        self.get_str(name)
            .and_then(|s| s.trim().parse::<i64>().ok())
            .unwrap_or(default)
    }

    pub fn get_f64(&self, name: &str, default: f64) -> f64 {
        self.get_str(name)
            .and_then(|s| s.trim().replace(',', ".").parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(default)
    }

    /// Comma-separated list value (empty list for a missing/flag attribute).
    pub fn get_list(&self, name: &str) -> Vec<String> {
        match self.get_str(name) {
            Some(s) => s
                .split(',')
                .map(|part| part.trim().to_string())
                .filter(|part| !part.is_empty())
                .collect(),
            None => Vec::new(),
        }
    }

    pub fn iter(&self) -> std::slice::Iter<'_, (String, AttrValue)> {
        self.0.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Validate against `schema`: apply defaults, coerce enum values to their
    /// canonical spelling, and collect problems. Unknown attributes produce a
    /// warning (`data-*` / `aria-*` are allowed silently).
    pub fn validated(&self, schema: &[AttrSpec]) -> (Attributes, Vec<AttrProblem>) {
        let mut out = Attributes(self.0.clone());
        let mut problems = Vec::new();

        for spec in schema {
            match out.get(&spec.name) {
                None => {
                    if spec.required {
                        problems.push(AttrProblem {
                            level: DiagnosticLevel::Error,
                            message: format!("missing required attribute `{}`", spec.name),
                            code: "DM101".to_string(),
                        });
                    }
                    if let Some(def) = &spec.default {
                        out.set_str(&spec.name, def.clone());
                    }
                }
                Some(AttrValue::Flag) => {
                    if spec.ty != AttrType::Bool {
                        problems.push(AttrProblem {
                            level: DiagnosticLevel::Warning,
                            message: format!(
                                "attribute `{}` expects `{}`; value ignored",
                                spec.name, spec.ty
                            ),
                            code: "DM102".to_string(),
                        });
                    }
                }
                Some(AttrValue::Text(value)) => {
                    let v = value.trim().to_string();
                    match &spec.ty {
                        AttrType::Text => {}
                        AttrType::Integer => match v.parse::<i64>() {
                            Ok(n) => check_bounds(spec, n as f64, &mut problems),
                            Err(_) => problems.push(AttrProblem {
                                level: DiagnosticLevel::Error,
                                message: format!(
                                    "attribute `{}` must be an integer, got `{}`",
                                    spec.name, value
                                ),
                                code: "DM103".to_string(),
                            }),
                        },
                        AttrType::Bool => {
                            if parse_bool(&v).is_none() {
                                problems.push(AttrProblem {
                                    level: DiagnosticLevel::Error,
                                    message: format!(
                                        "attribute `{}` must be a boolean, got `{}`",
                                        spec.name, value
                                    ),
                                    code: "DM104".to_string(),
                                });
                            }
                        }
                        AttrType::Number => match v.replace(',', ".").parse::<f64>() {
                            Ok(n) if n.is_finite() => check_bounds(spec, n, &mut problems),
                            _ => problems.push(AttrProblem {
                                level: DiagnosticLevel::Error,
                                message: format!(
                                    "attribute `{}` must be a number, got `{}`",
                                    spec.name, value
                                ),
                                code: "DM106".to_string(),
                            }),
                        },
                        AttrType::Url => {
                            if !is_safe_url_value(&v) {
                                problems.push(AttrProblem {
                                    level: DiagnosticLevel::Error,
                                    message: format!(
                                        "attribute `{}` must be a safe URL, got `{}`",
                                        spec.name, value
                                    ),
                                    code: "DM107".to_string(),
                                });
                            }
                        }
                        AttrType::Date => {
                            if parse_date_days(&v).is_none() {
                                problems.push(AttrProblem {
                                    level: DiagnosticLevel::Error,
                                    message: format!(
                                        "attribute `{}` must be a date like 2026-12-20, got `{}`",
                                        spec.name, value
                                    ),
                                    code: "DM108".to_string(),
                                });
                            }
                        }
                        AttrType::List(inner) => {
                            let items: Vec<String> = v
                                .split(',')
                                .map(|p| p.trim().to_string())
                                .filter(|p| !p.is_empty())
                                .collect();
                            for item in &items {
                                let ok = match &**inner {
                                    AttrType::Integer => item.parse::<i64>().is_ok(),
                                    AttrType::Number => item
                                        .replace(',', ".")
                                        .parse::<f64>()
                                        .map(|n| n.is_finite())
                                        .unwrap_or(false),
                                    AttrType::Bool => parse_bool(item).is_some(),
                                    AttrType::Enum(allowed) => {
                                        allowed.iter().any(|a| a.eq_ignore_ascii_case(item))
                                    }
                                    AttrType::Url => is_safe_url_value(item),
                                    AttrType::Date => parse_date_days(item).is_some(),
                                    _ => true,
                                };
                                if !ok {
                                    problems.push(AttrProblem {
                                        level: DiagnosticLevel::Error,
                                        message: format!(
                                            "attribute `{}` list item `{}` has the wrong type",
                                            spec.name, item
                                        ),
                                        code: "DM110".to_string(),
                                    });
                                    break;
                                }
                            }
                            if let AttrType::Enum(allowed) = &**inner {
                                let normalized: Vec<String> = items
                                    .iter()
                                    .filter_map(|item| {
                                        allowed
                                            .iter()
                                            .find(|a| a.eq_ignore_ascii_case(item))
                                            .cloned()
                                    })
                                    .collect();
                                out.set_str(&spec.name, normalized.join(","));
                            }
                        }
                        AttrType::Enum(allowed) => {
                            match allowed.iter().find(|a| a.eq_ignore_ascii_case(&v)) {
                                Some(canonical) => out.set_str(&spec.name, canonical.clone()),
                                None => problems.push(AttrProblem {
                                    level: DiagnosticLevel::Error,
                                    message: format!(
                                        "attribute `{}` must be one of [{}], got `{}`",
                                        spec.name,
                                        allowed.join(", "),
                                        value
                                    ),
                                    code: "DM105".to_string(),
                                }),
                            }
                        }
                    }
                }
            }
        }

        for (name, _) in &self.0 {
            if name.starts_with("data-") || name.starts_with("aria-") {
                continue;
            }
            if !schema.iter().any(|s| s.name.eq_ignore_ascii_case(name)) {
                let message = match suggest_attribute(name, schema) {
                    Some(suggestion) => format!(
                        "unknown attribute `{}` (ignored); did you mean `{}`?",
                        name, suggestion
                    ),
                    None => format!("unknown attribute `{}` (ignored)", name),
                };
                problems.push(AttrProblem {
                    level: DiagnosticLevel::Warning,
                    message,
                    code: "DM109".to_string(),
                });
            }
        }

        (out, problems)
    }
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn check_bounds(spec: &AttrSpec, value: f64, problems: &mut Vec<AttrProblem>) {
    if let Some(min) = spec.min {
        if value < min {
            problems.push(AttrProblem {
                level: DiagnosticLevel::Error,
                message: format!(
                    "attribute `{}` must be at least {}, got {}",
                    spec.name, min, value
                ),
                code: "DM111".to_string(),
            });
        }
    }
    if let Some(max) = spec.max {
        if value > max {
            problems.push(AttrProblem {
                level: DiagnosticLevel::Error,
                message: format!(
                    "attribute `{}` must be at most {}, got {}",
                    spec.name, max, value
                ),
                code: "DM111".to_string(),
            });
        }
    }
}

fn suggest_attribute<'a>(name: &str, schema: &'a [AttrSpec]) -> Option<&'a str> {
    let lower = name.to_ascii_lowercase();
    let mut best: Option<(&str, usize)> = None;
    for spec in schema {
        let dist = edit_distance(&lower, &spec.name.to_ascii_lowercase());
        if best.map(|(_, d)| dist < d).unwrap_or(true) {
            best = Some((spec.name.as_str(), dist));
        }
    }
    match best {
        Some((candidate, dist)) if dist <= 2 || candidate.starts_with(&lower) => Some(candidate),
        _ => None,
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let av: Vec<char> = a.chars().collect();
    let bv: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=bv.len()).collect();
    for i in 1..=av.len() {
        let mut cur = vec![i];
        for j in 1..=bv.len() {
            let cost = if av[i - 1] == bv[j - 1] { 0 } else { 1 };
            cur.push((prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost));
        }
        prev = cur;
    }
    prev[bv.len()]
}

/// A value is safe for href/src attributes: no script schemes, no whitespace
/// or control characters. Relative paths and anchors are allowed.
pub(crate) fn is_safe_url_value(value: &str) -> bool {
    let v = value.trim();
    if v.is_empty() || v.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let lower = v.to_ascii_lowercase();
    !(lower.starts_with("javascript:")
        || lower.starts_with("vbscript:")
        || lower.starts_with("data:text/html"))
}

/// Parse `YYYY-MM-DD` into days since 1970-01-01 (UTC). `None` if invalid.
pub(crate) fn parse_date_days(s: &str) -> Option<i64> {
    let parts: Vec<&str> = s.trim().split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let y: i64 = parts[0].parse().ok()?;
    let m: i64 = parts[1].parse().ok()?;
    let d: i64 = parts[2].parse().ok()?;
    if !(1..=12).contains(&m) || parts[0].len() != 4 || parts[1].len() != 2 || parts[2].len() != 2 {
        return None;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let dim = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ][(m - 1) as usize];
    if d < 1 || d > dim {
        return None;
    }
    Some(days_from_civil(y, m, d))
}

/// Days since 1970-01-01 for a civil (proleptic Gregorian) date.
pub(crate) fn days_from_civil(y_in: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y_in - 1 } else { y_in };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Declared type of an attribute in a component schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttrType {
    Text,
    Integer,
    Number,
    Bool,
    Url,
    Date,
    Enum(Vec<String>),
    List(Box<AttrType>),
}

impl fmt::Display for AttrType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AttrType::Text => write!(f, "string"),
            AttrType::Integer => write!(f, "integer"),
            AttrType::Number => write!(f, "number"),
            AttrType::Bool => write!(f, "boolean"),
            AttrType::Url => write!(f, "url"),
            AttrType::Date => write!(f, "date (YYYY-MM-DD)"),
            AttrType::Enum(v) => write!(f, "one of [{}]", v.join(", ")),
            AttrType::List(inner) => write!(f, "list of {}", inner),
        }
    }
}

/// Schema entry for one attribute.
#[derive(Debug, Clone, PartialEq)]
pub struct AttrSpec {
    pub name: String,
    pub ty: AttrType,
    pub required: bool,
    pub default: Option<String>,
    /// Inclusive lower bound for integer/number attributes.
    pub min: Option<f64>,
    /// Inclusive upper bound for integer/number attributes.
    pub max: Option<f64>,
}

impl AttrSpec {
    pub fn text(name: &str) -> Self {
        Self {
            name: name.into(),
            ty: AttrType::Text,
            required: false,
            default: None,
            min: None,
            max: None,
        }
    }
    pub fn integer(name: &str) -> Self {
        Self {
            name: name.into(),
            ty: AttrType::Integer,
            required: false,
            default: None,
            min: None,
            max: None,
        }
    }
    pub fn number(name: &str) -> Self {
        Self {
            name: name.into(),
            ty: AttrType::Number,
            required: false,
            default: None,
            min: None,
            max: None,
        }
    }
    pub fn url(name: &str) -> Self {
        Self {
            name: name.into(),
            ty: AttrType::Url,
            required: false,
            default: None,
            min: None,
            max: None,
        }
    }
    pub fn date(name: &str) -> Self {
        Self {
            name: name.into(),
            ty: AttrType::Date,
            required: false,
            default: None,
            min: None,
            max: None,
        }
    }
    pub fn list_of(name: &str, inner: AttrType) -> Self {
        Self {
            name: name.into(),
            ty: AttrType::List(Box::new(inner)),
            required: false,
            default: None,
            min: None,
            max: None,
        }
    }
    pub fn boolean(name: &str) -> Self {
        Self {
            name: name.into(),
            ty: AttrType::Bool,
            required: false,
            default: Some("false".into()),
            min: None,
            max: None,
        }
    }
    pub fn enum_type(name: &str, values: &[&str]) -> Self {
        Self {
            name: name.into(),
            ty: AttrType::Enum(values.iter().map(|s| s.to_string()).collect()),
            required: false,
            default: None,
            min: None,
            max: None,
        }
    }
    pub fn min(mut self, value: f64) -> Self {
        self.min = Some(value);
        self
    }
    pub fn max(mut self, value: f64) -> Self {
        self.max = Some(value);
        self
    }
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = Some(min);
        self.max = Some(max);
        self
    }
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }
    pub fn with_default(mut self, value: &str) -> Self {
        self.default = Some(value.into());
        self
    }
}

/// How a component's inner content is treated before `render` is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentMode {
    /// Inner source is recursively rendered as enhanced Markdown to HTML
    /// (available as `input.html`).
    Markdown,
    /// Inner source is passed through unparsed (`input.html == input.content`);
    /// the component escapes/embeds it itself (mermaid, code, ...).
    Raw,
    /// Inner source is HTML-escaped plain text (`input.html` is escaped).
    Plain,
    /// No meaningful inner content (self-closing embeds); `input.content`
    /// still holds the raw text between paired tags if any.
    Leaf,
}

/// Input handed to a component by the renderer.
pub struct ComponentInput {
    /// Tag name as written in the source (lower-cased), e.g. `note` for `<note>`.
    pub tag_name: String,
    /// Validated attributes (defaults applied, enums normalised).
    pub attrs: Attributes,
    /// Raw inner source between the opening and closing tags (trimmed only
    /// by the component itself if desired).
    pub content: String,
    /// Prepared content per `ContentMode`: rendered HTML for `Markdown`,
    /// escaped text for `Plain`, raw source for `Raw`, empty for `Leaf`.
    pub html: String,
}

/// A custom element. Implement this trait and register it in a [`crate::Registry`].
pub trait Component: Send + Sync {
    /// Canonical component name (for diagnostics / docs).
    fn name(&self) -> &str;
    /// One-sentence description used by generated documentation and hover
    /// hints. Defaults to the built-in tag documentation table.
    fn description(&self) -> &str {
        crate::tagdocs::description(self.name()).unwrap_or("")
    }
    /// Short enhanced-Markdown example used by generated documentation.
    /// Defaults to the built-in examples table (empty = synthesise one).
    fn example(&self) -> &str {
        crate::tagdocs::example(self.name()).unwrap_or("")
    }
    /// How inner content is prepared before `render`.
    fn content_mode(&self) -> ContentMode {
        ContentMode::Markdown
    }
    /// Attribute schema used for validation and defaults.
    fn schema(&self) -> Vec<AttrSpec> {
        Vec::new()
    }
    /// Render the component to an HTML fragment.
    fn render(
        &self,
        ctx: &mut crate::RenderCtx<'_>,
        input: &ComponentInput,
    ) -> Result<String, String>;
}
