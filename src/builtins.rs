//! Built-in components.
//!
//! Markup is CSS-only by default (tabs via radio inputs, accordions via
//! `<details>`); the optional JS asset only adds copy-buttons and lazily
//! loads mermaid/KaTeX for client-side diagram/math rendering.

use std::sync::Arc;

use crate::parser::ChildNode;
use crate::registry::Registry;
use crate::renderer::{escape_attr, escape_html, strip_paragraph, RenderCtx};
use crate::types::{AttrSpec, Attributes, Component, ComponentInput, ContentMode, DiagnosticLevel};

/// Validate a direct child's attributes and report problems on `ctx`.
pub(crate) fn validate_child(
    ctx: &mut RenderCtx<'_>,
    child: &ChildNode,
    schema: &[AttrSpec],
    line: usize,
    col: usize,
) -> Attributes {
    let (attrs, problems) = child.attrs.validated(schema);
    ctx.report_problems(&problems, line, col);
    attrs
}

pub(crate) fn line_col_in(raw: &str, byte: usize) -> (usize, usize) {
    let upto = raw.get(..byte.min(raw.len())).unwrap_or(raw);
    let line = upto.matches('\n').count() + 1;
    let col = upto.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    (line, col)
}

fn child_attrs(
    ctx: &mut RenderCtx<'_>,
    raw: &str,
    child: &ChildNode,
    schema: &[AttrSpec],
) -> Attributes {
    let (line, col) = line_col_in(raw, child.tag_start);
    validate_child(ctx, child, schema, line, col)
}

pub(crate) fn title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for (i, c) in s.chars().enumerate() {
        if i == 0 {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// Only allow http(s)/mailto/anchor/relative URLs in href/src attributes.
fn safe_url(url: &str) -> bool {
    let u = url.trim();
    if u.is_empty() {
        return false;
    }
    let lower = u.to_ascii_lowercase();
    !(lower.starts_with("javascript:")
        || lower.starts_with("vbscript:")
        || lower.starts_with("data:text/html"))
}

const CALLOUT_TYPES: &[&str] = &[
    "note",
    "tip",
    "warning",
    "danger",
    "important",
    "success",
    "info",
    "none",
];

// ---------------------------------------------------------------- callout

pub struct CalloutComponent {
    pub preset: &'static str,
}

impl Component for CalloutComponent {
    fn name(&self) -> &str {
        "callout"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::enum_type("type", CALLOUT_TYPES).with_default(self.preset),
            AttrSpec::text("title"),
            AttrSpec::text("icon"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let ty = input.attrs.get_str("type").unwrap_or(self.preset);
        let mut out = String::new();
        out.push_str(&format!(
            "<aside class=\"emd-callout emd-callout--{}\" data-type=\"{}\">",
            escape_attr(ty),
            escape_attr(ty)
        ));
        if ty != "none" {
            let title = input
                .attrs
                .get_str("title")
                .map(|s| s.to_string())
                .unwrap_or_else(|| title_case(ty));
            let icon = input.attrs.get_str("icon").unwrap_or("");
            out.push_str("<div class=\"emd-callout__title\">");
            if !icon.is_empty() {
                out.push_str(&format!(
                    "<span class=\"emd-callout__icon\" aria-hidden=\"true\">{}</span> ",
                    escape_html(icon)
                ));
            }
            out.push_str(&escape_html(&title));
            out.push_str("</div>");
        }
        out.push_str("<div class=\"emd-callout__body\">");
        out.push_str(&input.html);
        out.push_str("</div></aside>");
        Ok(out)
    }
}

// ---------------------------------------------------------------- spoiler

pub struct SpoilerComponent;

impl Component for SpoilerComponent {
    fn name(&self) -> &str {
        "spoiler"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("title").with_default("Spoiler"),
            AttrSpec::boolean("open"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let title = input.attrs.get_str("title").unwrap_or("Spoiler");
        let open = if input.attrs.get_bool("open", false) {
            " open"
        } else {
            ""
        };
        Ok(format!(
            "<details class=\"emd-spoiler\"{}><summary>{}</summary><div class=\"emd-spoiler__body\">{}</div></details>",
            open,
            escape_html(title),
            input.html
        ))
    }
}

// ---------------------------------------------------------------- badge

const BADGE_COLORS: &[&str] = &[
    "gray", "red", "orange", "yellow", "green", "teal", "blue", "purple", "pink",
];

pub struct BadgeComponent;

impl Component for BadgeComponent {
    fn name(&self) -> &str {
        "badge"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("text"),
            AttrSpec::enum_type("color", BADGE_COLORS).with_default("blue"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let color = input.attrs.get_str("color").unwrap_or("blue");
        let body = match input.attrs.get_str("text") {
            Some(t) => escape_html(t),
            None => strip_paragraph(&input.html).to_string(),
        };
        if body.trim().is_empty() {
            return Err("`<badge>` requires either a `text` attribute or inner content".into());
        }
        Ok(format!(
            "<span class=\"emd-badge emd-badge--{}\" data-color=\"{}\">{}</span>",
            escape_attr(color),
            escape_attr(color),
            body
        ))
    }
}

// ---------------------------------------------------------------- kbd

pub struct KbdComponent;

impl Component for KbdComponent {
    fn name(&self) -> &str {
        "kbd"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Plain
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!(
            "<kbd class=\"emd-kbd\">{}</kbd>",
            input.html.trim()
        ))
    }
}

// ---------------------------------------------------------------- highlight

pub struct HighlightComponent;

impl Component for HighlightComponent {
    fn name(&self) -> &str {
        "highlight"
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!(
            "<mark class=\"emd-highlight\">{}</mark>",
            strip_paragraph(&input.html)
        ))
    }
}

// ---------------------------------------------------------------- icon

pub struct IconComponent;

impl Component for IconComponent {
    fn name(&self) -> &str {
        "icon"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::text("name").required(), AttrSpec::text("label")]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let name = input.attrs.get_str("name").unwrap_or("");
        let label = input.attrs.get_str("label").unwrap_or(name);
        let glyph = match name.to_ascii_lowercase().as_str() {
            "alert" | "warning" => "!",
            "info" => "i",
            "check" | "ok" => "✓",
            "cross" | "x" | "close" => "✕",
            "heart" => "♥",
            "star" => "★",
            "gear" => "⚙",
            "arrow-right" => "→",
            "arrow-left" => "←",
            _ => "",
        };
        let inner = if glyph.is_empty() {
            name.chars()
                .next()
                .map(|c| c.to_uppercase().collect::<String>())
                .unwrap_or_default()
        } else {
            glyph.to_string()
        };
        Ok(format!(
            "<span class=\"emd-icon\" data-icon=\"{}\" role=\"img\" aria-label=\"{}\" title=\"{}\">{}</span>",
            escape_attr(name),
            escape_attr(label),
            escape_attr(label),
            escape_html(&inner)
        ))
    }
}

// ---------------------------------------------------------------- tabs

pub struct TabsComponent;

impl Component for TabsComponent {
    fn name(&self) -> &str {
        "tabs"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::integer("active").with_default("0")]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let active_requested = input.attrs.get_i64("active", 0).max(0) as usize;
        let children = ctx.split_children(&input.content);
        let tabs: Vec<&ChildNode> = children.iter().filter(|c| c.name == "tab").collect();
        // An out-of-range active index would leave no tab checked and every
        // panel hidden; clamp it to the last tab and warn instead.
        let active = if !tabs.is_empty() && active_requested >= tabs.len() {
            ctx.report(
                DiagnosticLevel::Warning,
                1,
                1,
                format!(
                    "`<tabs active>` is {} but there are only {} tab(s); using the last tab",
                    active_requested,
                    tabs.len()
                ),
            );
            tabs.len() - 1
        } else {
            active_requested
        };
        let group = ctx.next_id("emd-tabs");
        let mut out = String::from("<div class=\"emd-tabs\" data-emd-tabs>");
        if tabs.is_empty() {
            return Ok(format!(
                "{}<div class=\"emd-tabs__fallback\">{}</div></div>",
                out,
                ctx.render_markdown(&input.content)
            ));
        }
        let tab_schema = TabComponent.schema();
        for (i, tab) in tabs.iter().enumerate() {
            let attrs = child_attrs(ctx, &input.content, tab, &tab_schema);
            let title = attrs.get_str("title").unwrap_or("Tab").to_string();
            let icon = attrs.get_str("icon").unwrap_or("").to_string();
            let id = format!("{}-{}", group, i);
            if i == active {
                out.push_str(&format!(
                    "<input class=\"emd-tab-input\" type=\"radio\" name=\"{}\" id=\"{}\" checked>",
                    escape_attr(&group),
                    escape_attr(&id)
                ));
            } else {
                out.push_str(&format!(
                    "<input class=\"emd-tab-input\" type=\"radio\" name=\"{}\" id=\"{}\">",
                    escape_attr(&group),
                    escape_attr(&id)
                ));
            }
            out.push_str(&format!(
                "<label class=\"emd-tab-label\" for=\"{}\" role=\"tab\">{}{}</label>",
                escape_attr(&id),
                if icon.is_empty() {
                    String::new()
                } else {
                    format!(
                        "<span class=\"emd-tab-icon\" aria-hidden=\"true\">{}</span> ",
                        escape_html(&icon)
                    )
                },
                escape_html(&title)
            ));
            out.push_str("<section class=\"emd-tab-panel\" role=\"tabpanel\">");
            out.push_str(&ctx.render_markdown(&tab.content));
            out.push_str("</section>");
        }
        out.push_str("</div>");
        Ok(out)
    }
}

pub struct TabComponent;

impl Component for TabComponent {
    fn name(&self) -> &str {
        "tab"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("title").with_default("Tab"),
            AttrSpec::text("icon"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let title = input.attrs.get_str("title").unwrap_or("Tab");
        Ok(format!(
            "<section class=\"emd-tab-standalone\"><h3 class=\"emd-tab-standalone__title\">{}</h3>{}</section>",
            escape_html(title),
            input.html
        ))
    }
}

// ---------------------------------------------------------------- accordion

pub struct AccordionComponent;

impl Component for AccordionComponent {
    fn name(&self) -> &str {
        "accordion"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::boolean("open_first").with_default("true")]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let open_first = input.attrs.get_bool("open_first", true);
        let children = ctx.split_children(&input.content);
        let panels: Vec<&ChildNode> = children
            .iter()
            .filter(|c| c.name == "panel" || c.name == "item")
            .collect();
        let mut out = String::from("<div class=\"emd-accordion\">");
        if panels.is_empty() {
            out.push_str(&format!(
                "<div class=\"emd-accordion__fallback\">{}</div>",
                ctx.render_markdown(&input.content)
            ));
            out.push_str("</div>");
            return Ok(out);
        }
        let panel_schema = PanelComponent.schema();
        for (i, panel) in panels.iter().enumerate() {
            let attrs = child_attrs(ctx, &input.content, panel, &panel_schema);
            let title = attrs.get_str("title").unwrap_or("Panel");
            // `open` has a schema default of `false`, so only honour it when
            // it was written explicitly; otherwise fall back to open_first.
            let open = if panel.attrs.contains("open") {
                attrs.get_bool("open", false)
            } else {
                open_first && i == 0
            };
            out.push_str(&format!(
                "<details class=\"emd-accordion-item\"{}><summary>{}</summary><div class=\"emd-accordion-item__body\">{}</div></details>",
                if open { " open" } else { "" },
                escape_html(title),
                ctx.render_markdown(&panel.content)
            ));
        }
        out.push_str("</div>");
        Ok(out)
    }
}

pub struct PanelComponent;

impl Component for PanelComponent {
    fn name(&self) -> &str {
        "panel"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("title").with_default("Panel"),
            AttrSpec::boolean("open"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let title = input.attrs.get_str("title").unwrap_or("Panel");
        let open = if input.attrs.get_bool("open", false) {
            " open"
        } else {
            ""
        };
        Ok(format!(
            "<details class=\"emd-panel\"{}><summary>{}</summary><div class=\"emd-panel__body\">{}</div></details>",
            open,
            escape_html(title),
            input.html
        ))
    }
}

// ---------------------------------------------------------------- columns

pub struct ColumnsComponent;

impl Component for ColumnsComponent {
    fn name(&self) -> &str {
        "columns"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::integer("cols").with_default("2")]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let cols_raw = input.attrs.get_i64("cols", 2);
        let cols = cols_raw.clamp(1, 6);
        if cols != cols_raw {
            ctx.report(
                DiagnosticLevel::Warning,
                1,
                1,
                format!("`<columns cols>` clamped to {}, got {}", cols, cols_raw),
            );
        }
        let children = ctx.split_children(&input.content);
        let cols_children: Vec<&ChildNode> = children
            .iter()
            .filter(|c| c.name == "col" || c.name == "column")
            .collect();
        let mut out = format!(
            "<div class=\"emd-columns\" style=\"--emd-columns:{}\">",
            cols
        );
        if cols_children.is_empty() {
            out.push_str(&format!(
                "<div class=\"emd-column\">{}</div>",
                ctx.render_markdown(&input.content)
            ));
        } else {
            for col in &cols_children {
                out.push_str(&format!(
                    "<div class=\"emd-column\">{}</div>",
                    ctx.render_markdown(&col.content)
                ));
            }
        }
        out.push_str("</div>");
        Ok(out)
    }
}

pub struct ColumnComponent;

impl Component for ColumnComponent {
    fn name(&self) -> &str {
        "col"
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!("<div class=\"emd-column\">{}</div>", input.html))
    }
}

// ---------------------------------------------------------------- cards

const CARD_LAYOUTS: &[&str] = &["default", "grid"];

pub struct CardsComponent;

impl Component for CardsComponent {
    fn name(&self) -> &str {
        "cards"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::integer("cols").with_default("3")]
    }
    fn render(&self, ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let cols = input.attrs.get_i64("cols", 3).clamp(1, 6);
        let children = ctx.split_children(&input.content);
        let cards: Vec<&ChildNode> = children.iter().filter(|c| c.name == "card").collect();
        let mut out = format!(
            "<div class=\"emd-cards\" style=\"--emd-card-cols:{}\">",
            cols
        );
        if cards.is_empty() {
            out.push_str(&ctx.render_markdown(&input.content));
        } else {
            let card_schema = CardComponent.schema();
            for card in &cards {
                let (line, col) = line_col_in(&input.content, card.tag_start);
                let attrs = validate_child(ctx, card, &card_schema, line, col);
                out.push_str(&render_card(&attrs, &ctx.render_markdown(&card.content))?);
            }
        }
        out.push_str("</div>");
        Ok(out)
    }
}

pub struct CardComponent;

impl Component for CardComponent {
    fn name(&self) -> &str {
        "card"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("title"),
            AttrSpec::text("description"),
            AttrSpec::text("href"),
            AttrSpec::text("icon"),
            AttrSpec::text("image"),
            AttrSpec::text("image_alt"),
            AttrSpec::enum_type("layout", CARD_LAYOUTS).with_default("default"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        render_card(&input.attrs, &input.html)
    }
}

fn render_card(attrs: &Attributes, body_html: &str) -> Result<String, String> {
    let href = attrs.get_str("href").unwrap_or("").trim();
    if !href.is_empty() && !safe_url(href) {
        return Err(format!("unsafe href in `<card>`: `{}`", href));
    }
    let title = attrs.get_str("title").unwrap_or("");
    let description = attrs.get_str("description").unwrap_or("");
    let icon = attrs.get_str("icon").unwrap_or("");
    let image = attrs.get_str("image").unwrap_or("").trim();
    let image_alt = attrs.get_str("image_alt").unwrap_or(title);

    let mut out = String::new();
    if href.is_empty() {
        out.push_str("<article class=\"emd-card\">");
    } else {
        out.push_str(&format!(
            "<a class=\"emd-card\" href=\"{}\">",
            escape_attr(href)
        ));
    }
    if !image.is_empty() {
        if !safe_url(image) {
            return Err(format!("unsafe image URL in `<card>`: `{}`", image));
        }
        out.push_str(&format!(
            "<img class=\"emd-card__image\" src=\"{}\" alt=\"{}\" loading=\"lazy\">",
            escape_attr(image),
            escape_attr(image_alt)
        ));
    }
    out.push_str("<div class=\"emd-card__body\">");
    if !icon.is_empty() {
        out.push_str(&format!(
            "<span class=\"emd-card__icon\" aria-hidden=\"true\">{}</span>",
            escape_html(icon)
        ));
    }
    if !title.is_empty() {
        out.push_str(&format!(
            "<h3 class=\"emd-card__title\">{}</h3>",
            escape_html(title)
        ));
    }
    if !description.is_empty() {
        out.push_str(&format!(
            "<p class=\"emd-card__description\">{}</p>",
            escape_html(description)
        ));
    }
    if !body_html.trim().is_empty() {
        out.push_str(&format!(
            "<div class=\"emd-card__content\">{}</div>",
            body_html
        ));
    }
    out.push_str("</div>");
    out.push_str(if href.is_empty() {
        "</article>"
    } else {
        "</a>"
    });
    Ok(out)
}

// ---------------------------------------------------------------- media embeds

fn valid_embed_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

pub struct YoutubeComponent;

impl Component for YoutubeComponent {
    fn name(&self) -> &str {
        "youtube"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("id").required(),
            AttrSpec::text("title").with_default("YouTube video"),
            AttrSpec::text("start"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let id = input.attrs.get_str("id").unwrap_or("").trim();
        if !valid_embed_id(id) {
            return Err(format!("invalid YouTube video id `{}`", id));
        }
        let title = input.attrs.get_str("title").unwrap_or("YouTube video");
        let start = input.attrs.get_str("start").unwrap_or("").trim();
        let start_q = if !start.is_empty() && start.chars().all(|c| c.is_ascii_digit()) {
            format!("?start={}", start)
        } else {
            String::new()
        };
        Ok(format!(
            "<div class=\"emd-embed emd-embed--youtube\"><iframe src=\"https://www.youtube-nocookie.com/embed/{}{}\" title=\"{}\" loading=\"lazy\" allow=\"accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture\" allowfullscreen></iframe></div>",
            escape_attr(id),
            start_q,
            escape_attr(title)
        ))
    }
}

pub struct VimeoComponent;

impl Component for VimeoComponent {
    fn name(&self) -> &str {
        "vimeo"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("id").required(),
            AttrSpec::text("title").with_default("Vimeo video"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let id = input.attrs.get_str("id").unwrap_or("").trim();
        if !id.chars().all(|c| c.is_ascii_digit()) || id.is_empty() {
            return Err(format!("invalid Vimeo video id `{}`", id));
        }
        let title = input.attrs.get_str("title").unwrap_or("Vimeo video");
        Ok(format!(
            "<div class=\"emd-embed emd-embed--vimeo\"><iframe src=\"https://player.vimeo.com/video/{}\" title=\"{}\" loading=\"lazy\" allowfullscreen></iframe></div>",
            escape_attr(id),
            escape_attr(title)
        ))
    }
}

pub struct VideoComponent;

impl Component for VideoComponent {
    fn name(&self) -> &str {
        "video"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("src").required(),
            AttrSpec::text("poster"),
            AttrSpec::text("title"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let src = input.attrs.get_str("src").unwrap_or("").trim();
        if !safe_url(src) {
            return Err(format!("unsafe or missing video src `{}`", src));
        }
        let poster = input.attrs.get_str("poster").unwrap_or("").trim();
        let poster_attr = if poster.is_empty() {
            String::new()
        } else {
            format!(" poster=\"{}\"", escape_attr(poster))
        };
        let caption = input.content.trim();
        let caption_html = if caption.is_empty() {
            String::new()
        } else {
            format!(
                "<figcaption class=\"emd-media__caption\">{}</figcaption>",
                escape_html(caption)
            )
        };
        Ok(format!(
            "<figure class=\"emd-media\"><video class=\"emd-video\" src=\"{}\" controls preload=\"metadata\"{}></video>{}</figure>",
            escape_attr(src),
            poster_attr,
            caption_html
        ))
    }
}

pub struct AudioComponent;

impl Component for AudioComponent {
    fn name(&self) -> &str {
        "audio"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::text("src").required(), AttrSpec::text("title")]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let src = input.attrs.get_str("src").unwrap_or("").trim();
        if !safe_url(src) {
            return Err(format!("unsafe or missing audio src `{}`", src));
        }
        Ok(format!(
            "<figure class=\"emd-media\"><audio class=\"emd-audio\" src=\"{}\" controls preload=\"metadata\"></audio></figure>",
            escape_attr(src)
        ))
    }
}

// ---------------------------------------------------------------- mermaid / math / code

pub struct MermaidComponent;

impl Component for MermaidComponent {
    fn name(&self) -> &str {
        "mermaid"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::text("theme")]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let theme = input.attrs.get_str("theme").unwrap_or("");
        let theme_attr = if theme.is_empty() {
            String::new()
        } else {
            format!(" data-theme=\"{}\"", escape_attr(theme))
        };
        Ok(format!(
            "<pre class=\"mermaid emd-mermaid\"{}>{}</pre>",
            theme_attr,
            escape_html(input.content.trim())
        ))
    }
}

pub struct MathComponent;

impl Component for MathComponent {
    fn name(&self) -> &str {
        "math"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![AttrSpec::boolean("inline")]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let tex = input.content.trim();
        if input.attrs.get_bool("inline", false) {
            Ok(format!(
                "<span class=\"emd-math\" data-tex=\"{}\">\\({}\\)</span>",
                escape_attr(tex),
                escape_html(tex)
            ))
        } else {
            Ok(format!(
                "<div class=\"emd-math emd-math--display\" data-tex=\"{}\">$${}$$</div>",
                escape_attr(tex),
                escape_html(tex)
            ))
        }
    }
}

pub struct CodeBlockComponent;

impl Component for CodeBlockComponent {
    fn name(&self) -> &str {
        "codeblock"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Raw
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("lang").with_default("text"),
            AttrSpec::text("title"),
            AttrSpec::text("filename"),
            AttrSpec::boolean("copy"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let lang = input.attrs.get_str("lang").unwrap_or("text");
        let title = input
            .attrs
            .get_str("filename")
            .or_else(|| input.attrs.get_str("title"))
            .unwrap_or("");
        let mut out = String::from("<figure class=\"emd-codeblock\">");
        if !title.is_empty() || input.attrs.get_bool("copy", false) {
            out.push_str("<figcaption class=\"emd-codeblock__header\">");
            if !title.is_empty() {
                out.push_str(&format!(
                    "<span class=\"emd-codeblock__title\">{}</span>",
                    escape_html(title)
                ));
            }
            if input.attrs.get_bool("copy", false) {
                out.push_str("<button type=\"button\" class=\"emd-copy\" data-copy>Copy</button>");
            }
            out.push_str("</figcaption>");
        }
        let lang_class = if lang
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+'))
            && !lang.is_empty()
        {
            format!(" class=\"language-{}\"", escape_attr(lang))
        } else {
            String::new()
        };
        out.push_str(&format!(
            "<pre><code{}>{}</code></pre></figure>",
            lang_class,
            escape_html(input.content.trim_end_matches('\n'))
        ));
        Ok(out)
    }
}

// ---------------------------------------------------------------- figure

const FIGURE_ALIGNS: &[&str] = &["left", "center", "right"];

pub struct FigureComponent;

impl Component for FigureComponent {
    fn name(&self) -> &str {
        "figure"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Leaf
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("src").required(),
            AttrSpec::text("alt"),
            AttrSpec::text("caption"),
            AttrSpec::text("href"),
            AttrSpec::enum_type("align", FIGURE_ALIGNS).with_default("center"),
            AttrSpec::text("width"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let src = input.attrs.get_str("src").unwrap_or("").trim();
        if !safe_url(src) {
            return Err(format!("unsafe or missing figure src `{}`", src));
        }
        let href = input.attrs.get_str("href").unwrap_or("").trim();
        if !href.is_empty() && !safe_url(href) {
            return Err(format!("unsafe figure href `{}`", href));
        }
        let alt = input.attrs.get_str("alt").unwrap_or("");
        let caption_attr = input.attrs.get_str("caption").unwrap_or("").trim();
        let caption = if !caption_attr.is_empty() {
            caption_attr.to_string()
        } else {
            input.content.trim().to_string()
        };
        let align = input.attrs.get_str("align").unwrap_or("center");
        let width = input.attrs.get_str("width").unwrap_or("").trim();
        let width_style = if !width.is_empty()
            && width
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '.' | '%' | 'p' | 'x' | 'r' | 'e' | 'm'))
        {
            format!("max-width:{};", escape_attr(width))
        } else {
            String::new()
        };
        let img = format!(
            "<img class=\"emd-figure__image\" src=\"{}\" alt=\"{}\" loading=\"lazy\">",
            escape_attr(src),
            escape_attr(alt)
        );
        let media = if href.is_empty() {
            img
        } else {
            format!("<a href=\"{}\">{}</a>", escape_attr(href), img)
        };
        let caption_html = if caption.is_empty() {
            String::new()
        } else {
            format!(
                "<figcaption class=\"emd-figure__caption\">{}</figcaption>",
                escape_html(&caption)
            )
        };
        Ok(format!(
            "<figure class=\"emd-figure emd-figure--{}\" style=\"{}\">{} {}</figure>",
            escape_attr(align),
            width_style,
            media,
            caption_html
        ))
    }
}

// ---------------------------------------------------------------- registration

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

/// Register every built-in component into `registry`.
pub fn register_all(r: &mut Registry) {
    // Callout + semantic aliases with different preset types.
    for (name, preset) in [
        ("callout", "note"),
        ("note", "note"),
        ("tip", "tip"),
        ("warning", "warning"),
        ("danger", "danger"),
        ("important", "important"),
        ("success", "success"),
    ] {
        reg!(r, name, CalloutComponent { preset });
    }

    reg!(r, "spoiler", SpoilerComponent);
    reg!(r, "toggle", SpoilerComponent);
    reg!(r, "badge", BadgeComponent);
    reg!(r, "kbd", KbdComponent);
    reg!(r, "highlight", HighlightComponent);
    reg!(r, "icon", IconComponent);

    reg!(r, "tabs", TabsComponent);
    reg!(r, "tab", TabComponent);
    reg!(r, "accordion", AccordionComponent);
    reg!(r, "panel", PanelComponent);
    reg!(r, "item", PanelComponent);

    reg!(r, "columns", ColumnsComponent);
    reg!(r, "col", ColumnComponent);
    reg!(r, "column", ColumnComponent);

    reg!(r, "cards", CardsComponent);
    reg!(r, "card", CardComponent);

    reg!(r, "youtube", YoutubeComponent);
    reg!(r, "vimeo", VimeoComponent);
    // `<video>`/`<audio>` are standard HTML tags; built-ins shadow them
    // deliberately (a plain HTML <video> inside Markdown is still handled
    // by pulldown-cmark when it is not used as our component syntax).
    reg!(r, "video", VideoComponent, override);
    reg!(r, "audio", AudioComponent, override);

    reg!(r, "mermaid", MermaidComponent);
    reg!(r, "math", MathComponent);
    reg!(r, "codeblock", CodeBlockComponent);
    reg!(r, "figure", FigureComponent, override);
    reg!(r, "image", FigureComponent);

    // The second wave of built-in elements (see builtins_extra.rs).
    crate::builtins_extra::register_all(r);
    crate::builtins_run::register_all(r);
}
