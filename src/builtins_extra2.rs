//! Second wave of built-in components (part 2: learning, docs, utilities).

use std::sync::Arc;

use crate::builtins_extra::{child_attrs, safe_url};
use crate::parser::ChildNode;
use crate::registry::Registry;
use crate::renderer::{escape_attr, escape_html, strip_paragraph, RenderCtx};
use crate::types::{AttrSpec, Attributes, Component, ComponentInput, ContentMode};

fn plain_text_of(child: &ChildNode) -> String {
    child.content.trim().to_string()
}

fn strip_children(raw: &str, children: &[ChildNode], names: &[&str]) -> String {
    let mut targets: Vec<&ChildNode> = children
        .iter()
        .filter(|c| names.contains(&c.name.as_str()))
        .collect();
    targets.sort_by_key(|c| c.tag_start);
    let mut out = String::new();
    let mut last = 0usize;
    for child in targets {
        out.push_str(&raw[last..child.tag_start]);
        last = child.end;
    }
    out.push_str(&raw[last..]);
    out
}

fn format_amount(v: f64) -> String {
    let mut s = format!("{:.2}", v);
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

fn parse_amount(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    // Mixed fraction "1 1/2".
    let parts: Vec<&str> = t.split_whitespace().collect();
    if parts.len() == 2 {
        let whole: f64 = parts[0].replace(',', ".").parse().ok()?;
        let frac = parse_amount(parts[1])?;
        return Some(if whole < 0.0 {
            whole - frac
        } else {
            whole + frac
        });
    }
    if let Some((a, b)) = t.split_once('/') {
        let num: f64 = a.trim().replace(',', ".").parse().ok()?;
        let den: f64 = b.trim().replace(',', ".").parse().ok()?;
        if den == 0.0 {
            return None;
        }
        return Some(num / den);
    }
    t.replace(',', ".").parse::<f64>().ok()
}

// ------------------------------------------------------------------ quiz

pub struct OptionComponent;
impl Component for OptionComponent {
    fn name(&self) -> &str {
        "option"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Plain
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("value"),
            AttrSpec::text("text"),
            AttrSpec::integer("votes")
                .with_default("0")
                .range(0.0, 1_000_000_000.0),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!(
            "<span class=\"emd-option\">{}</span>",
            input.html.trim()
        ))
    }
}

pub struct QuestionComponent;
impl Component for QuestionComponent {
    fn name(&self) -> &str {
        "question"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("text"),
            AttrSpec::enum_type("type", &["single", "multiple"]).with_default("single"),
            AttrSpec::text("answer").required(),
            AttrSpec::text("explain"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, _input: &ComponentInput) -> Result<String, String> {
        Ok(String::new())
    }
}

pub struct QuizComponent;
impl Component for QuizComponent {
    fn name(&self) -> &str {
        "quiz"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("title"),
            AttrSpec::text("check_label").with_default("Проверить"),
        ]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let group = ctx.next_id("emd-quiz");
        let question_schema = QuestionComponent.schema();
        let option_schema = OptionComponent.schema();
        let children = ctx.split_children(&input.content);
        let questions: Vec<&ChildNode> = children.iter().filter(|c| c.name == "question").collect();
        if questions.is_empty() {
            return Err("`<quiz>` needs at least one `<question>`".into());
        }
        let mut out = String::from("<form class=\"emd-quiz\" data-quiz onsubmit=\"return false\">");
        if let Some(title) = input.attrs.get_str("title") {
            if !title.trim().is_empty() {
                out.push_str(&format!(
                    "<div class=\"emd-quiz__title\">{}</div>",
                    escape_html(title)
                ));
            }
        }
        for (qi, q) in questions.iter().enumerate() {
            let qattrs = child_attrs(ctx, &input.content, q, &question_schema);
            let qchildren = ctx.split_children(&q.content);
            let question_text = match qattrs.get_str("text") {
                Some(t) if !t.trim().is_empty() => escape_html(t),
                _ => strip_paragraph(&ctx.render_markdown(&strip_children(
                    &q.content,
                    &qchildren,
                    &["option"],
                )))
                .to_string(),
            };
            let qtype = qattrs.get_str("type").unwrap_or("single");
            let answer_raw = qattrs.get_str("answer").unwrap_or("");
            let answers: Vec<String> = answer_raw
                .split('|')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            out.push_str(&format!(
                "<fieldset class=\"emd-quiz__question\" data-answer=\"{}\"><legend>{}</legend>",
                escape_attr(&answers.join("|")),
                question_text
            ));
            let options: Vec<&ChildNode> =
                qchildren.iter().filter(|c| c.name == "option").collect();
            for (oi, opt) in options.iter().enumerate() {
                let oattrs = child_attrs(ctx, &q.content, opt, &option_schema);
                let value = match oattrs.get_str("value") {
                    Some(v) if !v.trim().is_empty() => v.trim().to_string(),
                    _ => plain_text_of(opt),
                };
                let label = match oattrs.get_str("text") {
                    Some(t) if !t.trim().is_empty() => escape_html(t),
                    _ => escape_html(&plain_text_of(opt)),
                };
                out.push_str(&format!(
                    "<label class=\"emd-quiz__option\"><input type=\"{}\" name=\"{}-q{}\" value=\"{}\"> <span>{}</span></label>",
                    if qtype == "multiple" { "checkbox" } else { "radio" },
                    escape_attr(&group),
                    qi,
                    escape_attr(&value),
                    label
                ));
                let _ = oi;
            }
            if let Some(explain) = qattrs.get_str("explain") {
                if !explain.trim().is_empty() {
                    out.push_str(&format!(
                        "<p class=\"emd-quiz__explain\" hidden>{}</p>",
                        escape_html(explain)
                    ));
                }
            }
            out.push_str("</fieldset>");
        }
        out.push_str(&format!(
            "<button type=\"button\" data-quiz-check>{}</button><span class=\"emd-quiz__score\" aria-live=\"polite\"></span></form>",
            escape_html(input.attrs.get_str("check_label").unwrap_or("Проверить"))
        ));
        Ok(out)
    }
}

pub struct FlashcardComponent;
impl Component for FlashcardComponent {
    fn name(&self) -> &str {
        "flashcard"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("front").required(),
            AttrSpec::text("back").required(),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!(
            "<button type=\"button\" class=\"emd-flashcard\" data-flashcard aria-pressed=\"false\" aria-label=\"Перевернуть карточку\"><span class=\"emd-flashcard__inner\"><span class=\"emd-flashcard__face emd-flashcard__front\">{}</span><span class=\"emd-flashcard__face emd-flashcard__back\">{}</span></span></button>",
            escape_html(input.attrs.get_str("front").unwrap_or("")),
            escape_html(input.attrs.get_str("back").unwrap_or(""))
        ))
    }
}

pub struct BlankComponent;
impl Component for BlankComponent {
    fn name(&self) -> &str {
        "blank"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::text("answer").required(), AttrSpec::text("size")]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let answer = input.attrs.get_str("answer").unwrap_or("").trim();
        let first = answer.split('|').next().unwrap_or("").trim();
        let width = input
            .attrs
            .get_str("size")
            .and_then(|s| s.trim().parse::<usize>().ok())
            .unwrap_or_else(|| first.chars().count().clamp(4, 40));
        Ok(format!(
            "<input type=\"text\" class=\"emd-blank\" data-answers=\"{}\" style=\"width:{}ch\" placeholder=\"…\" aria-label=\"Пропуск\">",
            escape_attr(answer),
            width
        ))
    }
}

pub struct FillBlankComponent;
impl Component for FillBlankComponent {
    fn name(&self) -> &str {
        "fill-blank"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::text("check_label").with_default("Проверить")]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!(
            "<span class=\"emd-fillblank\" data-fillblank>{} <button type=\"button\" data-fill-check>{}</button><span class=\"emd-fillblank__score\" aria-live=\"polite\"></span></span>",
            strip_paragraph(&input.html),
            escape_html(input.attrs.get_str("check_label").unwrap_or("Проверить"))
        ))
    }
}

pub struct ItemComponent;
impl Component for ItemComponent {
    fn name(&self) -> &str {
        "list-item"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::boolean("done")]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!("<li class=\"emd-item\">{}</li>", input.html))
    }
}

pub struct ChecklistComponent;
impl Component for ChecklistComponent {
    fn name(&self) -> &str {
        "checklist"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::text("title")]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let item_schema = vec![AttrSpec::boolean("done")];
        let children = ctx.split_children(&input.content);
        let items: Vec<&ChildNode> = children.iter().filter(|c| c.name == "item").collect();
        let mut out = String::from("<div class=\"emd-checklist\" data-checklist>");
        if let Some(title) = input.attrs.get_str("title") {
            if !title.trim().is_empty() {
                out.push_str(&format!(
                    "<div class=\"emd-checklist__title\">{}</div>",
                    escape_html(title)
                ));
            }
        }
        let (done_count, total) = if items.is_empty() {
            (0usize, 0usize)
        } else {
            let mut done = 0usize;
            for item in &items {
                let attrs = child_attrs(ctx, &input.content, item, &item_schema);
                if attrs.get_bool("done", false) {
                    done += 1;
                }
            }
            (done, items.len())
        };
        let pct = if total == 0 {
            0
        } else {
            done_count * 100 / total
        };
        out.push_str(&format!(
            "<div class=\"emd-checklist__progress\" role=\"progressbar\" aria-valuemin=\"0\" aria-valuemax=\"100\" aria-valuenow=\"{}\"><span style=\"width:{}%\"></span></div><div class=\"emd-checklist__count\" aria-live=\"polite\">{} из {} готово</div>",
            pct, pct, done_count, total
        ));
        out.push_str("<ul class=\"emd-checklist__list\">");
        if items.is_empty() {
            out.push_str(&format!("<li>{}</li>", ctx.render_markdown(&input.content)));
        } else {
            for item in &items {
                let attrs = child_attrs(ctx, &input.content, item, &item_schema);
                let checked = if attrs.get_bool("done", false) {
                    " checked"
                } else {
                    ""
                };
                out.push_str(&format!(
                    "<li><label><input type=\"checkbox\" data-checklist-item{}> <span>{}</span></label></li>",
                    checked,
                    strip_paragraph(&ctx.render_markdown(&item.content))
                ));
            }
        }
        out.push_str("</ul></div>");
        Ok(out)
    }
}

pub struct PollComponent;
impl Component for PollComponent {
    fn name(&self) -> &str {
        "poll"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("id"),
            AttrSpec::text("title"),
            AttrSpec::boolean("multiple"),
        ]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let id = input
            .attrs
            .get_str("id")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| ctx.next_id("emd-poll"));
        let multiple = input.attrs.get_bool("multiple", false);
        let option_schema = OptionComponent.schema();
        let children = ctx.split_children(&input.content);
        let options: Vec<&ChildNode> = children.iter().filter(|c| c.name == "option").collect();
        if options.is_empty() {
            return Err("`<poll>` needs at least one `<option>`".into());
        }
        let mut parsed: Vec<(String, i64)> = Vec::new();
        let mut total: i64 = 0;
        for opt in &options {
            let attrs = child_attrs(ctx, &input.content, opt, &option_schema);
            let label = attrs
                .get_str("text")
                .map(|s| s.to_string())
                .unwrap_or_else(|| plain_text_of(opt));
            let votes = attrs.get_i64("votes", 0).max(0);
            total += votes;
            parsed.push((label, votes));
        }
        let mut out = format!(
            "<div class=\"emd-poll\" data-poll data-poll-id=\"{}\">",
            escape_attr(&id)
        );
        if let Some(title) = input.attrs.get_str("title") {
            if !title.trim().is_empty() {
                out.push_str(&format!(
                    "<div class=\"emd-poll__title\">{}</div>",
                    escape_html(title)
                ));
            }
        }
        out.push_str("<div class=\"emd-poll__options\">");
        for (idx, (label, votes)) in parsed.iter().enumerate() {
            out.push_str(&format!(
                "<label class=\"emd-poll__option\"><input type=\"{}\" name=\"{}-{}\" value=\"{}\" data-votes=\"{}\"> <span>{}</span></label>",
                if multiple { "checkbox" } else { "radio" },
                escape_attr(&id),
                if multiple { "multi" } else { "single" },
                idx,
                votes,
                escape_html(label)
            ));
        }
        out.push_str("</div><button type=\"button\" data-poll-vote>Голосовать</button><div class=\"emd-poll__results\" hidden>");
        for (label, votes) in &parsed {
            let pct = if total == 0 {
                0
            } else {
                (*votes as f64 / total as f64 * 100.0).round() as i64
            };
            out.push_str(&format!(
                "<div class=\"emd-poll__row\"><span class=\"emd-poll__row-label\">{}</span><span class=\"emd-poll__bar\"><span style=\"width:{}%\"></span></span><span class=\"emd-poll__row-count\">{} ({}%)</span></div>",
                escape_html(label), pct, votes, pct
            ));
        }
        out.push_str("</div><div class=\"emd-poll__status\" aria-live=\"polite\"></div></div>");
        Ok(out)
    }
}

pub struct DialogComponent;
impl Component for DialogComponent {
    fn name(&self) -> &str {
        "dialog"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("title").required(),
            AttrSpec::text("button").with_default("Открыть"),
        ]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let id = ctx.next_id("emd-dialog");
        Ok(format!(
            "<button type=\"button\" class=\"emd-dialog__open\" data-dialog-target=\"{}\">{}</button><dialog class=\"emd-dialog\" id=\"{}\"><div class=\"emd-dialog__head\"><h3>{}</h3><form method=\"dialog\"><button type=\"submit\" aria-label=\"Закрыть\">✕</button></form></div><div class=\"emd-dialog__body\">{}</div></dialog>",
            escape_attr(&id),
            escape_html(input.attrs.get_str("button").unwrap_or("Открыть")),
            escape_attr(&id),
            escape_html(input.attrs.get_str("title").unwrap_or("")),
            input.html
        ))
    }
}

// ------------------------------------------------------------------- docs

pub struct ApiComponent;
impl Component for ApiComponent {
    fn name(&self) -> &str {
        "api"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::enum_type(
                "method",
                &["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"],
            )
            .with_default("GET"),
            AttrSpec::text("path").required(),
            AttrSpec::text("status"),
            AttrSpec::text("auth"),
            AttrSpec::text("title"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let method = input.attrs.get_str("method").unwrap_or("GET");
        let mut out = format!(
            "<div class=\"emd-api emd-api--{}\"><div class=\"emd-api__head\"><span class=\"emd-api__method\">{}</span><code class=\"emd-api__path\">{}</code><button type=\"button\" class=\"emd-copy-inline emd-api__copy\" data-copy-value=\"{}\" aria-label=\"Копировать путь\">⧉</button>",
            escape_attr(&method.to_ascii_lowercase()),
            escape_html(method),
            escape_html(input.attrs.get_str("path").unwrap_or("")),
            escape_attr(input.attrs.get_str("path").unwrap_or(""))
        );
        if let Some(status) = input.attrs.get_str("status") {
            if !status.trim().is_empty() {
                out.push_str(&format!(
                    "<span class=\"emd-api__chip\">{}</span>",
                    escape_html(status)
                ));
            }
        }
        if let Some(auth) = input.attrs.get_str("auth") {
            if !auth.trim().is_empty() {
                out.push_str(&format!(
                    "<span class=\"emd-api__chip\">{}</span>",
                    escape_html(auth)
                ));
            }
        }
        out.push_str("</div>");
        if let Some(title) = input.attrs.get_str("title") {
            if !title.trim().is_empty() {
                out.push_str(&format!(
                    "<h4 class=\"emd-api__title\">{}</h4>",
                    escape_html(title)
                ));
            }
        }
        if !input.html.trim().is_empty() {
            out.push_str(&format!(
                "<div class=\"emd-api__body\">{}</div>",
                input.html
            ));
        }
        out.push_str("</div>");
        Ok(out)
    }
}

pub struct DiffComponent;
impl Component for DiffComponent {
    fn name(&self) -> &str {
        "diff"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("lang").with_default("text"),
            AttrSpec::text("title"),
            AttrSpec::enum_type("view", &["unified", "split"]).with_default("unified"),
            AttrSpec::boolean("copy"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let view = input.attrs.get_str("view").unwrap_or("unified");
        let mut rows: Vec<(char, String)> = Vec::new();
        for line in input.content.trim_end_matches('\n').lines() {
            let (kind, text) = if let Some(rest) = line.strip_prefix('+') {
                ('+', rest.to_string())
            } else if let Some(rest) = line.strip_prefix('-') {
                ('-', rest.to_string())
            } else if let Some(rest) = line.strip_prefix(' ') {
                (' ', rest.to_string())
            } else {
                (' ', line.to_string())
            };
            rows.push((kind, text));
        }
        if rows.is_empty() {
            return Err("`<diff>` needs at least one line".into());
        }
        let mut out = String::from("<figure class=\"emd-diff\">");
        if let Some(title) = input.attrs.get_str("title") {
            if !title.trim().is_empty() {
                out.push_str(&format!("<figcaption>{}</figcaption>", escape_html(title)));
            }
        }
        if input.attrs.get_bool("copy", false) {
            out.push_str(&format!(
                "<button type=\"button\" class=\"emd-copy-inline\" data-copy-value=\"{}\"><span data-copy-label>Копировать</span></button>",
                escape_attr(input.content.trim())
            ));
        }
        if view == "split" {
            let old_lines: Vec<String> = rows
                .iter()
                .filter(|(k, _)| *k != '+')
                .map(|(k, t)| format!("{} {}", k, t))
                .collect();
            let new_lines: Vec<String> = rows
                .iter()
                .filter(|(k, _)| *k != '-')
                .map(|(k, t)| format!("{} {}", k, t))
                .collect();
            out.push_str(&format!(
                "<div class=\"emd-diff__split\"><pre class=\"emd-diff__col emd-diff__col--old\">{}</pre><pre class=\"emd-diff__col emd-diff__col--new\">{}</pre></div>",
                escape_html(&old_lines.join("\n")),
                escape_html(&new_lines.join("\n"))
            ));
        } else {
            let mut old_no = 0usize;
            let mut new_no = 0usize;
            out.push_str("<table class=\"emd-diff__table\"><tbody>");
            for (kind, text) in &rows {
                let (o, n) = match kind {
                    '-' => {
                        old_no += 1;
                        (old_no.to_string(), String::new())
                    }
                    '+' => {
                        new_no += 1;
                        (String::new(), new_no.to_string())
                    }
                    _ => {
                        old_no += 1;
                        new_no += 1;
                        (old_no.to_string(), new_no.to_string())
                    }
                };
                out.push_str(&format!(
                    "<tr class=\"emd-diff__line--{}\"><td class=\"emd-diff__no\">{}</td><td class=\"emd-diff__no\">{}</td><td class=\"emd-diff__sign\">{}</td><td class=\"emd-diff__text\">{}</td></tr>",
                    match kind {
                        '+' => "add",
                        '-' => "del",
                        _ => "ctx",
                    },
                    o,
                    n,
                    kind,
                    escape_html(text)
                ));
            }
            out.push_str("</tbody></table>");
        }
        out.push_str("</figure>");
        Ok(out)
    }
}

fn render_json_tree(value: &serde_json::Value, depth: usize) -> String {
    match value {
        serde_json::Value::Object(map) => {
            if map.is_empty() {
                return "<code>{}</code>".to_string();
            }
            let mut out = format!(
                "<details{}><summary>{{}} · {} полей</summary><ul>",
                if depth < 2 { " open" } else { "" },
                map.len()
            );
            for (k, v) in map {
                out.push_str(&format!(
                    "<li><code>{}</code>: {}</li>",
                    escape_html(k),
                    render_json_tree(v, depth + 1)
                ));
            }
            out.push_str("</ul></details>");
            out
        }
        serde_json::Value::Array(items) => {
            if items.is_empty() {
                return "<code>[]</code>".to_string();
            }
            let mut out = format!(
                "<details{}><summary>[ ] · {} элементов</summary><ol>",
                if depth < 2 { " open" } else { "" },
                items.len()
            );
            for item in items {
                out.push_str(&format!("<li>{}</li>", render_json_tree(item, depth + 1)));
            }
            out.push_str("</ol></details>");
            out
        }
        serde_json::Value::String(s) => format!("<code>\"{}\"</code>", escape_html(s)),
        serde_json::Value::Number(n) => format!("<code>{}</code>", escape_html(&n.to_string())),
        serde_json::Value::Bool(b) => format!("<code>{}</code>", b),
        serde_json::Value::Null => "<code>null</code>".to_string(),
    }
}

pub struct JsonComponent;
impl Component for JsonComponent {
    fn name(&self) -> &str {
        "json"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("title"),
            AttrSpec::boolean("copy").with_default("true"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let text = input.content.trim();
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("invalid JSON: {}", e))?;
        let pretty = serde_json::to_string_pretty(&value).unwrap_or_else(|_| text.to_string());
        let mut out = String::from("<div class=\"emd-json\">");
        if let Some(title) = input.attrs.get_str("title") {
            if !title.trim().is_empty() {
                out.push_str(&format!(
                    "<div class=\"emd-json__title\">{}</div>",
                    escape_html(title)
                ));
            }
        }
        if input.attrs.get_bool("copy", true) {
            out.push_str(&format!(
                "<button type=\"button\" class=\"emd-copy-inline\" data-copy-value=\"{}\"><span data-copy-label>Копировать JSON</span></button>",
                escape_attr(&pretty)
            ));
        }
        out.push_str(&render_json_tree(&value, 0));
        out.push_str("</div>");
        Ok(out)
    }
}

#[derive(Debug, Clone)]
struct TreeItem {
    depth: usize,
    name: String,
    is_dir: bool,
}

fn render_tree_items(items: &[TreeItem], start: usize, depth: usize) -> String {
    let mut out = String::from("<ul>");
    let mut i = start;
    while i < items.len() {
        let item = &items[i];
        if item.depth < depth {
            break;
        }
        if item.depth > depth {
            break;
        }
        let is_dir = item.is_dir || items.get(i + 1).map(|n| n.depth > depth).unwrap_or(false);
        out.push_str(&format!(
            "<li class=\"{}\"><span>{}</span>",
            if is_dir {
                "emd-filetree__dir"
            } else {
                "emd-filetree__file"
            },
            escape_html(&item.name)
        ));
        i += 1;
        if i < items.len() && items[i].depth > depth {
            let (nested, next) = render_tree_items_counted(items, i, items[i].depth);
            out.push_str(&nested);
            i = next;
        }
        out.push_str("</li>");
    }
    out.push_str("</ul>");
    out
}

fn render_tree_items_counted(items: &[TreeItem], start: usize, depth: usize) -> (String, usize) {
    // Render one level and report how many items were consumed.
    let mut out = String::from("<ul>");
    let mut i = start;
    while i < items.len() && items[i].depth >= depth {
        let item = &items[i];
        if item.depth > depth {
            break;
        }
        let is_dir = item.is_dir || items.get(i + 1).map(|n| n.depth > depth).unwrap_or(false);
        out.push_str(&format!(
            "<li class=\"{}\"><span>{}</span>",
            if is_dir {
                "emd-filetree__dir"
            } else {
                "emd-filetree__file"
            },
            escape_html(&item.name)
        ));
        i += 1;
        if i < items.len() && items[i].depth > depth {
            let (nested, next) = render_tree_items_counted(items, i, items[i].depth);
            out.push_str(&nested);
            i = next;
        }
        out.push_str("</li>");
    }
    out.push_str("</ul>");
    (out, i)
}

pub struct FileTreeComponent;
impl Component for FileTreeComponent {
    fn name(&self) -> &str {
        "file-tree"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("root"),
            AttrSpec::boolean("copy").with_default("true"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let mut items: Vec<TreeItem> = Vec::new();
        for line in input.content.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let mut indent = 0usize;
            for c in line.chars() {
                match c {
                    ' ' => indent += 1,
                    '\t' => indent += 2,
                    _ => break,
                }
            }
            let name_raw = line.trim();
            let is_dir = name_raw.ends_with('/');
            items.push(TreeItem {
                depth: indent,
                name: name_raw.trim_end_matches('/').to_string(),
                is_dir,
            });
        }
        if items.is_empty() {
            return Err("`<file-tree>` needs at least one line".into());
        }
        let min_depth = items.iter().map(|i| i.depth).min().unwrap_or(0);
        for item in &mut items {
            item.depth -= min_depth;
        }
        let mut out = String::from("<div class=\"emd-filetree\">");
        if let Some(root) = input.attrs.get_str("root") {
            if !root.trim().is_empty() {
                out.push_str(&format!(
                    "<div class=\"emd-filetree__root\">{}</div>",
                    escape_html(root.trim().trim_end_matches('/'))
                ));
            }
        }
        if input.attrs.get_bool("copy", true) {
            out.push_str(&format!(
                "<button type=\"button\" class=\"emd-copy-inline\" data-copy-value=\"{}\"><span data-copy-label>Копировать пути</span></button>",
                escape_attr(input.content.trim())
            ));
        }
        out.push_str(&render_tree_items(&items, 0, 0));
        out.push_str("</div>");
        Ok(out)
    }
}

// -------------------------------------------------------------- utilities

pub struct CommitComponent;
impl Component for CommitComponent {
    fn name(&self) -> &str {
        "commit"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("hash").required(),
            AttrSpec::text("message").required(),
            AttrSpec::text("author"),
            AttrSpec::text("date"),
            AttrSpec::url("url"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let hash = input.attrs.get_str("hash").unwrap_or("").trim();
        let meta: Vec<&str> = ["author", "date"]
            .iter()
            .filter_map(|a| input.attrs.get_str(a))
            .filter(|s| !s.trim().is_empty())
            .collect();
        let url = input.attrs.get_str("url").unwrap_or("").trim();
        let hash_html = if url.is_empty() || !safe_url(url) {
            format!("<code>{}</code>", escape_html(hash))
        } else {
            format!(
                "<a href=\"{}\"><code>{}</code></a>",
                escape_attr(url),
                escape_html(hash)
            )
        };
        Ok(format!(
            "<span class=\"emd-commit\">{} <span class=\"emd-commit__msg\">{}</span>{}</span>",
            hash_html,
            escape_html(input.attrs.get_str("message").unwrap_or("")),
            if meta.is_empty() {
                String::new()
            } else {
                format!(
                    " <span class=\"emd-commit__meta\">{}</span>",
                    escape_html(&meta.join(" · "))
                )
            }
        ))
    }
}

pub struct CmdComponent;
impl Component for CmdComponent {
    fn name(&self) -> &str {
        "cmd"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Plain
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!(
            "<div class=\"emd-terminal__cmd\"><span aria-hidden=\"true\">$</span> <code>{}</code></div>",
            input.html.trim()
        ))
    }
}

pub struct OutComponent;
impl Component for OutComponent {
    fn name(&self) -> &str {
        "out"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Plain
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!(
            "<div class=\"emd-terminal__out\">{}</div>",
            input.html.trim()
        ))
    }
}

pub struct TerminalComponent;
impl Component for TerminalComponent {
    fn name(&self) -> &str {
        "terminal"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::text("title").with_default("Терминал")]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let children = ctx.split_children(&input.content);
        let mut out = format!(
            "<div class=\"emd-terminal\"><div class=\"emd-terminal__head\"><span>{}</span><button type=\"button\" class=\"emd-copy-inline\" data-copy-value=\"{}\"><span data-copy-label>Копировать</span></button></div><div class=\"emd-terminal__body\">",
            escape_html(input.attrs.get_str("title").unwrap_or("Терминал")),
            escape_attr(input.content.trim())
        );
        if children.is_empty() {
            for line in input.content.trim().lines() {
                if let Some(cmd) = line.trim_start().strip_prefix('$') {
                    out.push_str(&format!(
                        "<div class=\"emd-terminal__cmd\"><span aria-hidden=\"true\">$</span> <code>{}</code></div>",
                        escape_html(cmd.trim())
                    ));
                } else {
                    out.push_str(&format!(
                        "<div class=\"emd-terminal__out\">{}</div>",
                        escape_html(line)
                    ));
                }
            }
        } else {
            for child in &children {
                out.push_str(&ctx.render_child_in(&input.content, child));
            }
        }
        out.push_str("</div></div>");
        Ok(out)
    }
}

pub struct IngredientComponent;
impl Component for IngredientComponent {
    fn name(&self) -> &str {
        "ingredient"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("amount"),
            AttrSpec::text("unit"),
            AttrSpec::text("name").required(),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, _input: &ComponentInput) -> Result<String, String> {
        Ok(String::new())
    }
}

pub struct RecipeStepComponent;
impl Component for RecipeStepComponent {
    fn name(&self) -> &str {
        "recipe-step"
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!("<li>{}</li>", input.html))
    }
}

pub struct RecipeComponent;
impl Component for RecipeComponent {
    fn name(&self) -> &str {
        "recipe"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("title").required(),
            AttrSpec::integer("servings")
                .with_default("4")
                .range(1.0, 1000.0),
            AttrSpec::text("time"),
        ]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let servings = input.attrs.get_i64("servings", 4).clamp(1, 1000);
        let ingredient_schema = IngredientComponent.schema();
        let children = ctx.split_children(&input.content);
        let mut out = format!(
            "<div class=\"emd-recipe\" data-recipe data-base-servings=\"{}\"><h3 class=\"emd-recipe__title\">{}</h3><div class=\"emd-recipe__meta\"><label>Порции: <input type=\"number\" min=\"1\" max=\"1000\" value=\"{}\" data-recipe-servings aria-label=\"Число порций\"></label>{}</div>",
            servings,
            escape_html(input.attrs.get_str("title").unwrap_or("")),
            servings,
            match input.attrs.get_str("time") {
                Some(t) if !t.trim().is_empty() => {
                    format!("<span> · {}</span>", escape_html(t))
                }
                _ => String::new(),
            }
        );
        let ingredients: Vec<&ChildNode> =
            children.iter().filter(|c| c.name == "ingredient").collect();
        if !ingredients.is_empty() {
            out.push_str("<ul class=\"emd-recipe__ingredients\">");
            for ing in &ingredients {
                let attrs = child_attrs(ctx, &input.content, ing, &ingredient_schema);
                let amount_raw = attrs.get_str("amount").unwrap_or("").trim();
                let amount_html = if amount_raw.is_empty() {
                    String::new()
                } else {
                    match parse_amount(amount_raw) {
                        Some(base) => format!(
                            "<span class=\"emd-recipe__amount\" data-base-amount=\"{}\">{}</span>",
                            base,
                            escape_html(&format_amount(base))
                        ),
                        None => format!(
                            "<span class=\"emd-recipe__amount\">{}</span>",
                            escape_html(amount_raw)
                        ),
                    }
                };
                let unit = attrs.get_str("unit").unwrap_or("").trim();
                out.push_str(&format!(
                    "<li>{}{} {}{}</li>",
                    amount_html,
                    if amount_html.is_empty() {
                        String::new()
                    } else {
                        " ".to_string()
                    },
                    escape_html(unit),
                    if unit.is_empty() {
                        format!(
                            "<span>{}</span>",
                            escape_html(attrs.get_str("name").unwrap_or(""))
                        )
                    } else {
                        format!(
                            " <span>{}</span>",
                            escape_html(attrs.get_str("name").unwrap_or(""))
                        )
                    }
                ));
            }
            out.push_str("</ul>");
        }
        let steps: Vec<&ChildNode> = children
            .iter()
            .filter(|c| c.name == "step" || c.name == "recipe-step")
            .collect();
        if !steps.is_empty() {
            out.push_str("<ol class=\"emd-recipe__steps\">");
            for step in &steps {
                out.push_str(&ctx.render_child_in(&input.content, step));
            }
            out.push_str("</ol>");
        }
        out.push_str("</div>");
        Ok(out)
    }
}

pub struct PlanComponent;
impl Component for PlanComponent {
    fn name(&self) -> &str {
        "plan"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("title").required(),
            AttrSpec::text("price").required(),
            AttrSpec::text("currency").with_default("₽"),
            AttrSpec::text("period"),
            AttrSpec::text("features"),
            AttrSpec::url("href"),
            AttrSpec::text("button").with_default("Выбрать"),
            AttrSpec::boolean("featured"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, _input: &ComponentInput) -> Result<String, String> {
        Ok(String::new())
    }
}

pub struct PricingComponent;
impl Component for PricingComponent {
    fn name(&self) -> &str {
        "pricing"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let plan_schema = PlanComponent.schema();
        let children = ctx.split_children(&input.content);
        let plans: Vec<&ChildNode> = children.iter().filter(|c| c.name == "plan").collect();
        if plans.is_empty() {
            return Err("`<pricing>` needs at least one `<plan>`".into());
        }
        let mut out = String::from("<div class=\"emd-pricing\">");
        for plan in &plans {
            let attrs = child_attrs(ctx, &input.content, plan, &plan_schema);
            let featured = attrs.get_bool("featured", false);
            let href = attrs.get_str("href").unwrap_or("").trim();
            if !href.is_empty() && !safe_url(href) {
                return Err(format!("unsafe plan href `{}`", href));
            }
            out.push_str(&format!(
                "<article class=\"emd-plan{}\"><h3>{}</h3><div class=\"emd-plan__price\">{}{} <span class=\"emd-plan__period\">{}</span></div>",
                if featured { " emd-plan--featured" } else { "" },
                escape_html(attrs.get_str("title").unwrap_or("")),
                escape_html(attrs.get_str("price").unwrap_or("")),
                escape_html(attrs.get_str("currency").unwrap_or("₽")),
                escape_html(attrs.get_str("period").unwrap_or(""))
            ));
            let features = attrs.get_str("features").unwrap_or("");
            if !features.trim().is_empty() {
                out.push_str("<ul class=\"emd-plan__features\">");
                for f in features.split('|') {
                    let f = f.trim();
                    if !f.is_empty() {
                        out.push_str(&format!("<li>{}</li>", escape_html(f)));
                    }
                }
                out.push_str("</ul>");
            }
            if !href.is_empty() {
                out.push_str(&format!(
                    "<a class=\"emd-plan__button\" href=\"{}\">{}</a>",
                    escape_attr(href),
                    escape_html(attrs.get_str("button").unwrap_or("Выбрать"))
                ));
            }
            out.push_str("</article>");
        }
        out.push_str("</div>");
        Ok(out)
    }
}

pub struct ProsConsComponent;
impl Component for ProsConsComponent {
    fn name(&self) -> &str {
        "pros-cons"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let children = ctx.split_children(&input.content);
        let mut out = String::from("<div class=\"emd-proscons\">");
        let mut any = false;
        for (name, css, heading) in [
            ("pros", "emd-proscons__pros", "Плюсы"),
            ("cons", "emd-proscons__cons", "Минусы"),
        ] {
            let Some(side) = children.iter().find(|c| c.name == name) else {
                continue;
            };
            any = true;
            let items = ctx.split_children(&side.content);
            out.push_str(&format!(
                "<section class=\"{}\"><h4>{}</h4><ul>",
                css, heading
            ));
            for item in items.iter().filter(|c| c.name == "item") {
                out.push_str(&format!(
                    "<li><span aria-hidden=\"true\">{}</span> {}</li>",
                    if name == "pros" { "✓" } else { "✕" },
                    strip_paragraph(&ctx.render_markdown(&item.content))
                ));
            }
            if items.is_empty() {
                out.push_str(&format!("<li>{}</li>", ctx.render_markdown(&side.content)));
            }
            out.push_str("</ul></section>");
        }
        out.push_str("</div>");
        if !any {
            return Ok(format!(
                "<div class=\"emd-proscons\">{}</div>",
                ctx.render_markdown(&input.content)
            ));
        }
        Ok(out)
    }
}

pub struct CrumbComponent;
impl Component for CrumbComponent {
    fn name(&self) -> &str {
        "crumb"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Plain
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::url("href"), AttrSpec::boolean("current")]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        if input.attrs.get_bool("current", false) {
            return Ok(format!(
                "<span aria-current=\"page\">{}</span>",
                input.html.trim()
            ));
        }
        let href = input.attrs.get_str("href").unwrap_or("").trim();
        if href.is_empty() || !safe_url(href) {
            return Ok(format!("<span>{}</span>", input.html.trim()));
        }
        Ok(format!(
            "<a href=\"{}\">{}</a>",
            escape_attr(href),
            input.html.trim()
        ))
    }
}

pub struct BreadcrumbComponent;
impl Component for BreadcrumbComponent {
    fn name(&self) -> &str {
        "breadcrumb"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let crumb_schema = CrumbComponent.schema();
        let children = ctx.split_children(&input.content);
        let crumbs: Vec<&ChildNode> = children.iter().filter(|c| c.name == "crumb").collect();
        let mut out = String::from("<nav class=\"emd-breadcrumb\" aria-label=\"Вы здесь\"><ol>");
        if crumbs.is_empty() {
            out.push_str(&format!("<li>{}</li>", ctx.render_markdown(&input.content)));
        } else {
            for (i, crumb) in crumbs.iter().enumerate() {
                let attrs = child_attrs(ctx, &input.content, crumb, &crumb_schema);
                let current = attrs.get_bool("current", false);
                let label = escape_html(crumb.content.trim());
                let href = attrs.get_str("href").unwrap_or("").trim();
                let inner = if current {
                    format!("<span aria-current=\"page\">{}</span>", label)
                } else if !href.is_empty() && safe_url(href) {
                    format!("<a href=\"{}\">{}</a>", escape_attr(href), label)
                } else {
                    format!("<span>{}</span>", label)
                };
                out.push_str(&format!(
                    "<li>{}{}</li>",
                    inner,
                    if i + 1 < crumbs.len() {
                        "<span class=\"emd-breadcrumb__sep\" aria-hidden=\"true\">/</span>"
                    } else {
                        ""
                    }
                ));
            }
        }
        out.push_str("</ol></nav>");
        Ok(out)
    }
}

pub struct SideComponent;
impl Component for SideComponent {
    fn name(&self) -> &str {
        "pros"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(ctx.render_markdown(&input.content))
    }
}

pub struct ReadingProgressComponent;
impl Component for ReadingProgressComponent {
    fn name(&self) -> &str {
        "reading-progress"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, _input: &ComponentInput) -> Result<String, String> {
        Ok(
            "<div class=\"emd-reading-progress\" data-reading-progress aria-hidden=\"true\"></div>"
                .to_string(),
        )
    }
}

pub struct BackToTopComponent;
impl Component for BackToTopComponent {
    fn name(&self) -> &str {
        "backtotop"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::integer("threshold")
                .with_default("600")
                .range(0.0, 100000.0),
            AttrSpec::text("label").with_default("Наверх"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!(
            "<button type=\"button\" class=\"emd-backtotop\" data-backtotop data-threshold=\"{}\" aria-label=\"{}\">↑</button>",
            input.attrs.get_i64("threshold", 600).max(0),
            escape_attr(input.attrs.get_str("label").unwrap_or("Наверх"))
        ))
    }
}

pub struct IncludeComponent;
impl Component for IncludeComponent {
    fn name(&self) -> &str {
        "include"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::text("src").required()]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let src = input.attrs.get_str("src").unwrap_or("").trim();
        if src.is_empty() {
            return Err("`<include>` requires a non-empty `src`".into());
        }
        if !ctx.options().allow_include {
            return Err("`<include>` is disabled for this render (allow_include)".into());
        }
        let Some(base) = ctx.options().base_dir.clone() else {
            return Err("`<include>` needs a base directory for relative paths".into());
        };
        let joined = base.join(src);
        let canonical = joined
            .canonicalize()
            .map_err(|e| format!("cannot read included file `{}`: {}", src, e))?;
        if ctx.include_contains(&canonical) {
            return Err(format!("circular `<include>` detected for `{}`", src));
        }
        if let Ok(root) = base.canonicalize() {
            if !canonical.starts_with(&root) {
                return Err(format!(
                    "included file `{}` is outside the document folder",
                    src
                ));
            }
        }
        let text = std::fs::read_to_string(&canonical)
            .map_err(|e| format!("cannot read included file `{}`: {}", src, e))?;
        ctx.push_include(canonical);
        let html = ctx.render_markdown(&text);
        ctx.pop_include();
        Ok(html)
    }
}

pub struct ElseComponent;
impl Component for ElseComponent {
    fn name(&self) -> &str {
        "else"
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(input.html.clone())
    }
}

pub struct IfComponent;
impl Component for IfComponent {
    fn name(&self) -> &str {
        "if"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("var").required(),
            AttrSpec::text("value").with_default("true"),
            AttrSpec::text("equals"),
            AttrSpec::boolean("negate"),
        ]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let var = input.attrs.get_str("var").unwrap_or("");
        let expected = input
            .attrs
            .get_str("equals")
            .unwrap_or_else(|| input.attrs.get_str("value").unwrap_or("true"));
        let negate = input.attrs.get_bool("negate", false);
        let actual = ctx.variable(var).unwrap_or("");
        let mut equal = actual == expected;
        if expected.eq_ignore_ascii_case("true") || expected.eq_ignore_ascii_case("false") {
            equal = actual.eq_ignore_ascii_case(expected);
        }
        let condition = if negate { !equal } else { equal };

        let children = ctx.split_children(&input.content);
        let else_child = children.iter().find(|c| c.name == "else");
        let selected = if condition {
            match else_child {
                Some(else_node) => strip_children(&input.content, &children, &["else"])
                    .replace(&else_node.content, &else_node.content.clone()),
                None => input.content.clone(),
            }
        } else {
            else_child.map(|c| c.content.clone()).unwrap_or_default()
        };
        let selected = if condition {
            // Remove the <else>...</else> subtree from the raw text.
            match children.iter().find(|c| c.name == "else") {
                Some(else_node) => {
                    let mut s = input.content.clone();
                    s.replace_range(else_node.tag_start..else_node.end, "");
                    s
                }
                None => selected,
            }
        } else {
            selected
        };
        Ok(ctx.render_markdown(&selected))
    }
}

pub struct VarComponent;
impl Component for VarComponent {
    fn name(&self) -> &str {
        "var"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::text("name").required(), AttrSpec::text("default")]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let name = input.attrs.get_str("name").unwrap_or("");
        let value = ctx
            .variable(name)
            .map(|s| s.to_string())
            .or_else(|| input.attrs.get_str("default").map(|s| s.to_string()))
            .unwrap_or_default();
        Ok(escape_html(&value))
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
    reg!(r, "quiz", QuizComponent);
    reg!(r, "question", QuestionComponent);
    reg!(r, "option", OptionComponent, override);
    reg!(r, "flashcard", FlashcardComponent);
    reg!(r, "blank", BlankComponent);
    reg!(r, "fill-blank", FillBlankComponent);
    reg!(r, "list-item", ItemComponent);
    reg!(r, "checklist", ChecklistComponent);
    reg!(r, "poll", PollComponent);
    reg!(r, "dialog", DialogComponent);
    reg!(r, "api", ApiComponent);
    reg!(r, "diff", DiffComponent);
    reg!(r, "json", JsonComponent);
    reg!(r, "file-tree", FileTreeComponent);
    reg!(r, "commit", CommitComponent);
    reg!(r, "cmd", CmdComponent);
    reg!(r, "out", OutComponent);
    reg!(r, "terminal", TerminalComponent);
    reg!(r, "ingredient", IngredientComponent);
    reg!(r, "recipe-step", RecipeStepComponent);
    reg!(r, "recipe", RecipeComponent);
    reg!(r, "plan", PlanComponent);
    reg!(r, "pricing", PricingComponent);
    reg!(r, "pros-cons", ProsConsComponent);
    reg!(r, "pros", SideComponent);
    reg!(r, "cons", SideComponent);
    reg!(r, "crumb", CrumbComponent);
    reg!(r, "breadcrumb", BreadcrumbComponent);
    reg!(r, "reading-progress", ReadingProgressComponent);
    reg!(r, "backtotop", BackToTopComponent);
    reg!(r, "include", IncludeComponent);
    reg!(r, "else", ElseComponent);
    reg!(r, "if", IfComponent);
    reg!(r, "var", VarComponent);
}

#[allow(dead_code)]
fn _unused_attrs(_a: &Attributes) {}
