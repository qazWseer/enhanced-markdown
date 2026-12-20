//! Second wave of built-in components (part 1: text, structure, media, data).
//! Part 2 lives in `builtins_extra2.rs`.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::builtins::{line_col_in, validate_child};
use crate::parser::ChildNode;
use crate::registry::Registry;
use crate::renderer::{escape_attr, escape_html, slugify, strip_paragraph, RenderCtx};
use crate::types::{
    is_safe_url_value, parse_date_days, AttrSpec, Attributes, Component, ComponentInput,
    ContentMode, DiagnosticLevel,
};

pub(crate) fn child_attrs(
    ctx: &mut RenderCtx<'_>,
    raw: &str,
    child: &ChildNode,
    schema: &[AttrSpec],
) -> Attributes {
    let (line, col) = line_col_in(raw, child.tag_start);
    validate_child(ctx, child, schema, line, col)
}

pub(crate) fn safe_url(url: &str) -> bool {
    is_safe_url_value(url)
}

pub(crate) fn valid_css_length(s: &str) -> bool {
    let t = s.trim();
    !t.is_empty()
        && t.len() <= 12
        && t.chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | '%' | 'p' | 'x' | 'r' | 'e' | 'm'))
}

fn format_num(v: f64, precision: usize) -> String {
    let mut s = format!("{:.*}", precision.min(6), v);
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    s.replace('.', ",")
}

fn today_days() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86400) as i64)
        .unwrap_or(0)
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

fn plural_days(n: i64) -> &'static str {
    let a = n.abs() % 10;
    let b = n.abs() % 100;
    if a == 1 && b != 11 {
        "день"
    } else if (2..=4).contains(&a) && !(12..=14).contains(&b) {
        "дня"
    } else {
        "дней"
    }
}

// ------------------------------------------------------------------ text

pub struct AbbrComponent;
impl Component for AbbrComponent {
    fn name(&self) -> &str {
        "abbr"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Plain
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::text("title").required()]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!(
            "<abbr class=\"emd-abbr\" title=\"{}\" tabindex=\"0\">{}</abbr>",
            escape_attr(input.attrs.get_str("title").unwrap_or("")),
            input.html.trim()
        ))
    }
}

pub struct RubyComponent;
impl Component for RubyComponent {
    fn name(&self) -> &str {
        "ruby"
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!(
            "<ruby class=\"emd-ruby\">{}</ruby>",
            strip_paragraph(&input.html)
        ))
    }
}

pub struct DateComponent;
impl Component for DateComponent {
    fn name(&self) -> &str {
        "date"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::date("value").required(),
            AttrSpec::enum_type("format", &["long", "short", "iso"]).with_default("long"),
            AttrSpec::boolean("relative"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let raw = input.attrs.get_str("value").unwrap_or("").trim();
        let days = parse_date_days(raw).ok_or_else(|| format!("invalid date `{}`", raw))?;
        let (y, m, d) = civil_from_days(days);
        let format = input.attrs.get_str("format").unwrap_or("long");
        let mut text = match format {
            "short" => format!("{:02}.{:02}.{}", d, m, y),
            "iso" => raw.to_string(),
            _ => {
                const MONTHS: [&str; 12] = [
                    "января",
                    "февраля",
                    "марта",
                    "апреля",
                    "мая",
                    "июня",
                    "июля",
                    "августа",
                    "сентября",
                    "октября",
                    "ноября",
                    "декабря",
                ];
                format!("{} {} {} г.", d, MONTHS[(m - 1) as usize], y)
            }
        };
        if input.attrs.get_bool("relative", false) {
            let today = _ctx.options().today_days.unwrap_or_else(today_days);
            let diff = days - today;
            let rel = match diff {
                0 => "сегодня".to_string(),
                1 => "завтра".to_string(),
                -1 => "вчера".to_string(),
                n if n > 0 => format!("через {} {}", n, plural_days(n)),
                n => format!("{} {} назад", -n, plural_days(n)),
            };
            text = format!("{} ({})", text, rel);
        }
        Ok(format!(
            "<time class=\"emd-date\" datetime=\"{}\">{}</time>",
            escape_attr(raw),
            escape_html(&text)
        ))
    }
}

pub struct UserComponent;
impl Component for UserComponent {
    fn name(&self) -> &str {
        "user"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("name").required(),
            AttrSpec::text("role"),
            AttrSpec::enum_type("status", &["online", "away", "busy", "offline"])
                .with_default("offline"),
            AttrSpec::url("href"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let name = input.attrs.get_str("name").unwrap_or("").trim();
        if name.is_empty() {
            return Err("`<user>` requires a non-empty `name`".into());
        }
        let role = input.attrs.get_str("role").unwrap_or("").trim();
        let status = input.attrs.get_str("status").unwrap_or("offline");
        let href = input.attrs.get_str("href").unwrap_or("").trim();
        if !href.is_empty() && !safe_url(href) {
            return Err(format!("unsafe href in `<user>`: `{}`", href));
        }
        let initials: String = name
            .split_whitespace()
            .take(2)
            .filter_map(|w| w.chars().next())
            .flat_map(|c| c.to_uppercase())
            .collect();
        let color = name.bytes().map(|b| b as u32).sum::<u32>() % 8;
        let label = if role.is_empty() {
            format!(
                "<span class=\"emd-user__name\">{}</span>",
                escape_html(name)
            )
        } else {
            format!(
                "<span class=\"emd-user__name\">{}</span> <span class=\"emd-user__role\">{}</span>",
                escape_html(name),
                escape_html(role)
            )
        };
        let inner = format!(
            "<span class=\"emd-avatar emd-avatar--c{} {}-{}\" aria-hidden=\"true\">{}</span><span class=\"emd-user__label\">{}</span>",
            color,
            "emd-user__status",
            escape_attr(status),
            escape_html(&initials),
            label
        );
        if href.is_empty() {
            Ok(format!("<span class=\"emd-user\">{}</span>", inner))
        } else {
            Ok(format!(
                "<a class=\"emd-user\" href=\"{}\">{}</a>",
                escape_attr(href),
                inner
            ))
        }
    }
}

pub struct TooltipComponent;
impl Component for TooltipComponent {
    fn name(&self) -> &str {
        "tooltip"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::text("text").required()]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!(
            "<span class=\"emd-tooltip\" tabindex=\"0\" data-tooltip=\"{}\">{}</span>",
            escape_attr(input.attrs.get_str("text").unwrap_or("")),
            strip_paragraph(&input.html)
        ))
    }
}

pub struct BlurComponent;
impl Component for BlurComponent {
    fn name(&self) -> &str {
        "blur"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Plain
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::text("label").with_default("Показать")]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!(
            "<span class=\"emd-blur\"><span class=\"emd-blur__text\">{}</span><button type=\"button\" class=\"emd-blur__btn\" data-blur-toggle aria-expanded=\"false\">{}</button></span>",
            input.html.trim(),
            escape_html(input.attrs.get_str("label").unwrap_or("Показать"))
        ))
    }
}

pub struct CopyComponent;
impl Component for CopyComponent {
    fn name(&self) -> &str {
        "copy"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Plain
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("label").with_default("Копировать"),
            AttrSpec::text("icon"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let label = input.attrs.get_str("label").unwrap_or("Копировать");
        let icon = input.attrs.get_str("icon").unwrap_or("");
        Ok(format!(
            "<button type=\"button\" class=\"emd-copy-inline\" data-copy-value=\"{}\">{}<span data-copy-label>{}</span></button>",
            escape_attr(input.content.trim()),
            if icon.is_empty() { String::new() } else { format!("<span aria-hidden=\"true\">{}</span> ", escape_html(icon)) },
            escape_html(label)
        ))
    }
}

pub struct ShortcutComponent;
impl Component for ShortcutComponent {
    fn name(&self) -> &str {
        "shortcut"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("keys").required(),
            AttrSpec::enum_type("platform", &["auto", "windows", "macos"]).with_default("auto"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let platform = input.attrs.get_str("platform").unwrap_or("auto");
        let is_mac = platform == "macos" || (platform == "auto" && cfg!(target_os = "macos"));
        let raw = input.attrs.get_str("keys").unwrap_or("");
        let parts: Vec<String> = raw
            .split(|c| c == '+' || c == ',' || c == ';')
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .map(|p| {
                let low = p.to_ascii_lowercase();
                let label = match low.as_str() {
                    "ctrl" | "control" => {
                        if is_mac {
                            "⌃".to_string()
                        } else {
                            "Ctrl".into()
                        }
                    }
                    "cmd" | "command" | "meta" | "win" | "super" => {
                        if is_mac {
                            "⌘".into()
                        } else {
                            "Win".into()
                        }
                    }
                    "alt" | "option" => {
                        if is_mac {
                            "⌥".into()
                        } else {
                            "Alt".into()
                        }
                    }
                    "shift" => {
                        if is_mac {
                            "⇧".into()
                        } else {
                            "Shift".into()
                        }
                    }
                    "enter" | "return" => {
                        if is_mac {
                            "⏎".into()
                        } else {
                            "Enter".into()
                        }
                    }
                    "esc" | "escape" => "Esc".into(),
                    "space" => {
                        if is_mac {
                            "␣".into()
                        } else {
                            "Space".into()
                        }
                    }
                    "up" | "arrowup" => "↑".into(),
                    "down" | "arrowdown" => "↓".into(),
                    "left" | "arrowleft" => "←".into(),
                    "right" | "arrowright" => "→".into(),
                    _ => {
                        if p.chars().count() == 1 {
                            p.to_uppercase()
                        } else {
                            p
                        }
                    }
                };
                format!("<kbd class=\"emd-kbd\">{}</kbd>", escape_html(&label))
            })
            .collect();
        if parts.is_empty() {
            return Err("`<shortcut>` requires a non-empty `keys` attribute".into());
        }
        Ok(format!(
            "<span class=\"emd-shortcut\">{}</span>",
            parts.join("<span class=\"emd-shortcut__sep\" aria-hidden=\"true\">+</span>")
        ))
    }
}

pub struct ColorComponent;
impl Component for ColorComponent {
    fn name(&self) -> &str {
        "color"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::text("value").required(), AttrSpec::text("label")]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let raw = input.attrs.get_str("value").unwrap_or("").trim();
        let (style_value, rgb) = parse_css_color(raw).ok_or_else(|| {
            format!(
                "invalid color value `{}` (use #RGB, #RRGGBB or rgb(...))",
                raw
            )
        })?;
        let label = input.attrs.get_str("label").unwrap_or(raw);
        let fg = match rgb {
            Some((r, g, b)) => {
                let lum = 0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64;
                if lum > 150.0 {
                    "#111827"
                } else {
                    "#ffffff"
                }
            }
            None => "inherit",
        };
        Ok(format!(
            "<span class=\"emd-color\"><span class=\"emd-color__swatch\" style=\"background:{};color:{}\" aria-hidden=\"true\"></span><code>{}</code><button type=\"button\" class=\"emd-color__copy\" data-copy-value=\"{}\" aria-label=\"Копировать цвет\">⧉</button></span>",
            escape_attr(&style_value),
            fg,
            escape_html(label),
            escape_attr(raw)
        ))
    }
}

fn parse_css_color(raw: &str) -> Option<(String, Option<(u8, u8, u8)>)> {
    let v = raw.trim();
    if let Some(hex) = v.strip_prefix('#') {
        let expanded = if hex.len() == 3 {
            hex.chars()
                .map(|c| format!("{}{}", c, c))
                .collect::<String>()
        } else {
            hex.to_string()
        };
        if expanded.len() == 6 && expanded.chars().all(|c| c.is_ascii_hexdigit()) {
            let r = u8::from_str_radix(&expanded[0..2], 16).ok()?;
            let g = u8::from_str_radix(&expanded[2..4], 16).ok()?;
            let b = u8::from_str_radix(&expanded[4..6], 16).ok()?;
            return Some((
                format!("#{}", expanded.to_ascii_lowercase()),
                Some((r, g, b)),
            ));
        }
        return None;
    }
    if let Some(inner) = v.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
        if parts.len() != 3 {
            return None;
        }
        let mut rgb = [0u8; 3];
        for (i, p) in parts.iter().enumerate() {
            let n: i32 = p.parse().ok()?;
            if !(0..=255).contains(&n) {
                return None;
            }
            rgb[i] = n as u8;
        }
        return Some((v.to_string(), Some((rgb[0], rgb[1], rgb[2]))));
    }
    if v.chars().all(|c| c.is_ascii_alphabetic()) && !v.is_empty() {
        return Some((v.to_ascii_lowercase(), None));
    }
    None
}

const UNIT_FACTORS: [(&str, f64); 8] = [
    ("px", 1.0),
    ("rem", 16.0),
    ("em", 16.0),
    ("in", 96.0),
    ("cm", 96.0 / 2.54),
    ("mm", 96.0 / 25.4),
    ("pt", 96.0 / 72.0),
    ("%", 1.0),
];

pub struct UnitComponent;
impl Component for UnitComponent {
    fn name(&self) -> &str {
        "unit"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::number("value").required(),
            AttrSpec::enum_type("from", &["px", "rem", "em", "%", "cm", "mm", "in", "pt"])
                .with_default("px"),
            AttrSpec::enum_type("to", &["px", "rem", "em", "%", "cm", "mm", "in", "pt"])
                .with_default("rem"),
            AttrSpec::integer("precision")
                .with_default("2")
                .range(0.0, 6.0),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let value = input.attrs.get_f64("value", f64::NAN);
        if !value.is_finite() {
            return Err("`<unit>` requires a numeric `value`".into());
        }
        let from = input.attrs.get_str("from").unwrap_or("px");
        let to = input.attrs.get_str("to").unwrap_or("rem");
        let precision = input.attrs.get_i64("precision", 2).clamp(0, 6) as usize;
        let factor = |u: &str| UNIT_FACTORS.iter().find(|(n, _)| *n == u).map(|(_, f)| *f);
        let (Some(ff), Some(tf)) = (factor(from), factor(to)) else {
            return Err("unknown unit".into());
        };
        if (from == "%") != (to == "%") {
            return Err("cannot convert between % and absolute units".into());
        }
        let converted = value * ff / tf;
        let initial = format!("{}{}", format_num(value, precision), from);
        Ok(format!(
            "<button type=\"button\" class=\"emd-unit\" data-unit-value=\"{}\" data-unit-from=\"{}\" data-unit-to=\"{}\" data-unit-precision=\"{}\" title=\"Нажмите, чтобы перевести\">{}</button>",
            value,
            escape_attr(from),
            escape_attr(to),
            precision,
            escape_html(&initial)
        ))
        .map(|s| {
            let _ = converted;
            s
        })
    }
}

// ---------------------------------------------------------- interactive text

pub struct RatingComponent;
impl Component for RatingComponent {
    fn name(&self) -> &str {
        "rating"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::number("value").with_default("0"),
            AttrSpec::integer("max").with_default("5").range(1.0, 10.0),
            AttrSpec::boolean("readonly").with_default("true"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let max = input.attrs.get_i64("max", 5).clamp(1, 10);
        let value = input.attrs.get_f64("value", 0.0).clamp(0.0, max as f64);
        let readonly = input.attrs.get_bool("readonly", true);
        let pct = value / max as f64 * 100.0;
        let stars = "★".repeat(max as usize);
        let attrs = if readonly {
            String::new()
        } else {
            format!(
                " role=\"slider\" tabindex=\"0\" aria-valuemin=\"0\" aria-valuemax=\"{}\" aria-valuenow=\"{}\" data-rating",
                max, format_num(value, 1)
            )
        };
        Ok(format!(
            "<span class=\"emd-rating{}\"{} aria-label=\"Оценка {} из {}\"><span class=\"emd-rating__base\">{}</span><span class=\"emd-rating__fill\" style=\"width:{}%\">{}</span></span>",
            if readonly { "" } else { " emd-rating--interactive" },
            attrs,
            format_num(value, 1),
            max,
            escape_html(&stars),
            format_num(pct, 1),
            escape_html(&stars)
        ))
    }
}

pub struct ProgressComponent;
impl Component for ProgressComponent {
    fn name(&self) -> &str {
        "progress"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::number("value").required(),
            AttrSpec::number("max").with_default("100"),
            AttrSpec::text("label"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let max = input.attrs.get_f64("max", 100.0);
        if max <= 0.0 {
            return Err("`<progress>` requires `max` greater than 0".into());
        }
        let value = input.attrs.get_f64("value", 0.0).clamp(0.0, max);
        let pct = value / max * 100.0;
        let label = input.attrs.get_str("label").unwrap_or("Прогресс");
        Ok(format!(
            "<span class=\"emd-progress-wrap\"><span class=\"emd-progress-label\">{}</span><span class=\"emd-progress\" role=\"progressbar\" aria-label=\"{}\" aria-valuemin=\"0\" aria-valuemax=\"{}\" aria-valuenow=\"{}\"><span class=\"emd-progress__bar\" style=\"width:{}%\"></span></span><span class=\"emd-progress-pct\">{}%</span></span>",
            escape_html(label),
            escape_attr(label),
            format_num(max, 1),
            format_num(value, 1),
            format_num(pct, 1),
            format_num(pct, 0)
        ))
    }
}

pub struct CounterComponent;
impl Component for CounterComponent {
    fn name(&self) -> &str {
        "counter"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::number("from").with_default("0"),
            AttrSpec::number("to").required(),
            AttrSpec::integer("duration")
                .with_default("1600")
                .range(0.0, 60000.0),
            AttrSpec::text("prefix"),
            AttrSpec::text("suffix"),
            AttrSpec::integer("decimals")
                .with_default("0")
                .range(0.0, 4.0),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let to = input.attrs.get_f64("to", f64::NAN);
        if !to.is_finite() {
            return Err("`<counter>` requires a numeric `to`".into());
        }
        let from = input.attrs.get_f64("from", 0.0);
        let decimals = input.attrs.get_i64("decimals", 0).clamp(0, 4) as usize;
        let prefix = input.attrs.get_str("prefix").unwrap_or("");
        let suffix = input.attrs.get_str("suffix").unwrap_or("");
        Ok(format!(
            "<span class=\"emd-counter\" data-counter data-from=\"{}\" data-to=\"{}\" data-duration=\"{}\" data-decimals=\"{}\">{}<span class=\"emd-counter__value\">{}</span>{}</span>",
            from,
            to,
            input.attrs.get_i64("duration", 1600).max(0),
            decimals,
            escape_html(prefix),
            escape_html(&format_num(to, decimals)),
            escape_html(suffix)
        ))
    }
}

pub(crate) fn parse_clock(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    if parts.len() > 3 || parts.is_empty() {
        return None;
    }
    let nums: Vec<f64> = parts
        .iter()
        .map(|p| p.trim().replace(',', ".").parse::<f64>())
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    if nums.iter().any(|n| !n.is_finite() || *n < 0.0) {
        return None;
    }
    let total = match nums.len() {
        1 => nums[0],
        2 => nums[0] * 60.0 + nums[1],
        _ => nums[0] * 3600.0 + nums[1] * 60.0 + nums[2],
    };
    Some(total)
}

pub(crate) fn format_clock(total_secs: f64) -> String {
    let total = total_secs.max(0.0) as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let sec = total % 60;
    if h > 0 {
        format!("{}:{:02}:{:02}", h, m, sec)
    } else {
        format!("{}:{:02}", m, sec)
    }
}

pub struct TimerComponent;
impl Component for TimerComponent {
    fn name(&self) -> &str {
        "timer"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::enum_type("mode", &["countdown", "stopwatch"]).with_default("countdown"),
            AttrSpec::integer("seconds")
                .with_default("60")
                .range(0.0, 864000.0),
            AttrSpec::text("label"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let mode = input.attrs.get_str("mode").unwrap_or("countdown");
        let seconds = input.attrs.get_i64("seconds", 60).max(0);
        let label = input.attrs.get_str("label").unwrap_or("");
        let initial = if mode == "stopwatch" {
            "0:00".to_string()
        } else {
            format_clock(seconds as f64)
        };
        Ok(format!(
            "<span class=\"emd-timer\" data-timer data-mode=\"{}\" data-seconds=\"{}\">{}<span class=\"emd-timer__time\">{}</span><button type=\"button\" data-timer-action=\"toggle\">Старт</button><button type=\"button\" data-timer-action=\"reset\">Сброс</button></span>",
            escape_attr(mode),
            seconds,
            if label.is_empty() { String::new() } else { format!("<span class=\"emd-timer__label\">{}</span> ", escape_html(label)) },
            escape_html(&initial)
        ))
    }
}

// ------------------------------------------------------------- structure

pub struct HeroComponent;
impl Component for HeroComponent {
    fn name(&self) -> &str {
        "hero"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("title"),
            AttrSpec::text("subtitle"),
            AttrSpec::url("image"),
            AttrSpec::url("href"),
            AttrSpec::text("button"),
            AttrSpec::enum_type("align", &["left", "center"]).with_default("center"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let image = input.attrs.get_str("image").unwrap_or("").trim();
        if !image.is_empty()
            && (image.contains('"')
                || image.contains('\\')
                || image.contains('(')
                || image.contains(')'))
        {
            return Err(format!("unsafe hero image URL `{}`", image));
        }
        let href = input.attrs.get_str("href").unwrap_or("").trim();
        if !href.is_empty() && !safe_url(href) {
            return Err(format!("unsafe hero href `{}`", href));
        }
        let align = input.attrs.get_str("align").unwrap_or("center");
        let mut out = format!(
            "<section class=\"emd-hero emd-hero--{}\"{}>",
            escape_attr(align),
            if image.is_empty() {
                String::new()
            } else {
                format!(" style=\"--emd-hero-image:url({})\"", escape_attr(image))
            }
        );
        if let Some(title) = input.attrs.get_str("title") {
            if !title.trim().is_empty() {
                out.push_str(&format!(
                    "<h2 class=\"emd-hero__title\">{}</h2>",
                    escape_html(title)
                ));
            }
        }
        if let Some(sub) = input.attrs.get_str("subtitle") {
            if !sub.trim().is_empty() {
                out.push_str(&format!(
                    "<p class=\"emd-hero__subtitle\">{}</p>",
                    escape_html(sub)
                ));
            }
        }
        if !input.html.trim().is_empty() {
            out.push_str(&format!(
                "<div class=\"emd-hero__body\">{}</div>",
                input.html
            ));
        }
        let button = input.attrs.get_str("button").unwrap_or("").trim();
        if !href.is_empty() && !button.is_empty() {
            out.push_str(&format!(
                "<p class=\"emd-hero__action\"><a class=\"emd-hero__button\" href=\"{}\">{}</a></p>",
                escape_attr(href),
                escape_html(button)
            ));
        }
        out.push_str("</section>");
        Ok(out)
    }
}

pub struct SectionComponent;
impl Component for SectionComponent {
    fn name(&self) -> &str {
        "section"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("title").required(),
            AttrSpec::text("id"),
            AttrSpec::integer("level").with_default("2").range(1.0, 6.0),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let title = input.attrs.get_str("title").unwrap_or("").trim();
        let id = input
            .attrs
            .get_str("id")
            .map(|s| s.to_string())
            .unwrap_or_else(|| slugify(title));
        let level = input.attrs.get_i64("level", 2).clamp(1, 6);
        Ok(format!(
            "<section id=\"{}\" class=\"emd-section\"><h{} class=\"emd-section__title\">{}</h{}><div class=\"emd-section__body\">{}</div></section>",
            escape_attr(&id),
            level,
            escape_html(title),
            level,
            input.html
        ))
    }
}

pub struct TocComponent;
impl Component for TocComponent {
    fn name(&self) -> &str {
        "toc"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::integer("from").with_default("1").range(1.0, 6.0),
            AttrSpec::integer("to").with_default("6").range(1.0, 6.0),
            AttrSpec::text("title").with_default("Содержание"),
        ]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let from = input.attrs.get_i64("from", 1).clamp(1, 6);
        let to = input.attrs.get_i64("to", 6).clamp(1, 6);
        let title = input.attrs.get_str("title").unwrap_or("Содержание");
        let mut out = String::from("<nav class=\"emd-toc\" aria-label=\"Содержание\">");
        if !title.is_empty() {
            out.push_str(&format!(
                "<div class=\"emd-toc__title\">{}</div>",
                escape_html(title)
            ));
        }
        let items: Vec<_> = ctx
            .headings()
            .iter()
            .filter(|h| (h.level as i64) >= from && (h.level as i64) <= to)
            .collect();
        if items.is_empty() {
            out.push_str("<p class=\"emd-toc__empty\">Заголовков не найдено.</p>");
        } else {
            out.push_str("<ol class=\"emd-toc__list\">");
            for h in items {
                out.push_str(&format!(
                    "<li class=\"emd-toc__item emd-toc__item--l{}\"><a href=\"#{}\">{}</a></li>",
                    h.level,
                    escape_attr(&h.id),
                    escape_html(&h.text)
                ));
            }
            out.push_str("</ol>");
        }
        out.push_str("</nav>");
        Ok(out)
    }
}

pub struct GridComponent;
impl Component for GridComponent {
    fn name(&self) -> &str {
        "grid"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::integer("cols").with_default("3").range(1.0, 6.0),
            AttrSpec::text("gap").with_default("1rem"),
        ]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let cols = input.attrs.get_i64("cols", 3).clamp(1, 6);
        let gap = input.attrs.get_str("gap").unwrap_or("1rem");
        if !valid_css_length(gap) {
            return Err(format!("invalid grid gap `{}`", gap));
        }
        let children = ctx.split_children(&input.content);
        let cells: Vec<&ChildNode> = children.iter().filter(|c| c.name == "cell").collect();
        let mut out = format!(
            "<div class=\"emd-grid\" style=\"--emd-grid-cols:{};--emd-grid-gap:{}\">",
            cols,
            escape_attr(gap)
        );
        if cells.is_empty() {
            out.push_str(&format!(
                "<div class=\"emd-grid__cell\">{}</div>",
                ctx.render_markdown(&input.content)
            ));
        } else {
            for cell in &cells {
                out.push_str(&ctx.render_child_in(&input.content, cell));
            }
        }
        out.push_str("</div>");
        Ok(out)
    }
}

pub struct CellComponent;
impl Component for CellComponent {
    fn name(&self) -> &str {
        "cell"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::integer("span").with_default("1").range(1.0, 12.0)]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let span = input.attrs.get_i64("span", 1).clamp(1, 12);
        Ok(format!(
            "<div class=\"emd-grid__cell\" style=\"grid-column:span {}\">{}</div>",
            span, input.html
        ))
    }
}

pub struct StepsComponent;
impl Component for StepsComponent {
    fn name(&self) -> &str {
        "steps"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let children = ctx.split_children(&input.content);
        let steps: Vec<&ChildNode> = children.iter().filter(|c| c.name == "step").collect();
        let mut out = String::from("<ol class=\"emd-steps\">");
        if steps.is_empty() {
            out.push_str(&format!("<li>{}</li>", ctx.render_markdown(&input.content)));
        } else {
            for step in &steps {
                out.push_str(&ctx.render_child_in(&input.content, step));
            }
        }
        out.push_str("</ol>");
        Ok(out)
    }
}

pub struct StepComponent;
impl Component for StepComponent {
    fn name(&self) -> &str {
        "step"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("title").required(),
            AttrSpec::enum_type("state", &["todo", "current", "done"]).with_default("todo"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let state = input.attrs.get_str("state").unwrap_or("todo");
        Ok(format!(
            "<li class=\"emd-step emd-step--{}\" data-state=\"{}\"><span class=\"emd-step__marker\" aria-hidden=\"true\">{}</span><div class=\"emd-step__body\"><h4 class=\"emd-step__title\">{}</h4>{}</div></li>",
            escape_attr(state),
            escape_attr(state),
            if state == "done" { "✓" } else { "" },
            escape_html(input.attrs.get_str("title").unwrap_or("")),
            input.html
        ))
    }
}

pub struct TimelineComponent;
impl Component for TimelineComponent {
    fn name(&self) -> &str {
        "timeline"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let children = ctx.split_children(&input.content);
        let events: Vec<&ChildNode> = children.iter().filter(|c| c.name == "event").collect();
        let mut out = String::from("<ol class=\"emd-timeline\">");
        if events.is_empty() {
            out.push_str(&format!("<li>{}</li>", ctx.render_markdown(&input.content)));
        } else {
            for event in &events {
                out.push_str(&ctx.render_child_in(&input.content, event));
            }
        }
        out.push_str("</ol>");
        Ok(out)
    }
}

pub struct EventComponent;
impl Component for EventComponent {
    fn name(&self) -> &str {
        "event"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::text("date"), AttrSpec::text("title").required()]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let date = input.attrs.get_str("date").unwrap_or("").trim();
        Ok(format!(
            "<li class=\"emd-timeline__event\"><span class=\"emd-timeline__dot\" aria-hidden=\"true\"></span><div class=\"emd-timeline__body\">{}{}</div></li>",
            if date.is_empty() {
                String::new()
            } else {
                format!("<time class=\"emd-timeline__date\">{}</time>", escape_html(date))
            },
            format!(
                "<h4 class=\"emd-timeline__title\">{}</h4>{}",
                escape_html(input.attrs.get_str("title").unwrap_or("")),
                input.html
            )
        ))
    }
}

// ------------------------------------------------------------- media/data

pub struct GalleryComponent;
impl Component for GalleryComponent {
    fn name(&self) -> &str {
        "gallery"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::integer("cols").with_default("3").range(1.0, 6.0),
            AttrSpec::boolean("lightbox").with_default("true"),
        ]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let cols = input.attrs.get_i64("cols", 3).clamp(1, 6);
        let lightbox = input.attrs.get_bool("lightbox", true);
        let children = ctx.split_children(&input.content);
        let images: Vec<&ChildNode> = children
            .iter()
            .filter(|c| c.name == "image" || c.name == "figure")
            .collect();
        let mut out = format!(
            "<div class=\"emd-gallery\" style=\"--emd-gallery-cols:{}\">",
            cols
        );
        if images.is_empty() {
            out.push_str(&ctx.render_markdown(&input.content));
        } else {
            for img in &images {
                let rendered = ctx.render_child_in(&input.content, img);
                let src = img.attrs.get_str("src").unwrap_or("").trim();
                if lightbox && !src.is_empty() && safe_url(src) {
                    out.push_str(&format!(
                        "<a class=\"emd-gallery__full\" href=\"{}\" data-lightbox>{}</a>",
                        escape_attr(src),
                        rendered
                    ));
                } else {
                    out.push_str(&rendered);
                }
            }
        }
        out.push_str("</div>");
        Ok(out)
    }
}

pub struct BeforeAfterComponent;
impl Component for BeforeAfterComponent {
    fn name(&self) -> &str {
        "before-after"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::url("before").required(),
            AttrSpec::url("after").required(),
            AttrSpec::text("alt"),
            AttrSpec::text("title"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let before = input.attrs.get_str("before").unwrap_or("").trim();
        let after = input.attrs.get_str("after").unwrap_or("").trim();
        let alt = input.attrs.get_str("alt").unwrap_or("");
        let title = input
            .attrs
            .get_str("title")
            .unwrap_or("Сравнение до и после");
        Ok(format!(
            "<figure class=\"emd-before-after\" data-before-after style=\"--emd-ba-pos:50%\" aria-label=\"{}\"><img class=\"emd-before-after__img emd-before-after__img--after\" src=\"{}\" alt=\"{}\"><img class=\"emd-before-after__img emd-before-after__img--before\" src=\"{}\" alt=\"{}\" aria-hidden=\"true\"><input type=\"range\" min=\"0\" max=\"100\" value=\"50\" class=\"emd-before-after__range\" data-ba-range aria-label=\"Позиция разделителя\"></figure>",
            escape_attr(title),
            escape_attr(after),
            escape_attr(alt),
            escape_attr(before),
            escape_attr(alt)
        ))
    }
}

pub struct QrCodeComponent;
impl Component for QrCodeComponent {
    fn name(&self) -> &str {
        "qrcode"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("value"),
            AttrSpec::integer("size")
                .with_default("160")
                .range(48.0, 1024.0),
            AttrSpec::text("caption"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let value = match input.attrs.get_str("value") {
            Some(v) if !v.trim().is_empty() => v.trim().to_string(),
            _ => input.content.trim().to_string(),
        };
        if value.is_empty() {
            return Err("`<qrcode>` requires a `value` attribute or text content".into());
        }
        let size = input.attrs.get_i64("size", 160).clamp(48, 1024) as u32;
        let code = qrcode::QrCode::new(value.as_bytes())
            .map_err(|e| format!("cannot build QR code: {}", e))?;
        let module_px = ((size as usize) / code.width().max(1)).max(1) as u32;
        let svg = code
            .render::<qrcode::render::svg::Color>()
            .min_dimensions(size, size)
            .module_dimensions(module_px, module_px)
            .quiet_zone(true)
            .build();
        let caption = input.attrs.get_str("caption").unwrap_or("");
        Ok(format!(
            "<figure class=\"emd-qrcode\">{}{}</figure>",
            svg,
            if caption.is_empty() {
                String::new()
            } else {
                format!("<figcaption>{}</figcaption>", escape_html(caption))
            }
        ))
    }
}

pub struct ChartRowComponent;
impl Component for ChartRowComponent {
    fn name(&self) -> &str {
        "row"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("label").required(),
            AttrSpec::number("value").required(),
            AttrSpec::text("color"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, _input: &ComponentInput) -> Result<String, String> {
        Ok(String::new())
    }
}

const CHART_COLORS: [&str; 8] = [
    "#2563eb", "#16a34a", "#f59e0b", "#ef4444", "#8b5cf6", "#06b6d4", "#ec4899", "#84cc16",
];

fn chart_color(raw: &str, idx: usize) -> String {
    let v = raw.trim();
    if v.starts_with('#') && v.len() == 7 && v[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        return v.to_string();
    }
    if !v.is_empty() && v.chars().all(|c| c.is_ascii_alphabetic()) {
        return v.to_ascii_lowercase();
    }
    CHART_COLORS[idx % CHART_COLORS.len()].to_string()
}

pub struct ChartComponent;
impl Component for ChartComponent {
    fn name(&self) -> &str {
        "chart"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::enum_type("type", &["bar", "line", "pie"]).with_default("bar"),
            AttrSpec::text("title"),
            AttrSpec::integer("height")
                .with_default("260")
                .range(120.0, 900.0),
            AttrSpec::integer("width")
                .with_default("560")
                .range(240.0, 1400.0),
        ]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let ty = input.attrs.get_str("type").unwrap_or("bar");
        let width = input.attrs.get_i64("width", 560).clamp(240, 1400) as f64;
        let height = input.attrs.get_i64("height", 260).clamp(120, 900) as f64;
        let row_schema = ChartRowComponent.schema();
        let children = ctx.split_children(&input.content);
        let mut data: Vec<(String, f64, String)> = Vec::new();
        for row in children.iter().filter(|c| c.name == "row") {
            let attrs = child_attrs(ctx, &input.content, row, &row_schema);
            let label = attrs.get_str("label").unwrap_or("").to_string();
            let value = attrs.get_f64("value", f64::NAN);
            if !value.is_finite() || value < 0.0 {
                return Err(format!(
                    "chart row `{}` must have a non-negative numeric value",
                    label
                ));
            }
            let color = chart_color(attrs.get_str("color").unwrap_or(""), data.len());
            data.push((label, value, color));
        }
        if data.is_empty() {
            return Err("`<chart>` needs at least one `<row>`".into());
        }
        let max = data.iter().map(|(_, v, _)| *v).fold(0.0f64, f64::max);
        if max <= 0.0 {
            return Err("`<chart>` values must include at least one positive number".into());
        }

        let title = input.attrs.get_str("title").unwrap_or("");
        let mut svg = format!(
            "<svg class=\"emd-chart__svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\" role=\"img\" aria-label=\"{}\">",
            width as i64,
            height as i64,
            width as i64,
            height as i64,
            escape_attr(if title.is_empty() { "График" } else { title })
        );
        let left = 44.0;
        let right = width - 12.0;
        let top = 16.0;
        let bottom = height - 30.0;
        match ty {
            "line" => {
                let points: Vec<String> = data
                    .iter()
                    .enumerate()
                    .map(|(i, (_, v, _))| {
                        let x = if data.len() == 1 {
                            (left + right) / 2.0
                        } else {
                            left + (right - left) * i as f64 / (data.len() - 1) as f64
                        };
                        let y = bottom - (bottom - top) * v / max;
                        format!("{:.1},{:.1}", x, y)
                    })
                    .collect();
                svg.push_str(&format!(
                    "<polyline fill=\"none\" stroke=\"#2563eb\" stroke-width=\"2\" points=\"{}\"/>",
                    points.join(" ")
                ));
                for (i, (label, v, _)) in data.iter().enumerate() {
                    let x = if data.len() == 1 {
                        (left + right) / 2.0
                    } else {
                        left + (right - left) * i as f64 / (data.len() - 1) as f64
                    };
                    let y = bottom - (bottom - top) * v / max;
                    svg.push_str(&format!(
                        "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4\" fill=\"#2563eb\"/><text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-size=\"11\">{}</text>",
                        x, y, x,
                        height - 10.0,
                        escape_html(&truncate(label, 14))
                    ));
                }
            }
            "pie" => {
                let total: f64 = data.iter().map(|(_, v, _)| *v).sum();
                let cx = width / 2.0;
                let cy = height / 2.0;
                let r = (height.min(width) / 2.0 - 24.0).max(10.0);
                let mut angle = -90.0f64;
                for (label, v, color) in &data {
                    let sweep = v / total * 360.0;
                    let start = angle.to_radians();
                    let end = (angle + sweep).to_radians();
                    let x1 = cx + r * start.cos();
                    let y1 = cy + r * start.sin();
                    let x2 = cx + r * end.cos();
                    let y2 = cy + r * end.sin();
                    let large = if sweep > 180.0 { 1 } else { 0 };
                    if sweep >= 359.999 {
                        svg.push_str(&format!(
                            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"{}\"><title>{}: {}</title></circle>",
                            cx, cy, r, escape_attr(color), escape_html(label), format_num(*v, 1)
                        ));
                    } else {
                        svg.push_str(&format!(
                            "<path d=\"M {:.1} {:.1} L {:.1} {:.1} A {:.1} {:.1} 0 {} 1 {:.1} {:.1} Z\" fill=\"{}\"><title>{}: {}</title></path>",
                            cx, cy, x1, y1, r, r, large, x2, y2,
                            escape_attr(color), escape_html(label), format_num(*v, 1)
                        ));
                    }
                    angle += sweep;
                }
            }
            _ => {
                // bars (default)
                let slot = (right - left) / data.len() as f64;
                for (i, (label, v, color)) in data.iter().enumerate() {
                    let bar_w = (slot * 0.62).max(2.0);
                    let x = left + slot * i as f64 + (slot - bar_w) / 2.0;
                    let h = (bottom - top) * v / max;
                    let y = bottom - h;
                    svg.push_str(&format!(
                        "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"3\" fill=\"{}\"><title>{}: {}</title></rect><text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-size=\"11\">{}</text>",
                        x, y, bar_w, h,
                        escape_attr(color),
                        escape_html(label),
                        format_num(*v, 1),
                        x + bar_w / 2.0,
                        height - 10.0,
                        escape_html(&truncate(label, 14))
                    ));
                }
                svg.push_str(&format!(
                    "<line x1=\"{}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#94a3b8\"/>",
                    left, bottom, right, bottom
                ));
            }
        }
        svg.push_str("</svg>");

        let mut table = String::from(
            "<details class=\"emd-chart__data\"><summary>Таблица данных</summary><table><thead><tr><th>Метка</th><th>Значение</th></tr></thead><tbody>",
        );
        for (label, v, _) in &data {
            table.push_str(&format!(
                "<tr><td>{}</td><td>{}</td></tr>",
                escape_html(label),
                escape_html(&format_num(*v, 2))
            ));
        }
        table.push_str("</tbody></table></details>");

        Ok(format!(
            "<figure class=\"emd-chart\">{}{}{}</figure>",
            if title.is_empty() {
                String::new()
            } else {
                format!(
                    "<figcaption class=\"emd-chart__title\">{}</figcaption>",
                    escape_html(title)
                )
            },
            svg,
            table
        ))
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{}…", cut)
    }
}

pub(crate) fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' if field.is_empty() => in_quotes = true,
                ',' => {
                    row.push(field.trim().to_string());
                    field = String::new();
                }
                '\n' | '\r' => {
                    if c == '\r' {
                        if chars.peek() == Some(&'\n') {
                            chars.next();
                        }
                    }
                    row.push(field.trim().to_string());
                    field = String::new();
                    if row.iter().any(|f| !f.is_empty()) {
                        rows.push(row);
                    }
                    row = Vec::new();
                }
                _ => field.push(c),
            }
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field.trim().to_string());
        if row.iter().any(|f| !f.is_empty()) {
            rows.push(row);
        }
    }
    rows
}

pub struct CsvTableComponent;
impl Component for CsvTableComponent {
    fn name(&self) -> &str {
        "csv-table"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::boolean("search"),
            AttrSpec::boolean("sort"),
            AttrSpec::text("caption"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let rows = parse_csv(input.content.trim());
        if rows.is_empty() {
            return Err("`<csv-table>` needs at least one CSV row".into());
        }
        let cols = rows[0].len();
        let search = input.attrs.get_bool("search", false);
        let sort = input.attrs.get_bool("sort", false);
        let mut out = format!(
            "<div class=\"emd-csv\" data-csv{}>",
            if search {
                " data-csv-search-enabled"
            } else {
                ""
            }
        );
        if search {
            out.push_str("<input type=\"search\" class=\"emd-csv__search\" data-csv-search placeholder=\"Поиск по таблице\" aria-label=\"Поиск по таблице\">");
        }
        out.push_str("<table class=\"emd-csv__table\">");
        if let Some(caption) = input.attrs.get_str("caption") {
            if !caption.is_empty() {
                out.push_str(&format!("<caption>{}</caption>", escape_html(caption)));
            }
        }
        out.push_str("<thead><tr>");
        for h in &rows[0] {
            out.push_str(&format!(
                "<th scope=\"col\"{}>{}</th>",
                if sort {
                    " data-csv-sort tabindex=\"0\""
                } else {
                    ""
                },
                escape_html(h)
            ));
        }
        out.push_str("</tr></thead><tbody>");
        for row in rows.iter().skip(1) {
            out.push_str("<tr>");
            for i in 0..cols {
                out.push_str(&format!(
                    "<td>{}</td>",
                    escape_html(row.get(i).map(|s| s.as_str()).unwrap_or(""))
                ));
            }
            out.push_str("</tr>");
        }
        out.push_str("</tbody></table></div>");
        Ok(out)
    }
}

pub struct MapComponent;
impl Component for MapComponent {
    fn name(&self) -> &str {
        "map"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::number("lat").required().range(-90.0, 90.0),
            AttrSpec::number("lon").required().range(-180.0, 180.0),
            AttrSpec::integer("zoom")
                .with_default("12")
                .range(0.0, 19.0),
            AttrSpec::text("label"),
            AttrSpec::integer("height")
                .with_default("380")
                .range(120.0, 1200.0),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let lat = input.attrs.get_f64("lat", f64::NAN);
        let lon = input.attrs.get_f64("lon", f64::NAN);
        if !lat.is_finite() || !lon.is_finite() {
            return Err("`<map>` requires numeric `lat` and `lon`".into());
        }
        let zoom = input.attrs.get_i64("zoom", 12).clamp(0, 19);
        let delta = 360.0 / (1u64 << zoom.min(30)) as f64;
        let bbox = format!(
            "{:.6},{:.6},{:.6},{:.6}",
            (lon - delta).max(-180.0),
            (lat - delta / 2.0).max(-90.0),
            (lon + delta).min(180.0),
            (lat + delta / 2.0).min(90.0)
        );
        let label = input.attrs.get_str("label").unwrap_or("Карта");
        let height = input.attrs.get_i64("height", 380).clamp(120, 1200);
        Ok(format!(
            "<iframe class=\"emd-map\" title=\"{}\" loading=\"lazy\" style=\"height:{}px\" src=\"https://www.openstreetmap.org/export/embed.html?bbox={}&layer=mapnik&marker={:.6}%2C{:.6}\"></iframe>",
            escape_attr(label),
            height,
            escape_attr(&bbox),
            lat,
            lon
        ))
    }
}

pub struct EmbedComponent;
impl Component for EmbedComponent {
    fn name(&self) -> &str {
        "embed"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::url("url").required(),
            AttrSpec::text("title").with_default("Встроенная страница"),
            AttrSpec::integer("height")
                .with_default("480")
                .range(80.0, 4000.0),
            AttrSpec::text("sandbox")
                .with_default("allow-scripts allow-same-origin allow-popups allow-forms"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let url = input.attrs.get_str("url").unwrap_or("").trim();
        if !(url.starts_with("https://") || url.starts_with("http://")) || !safe_url(url) {
            return Err(format!("`<embed>` url must be http(s), got `{}`", url));
        }
        let sandbox = input.attrs.get_str("sandbox").unwrap_or("").trim();
        Ok(format!(
            "<iframe class=\"emd-embed-frame\" title=\"{}\" loading=\"lazy\" referrerpolicy=\"no-referrer\"{} style=\"height:{}px\" src=\"{}\"></iframe>",
            escape_attr(input.attrs.get_str("title").unwrap_or("Встроенная страница")),
            if sandbox.is_empty() { String::new() } else { format!(" sandbox=\"{}\"", escape_attr(sandbox)) },
            input.attrs.get_i64("height", 480).clamp(80, 4000),
            escape_attr(url)
        ))
    }
}

fn file_icon(ext: &str) -> &'static str {
    match ext {
        "pdf" => "PDF",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" => "IMG",
        "zip" | "rar" | "7z" | "tar" | "gz" => "ZIP",
        "md" | "txt" => "TXT",
        "mp3" | "wav" | "ogg" => "♪",
        "mp4" | "webm" | "mov" => "▶",
        "rs" | "js" | "ts" | "py" | "json" | "toml" | "html" | "css" => "{}",
        _ => "FILE",
    }
}

fn format_bytes(n: u64) -> String {
    if n < 1024 {
        format!("{} B", n)
    } else if n < 1024 * 1024 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else {
        format!("{:.1} MB", n as f64 / (1024.0 * 1024.0))
    }
}

pub struct FileComponent;
impl Component for FileComponent {
    fn name(&self) -> &str {
        "file"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("src").required(),
            AttrSpec::text("name"),
            AttrSpec::text("meta"),
        ]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let src = input.attrs.get_str("src").unwrap_or("").trim();
        if src.is_empty() || !safe_url(src) {
            return Err(format!("unsafe or missing file src `{}`", src));
        }
        let clean = src.split(['?', '#']).next().unwrap_or(src);
        let file_name = clean.rsplit('/').next().unwrap_or(clean);
        let name = input
            .attrs
            .get_str("name")
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(file_name);
        let ext = file_name
            .rsplit('.')
            .next()
            .filter(|e| *e != file_name)
            .unwrap_or("")
            .to_ascii_lowercase();
        let mut meta = input.attrs.get_str("meta").unwrap_or("").trim().to_string();
        let is_local = !src.contains("://") && !src.starts_with('#');
        if is_local {
            if let Some(base) = &ctx.options().base_dir {
                let path = base.join(clean);
                match std::fs::metadata(&path) {
                    Ok(md) => {
                        if meta.is_empty() {
                            meta = format_bytes(md.len());
                        }
                    }
                    Err(_) => {
                        ctx.report_problems(
                            &[crate::types::AttrProblem {
                                level: DiagnosticLevel::Warning,
                                message: format!(
                                    "file `{}` was not found next to the document",
                                    src
                                ),
                                code: "DM401".to_string(),
                            }],
                            1,
                            1,
                        );
                        if meta.is_empty() {
                            meta = "не найден".to_string();
                        }
                    }
                }
            }
        }
        if meta.is_empty() && !ext.is_empty() {
            meta = ext.to_uppercase();
        }
        Ok(format!(
            "<a class=\"emd-file\" href=\"{}\" download><span class=\"emd-file__icon\" aria-hidden=\"true\">{}</span><span class=\"emd-file__text\"><span class=\"emd-file__name\">{}</span>{}</span><span class=\"emd-file__dl\" aria-hidden=\"true\">↓</span></a>",
            escape_attr(src),
            escape_html(file_icon(&ext)),
            escape_html(name),
            if meta.is_empty() {
                String::new()
            } else {
                format!("<span class=\"emd-file__meta\">{}</span>", escape_html(&meta))
            }
        ))
    }
}

pub struct TrackComponent;
impl Component for TrackComponent {
    fn name(&self) -> &str {
        "track"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::url("src").required(),
            AttrSpec::text("title"),
            AttrSpec::text("artist"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, _input: &ComponentInput) -> Result<String, String> {
        Ok(String::new())
    }
}

pub struct PlaylistComponent;
impl Component for PlaylistComponent {
    fn name(&self) -> &str {
        "playlist"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::text("title")]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let track_schema = TrackComponent.schema();
        let children = ctx.split_children(&input.content);
        let tracks: Vec<&ChildNode> = children.iter().filter(|c| c.name == "track").collect();
        if tracks.is_empty() {
            return Err("`<playlist>` needs at least one `<track>`".into());
        }
        let mut parsed: Vec<(String, String, String)> = Vec::new();
        for t in &tracks {
            let attrs = child_attrs(ctx, &input.content, t, &track_schema);
            let src = attrs.get_str("src").unwrap_or("").trim().to_string();
            if !safe_url(&src) {
                return Err(format!("unsafe playlist track src `{}`", src));
            }
            let title = attrs
                .get_str("title")
                .map(|s| s.to_string())
                .unwrap_or_else(|| t.content.trim().to_string());
            parsed.push((
                src,
                title,
                attrs.get_str("artist").unwrap_or("").to_string(),
            ));
        }
        let title = input.attrs.get_str("title").unwrap_or("");
        let mut out = String::from("<div class=\"emd-playlist\">");
        if !title.is_empty() {
            out.push_str(&format!(
                "<div class=\"emd-playlist__title\">{}</div>",
                escape_html(title)
            ));
        }
        out.push_str(&format!(
            "<audio class=\"emd-playlist__audio\" controls preload=\"metadata\" src=\"{}\"></audio><ol class=\"emd-playlist__list\">",
            escape_attr(&parsed[0].0)
        ));
        for (i, (src, t, artist)) in parsed.iter().enumerate() {
            out.push_str(&format!(
                "<li><button type=\"button\" data-playlist-track data-src=\"{}\" data-index=\"{}\"><span class=\"emd-playlist__no\">{}</span><span>{}{}</span></button></li>",
                escape_attr(src),
                i,
                i + 1,
                escape_html(t),
                if artist.is_empty() {
                    String::new()
                } else {
                    format!(" — {}", escape_html(artist))
                }
            ));
        }
        out.push_str("</ol></div>");
        Ok(out)
    }
}

pub struct ChapterComponent;
impl Component for ChapterComponent {
    fn name(&self) -> &str {
        "chapter"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("time").required(),
            AttrSpec::text("title").required(),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, _input: &ComponentInput) -> Result<String, String> {
        Ok(String::new())
    }
}

pub struct VideoChaptersComponent;
impl Component for VideoChaptersComponent {
    fn name(&self) -> &str {
        "video-chapters"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::url("src").required(),
            AttrSpec::url("poster"),
            AttrSpec::text("title"),
        ]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let src = input.attrs.get_str("src").unwrap_or("").trim();
        if !safe_url(src) {
            return Err(format!("unsafe or missing video src `{}`", src));
        }
        let chapter_schema = ChapterComponent.schema();
        let children = ctx.split_children(&input.content);
        let mut chapters: Vec<(f64, String)> = Vec::new();
        for ch in children.iter().filter(|c| c.name == "chapter") {
            let attrs = child_attrs(ctx, &input.content, ch, &chapter_schema);
            let time_raw = attrs.get_str("time").unwrap_or("").trim();
            let secs = parse_clock(time_raw)
                .ok_or_else(|| format!("invalid chapter time `{}`", time_raw))?;
            chapters.push((secs, attrs.get_str("title").unwrap_or("").to_string()));
        }
        let poster = input.attrs.get_str("poster").unwrap_or("").trim();
        let mut out = format!(
            "<figure class=\"emd-video-chapters\"><video controls preload=\"metadata\" src=\"{}\"{}></video>",
            escape_attr(src),
            if poster.is_empty() { String::new() } else { format!(" poster=\"{}\"", escape_attr(poster)) }
        );
        if !chapters.is_empty() {
            out.push_str("<nav class=\"emd-video-chapters__list\" aria-label=\"Главы видео\">");
            for (secs, title) in &chapters {
                out.push_str(&format!(
                    "<button type=\"button\" data-seek=\"{}\" data-seek-seconds=\"{}\"><span class=\"emd-chapter__time\">{}</span> {}</button>",
                    format_num(*secs, 1),
                    format_num(*secs, 1),
                    escape_html(&format_clock(*secs)),
                    escape_html(title)
                ));
            }
            out.push_str("</nav>");
        }
        out.push_str("</figure>");
        Ok(out)
    }
}

macro_rules! reg {
    ($r:expr, $name:expr, $comp:expr) => {
        $r.register($name, Arc::new($comp))
            .expect("built-in component registration failed")
    };
    ($r:expr, $name:expr, $comp:expr, override) => {
        $r.register_override($name, Arc::new($comp))
            .expect("built-in component registration failed")
    };
}

pub fn register_all(r: &mut Registry) {
    reg!(r, "abbr", AbbrComponent);
    reg!(r, "ruby", RubyComponent);
    reg!(r, "date", DateComponent);
    reg!(r, "user", UserComponent);
    reg!(r, "tooltip", TooltipComponent);
    reg!(r, "blur", BlurComponent);
    reg!(r, "copy", CopyComponent);
    reg!(r, "shortcut", ShortcutComponent);
    reg!(r, "color", ColorComponent);
    reg!(r, "unit", UnitComponent);
    reg!(r, "rating", RatingComponent);
    reg!(r, "progress", ProgressComponent, override);
    reg!(r, "counter", CounterComponent);
    reg!(r, "timer", TimerComponent);
    reg!(r, "hero", HeroComponent);
    reg!(r, "section", SectionComponent, override);
    reg!(r, "toc", TocComponent);
    reg!(r, "grid", GridComponent);
    reg!(r, "cell", CellComponent);
    reg!(r, "steps", StepsComponent);
    reg!(r, "step", StepComponent);
    reg!(r, "timeline", TimelineComponent);
    reg!(r, "event", EventComponent);
    reg!(r, "gallery", GalleryComponent);
    reg!(r, "before-after", BeforeAfterComponent);
    reg!(r, "qrcode", QrCodeComponent);
    reg!(r, "chart", ChartComponent);
    reg!(r, "row", ChartRowComponent);
    reg!(r, "csv-table", CsvTableComponent);
    reg!(r, "map", MapComponent);
    reg!(r, "embed", EmbedComponent, override);
    reg!(r, "file", FileComponent);
    reg!(r, "playlist", PlaylistComponent);
    reg!(r, "track", TrackComponent, override);
    reg!(r, "video-chapters", VideoChaptersComponent);
    reg!(r, "chapter", ChapterComponent);

    crate::builtins_extra2::register_all(r);
}

// Keep HashMap import used by future helpers in this module.
#[allow(dead_code)]
fn _unused(_m: &HashMap<String, String>) {}
