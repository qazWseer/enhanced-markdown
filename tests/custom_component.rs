//! Example: a user-defined component registered from Rust code — the main
//! extensibility API. Mirrors the snippet documented in README.md.

use std::sync::Arc;

use enhanced_markdown::{
    AttrSpec, Component, ComponentInput, ContentMode, Engine, Registry, RenderCtx, RenderOptions,
};

struct PriceCardComponent;

impl Component for PriceCardComponent {
    fn name(&self) -> &str {
        "price-card"
    }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("title").required(),
            AttrSpec::integer("price").required(),
            AttrSpec::text("currency").with_default("₽"),
            AttrSpec::boolean("featured"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        let title = input.attrs.get_str("title").unwrap_or("");
        let price = input.attrs.get_str("price").unwrap_or("0");
        let currency = input.attrs.get_str("currency").unwrap_or("₽");
        let featured = input.attrs.get_bool("featured", false);
        Ok(format!(
            "<article class=\"price-card{}\"><h3>{}</h3><div class=\"price\">{}{}</div><div>{}</div></article>",
            if featured { " price-card--featured" } else { "" },
            enhanced_markdown::escape_html(title),
            enhanced_markdown::escape_html(price),
            enhanced_markdown::escape_html(currency),
            input.html,
        ))
    }
}

struct ShoutComponent;

impl Component for ShoutComponent {
    fn name(&self) -> &str {
        "shout"
    }
    fn content_mode(&self) -> ContentMode {
        ContentMode::Plain
    }
    fn render(&self, _ctx: &mut RenderCtx<'_>, input: &ComponentInput) -> Result<String, String> {
        Ok(format!(
            "<strong class=\"shout\">{}</strong>",
            input.html.to_uppercase()
        ))
    }
}

#[test]
fn custom_component_from_rust_code() {
    let mut registry = Registry::with_builtins();
    registry
        .register("price-card", Arc::new(PriceCardComponent))
        .expect("register price-card");
    registry
        .register("shout", Arc::new(ShoutComponent))
        .expect("register shout");

    let engine = Engine::with_registry(registry, RenderOptions::default());
    let src = "<price-card title=\"Tariff\" price=\"990\" featured>Best <b>plan</b></price-card>\n\n<shout>hello</shout>\n";
    let result = engine.render(src);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert!(
        result.html.contains("price-card--featured"),
        "{}",
        result.html
    );
    assert!(result.html.contains("Tariff"), "{}", result.html);
    assert!(result.html.contains("990₽"), "{}", result.html);
    assert!(result.html.contains("HELLO"), "{}", result.html);
}

#[test]
fn custom_component_schema_validates() {
    let mut registry = Registry::with_builtins();
    registry
        .register("price-card", Arc::new(PriceCardComponent))
        .unwrap();
    let engine = Engine::with_registry(registry, RenderOptions::default());

    // price is not an integer and title is missing -> errors, no crash.
    let result = engine.render("<price-card price=\"free\">x</price-card>\n");
    assert!(result.has_errors(), "{:?}", result.diagnostics);
}

#[test]
fn reserved_html_names_need_override() {
    let mut registry = Registry::new();
    assert!(registry.register("div", Arc::new(ShoutComponent)).is_err());
    assert!(registry
        .register_override("div", Arc::new(ShoutComponent))
        .is_ok());
}
