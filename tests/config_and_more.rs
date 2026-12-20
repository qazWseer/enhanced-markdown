use enhanced_markdown::config::{registry_with_config_from_dir, template_component, ProjectConfig};
use enhanced_markdown::markdown::markdown_to_html;
use enhanced_markdown::{render_default, Engine, Registry, RenderOptions};

const PRICE_TOML: &str = r#"
[[components]]
name = "price-card"
content_mode = "markdown"
template = "<article class=\"price-card\"><h3>{{attr:title}}</h3><b>{{attr:price}} {{attr:currency}}</b>{{content}}</article>"

[[components.schema]]
name = "title"
type = "text"
required = true

[[components.schema]]
name = "price"
type = "integer"
required = true

[[components.schema]]
name = "currency"
type = "text"
default = "₽"
"#;

#[test]
fn template_component_from_toml() {
    let cfg = ProjectConfig::from_toml(PRICE_TOML).expect("parse toml");
    assert_eq!(cfg.components.len(), 1);
    let mut registry = Registry::with_builtins();
    registry
        .register("price-card", template_component(&cfg.components[0]))
        .unwrap();
    let engine = Engine::with_registry(registry, RenderOptions::default());
    let result = engine
        .render("<price-card title=\"Тариф\" price=\"990\">Лучший <b>план</b></price-card>\n");
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert!(result.html.contains("price-card"), "{}", result.html);
    assert!(result.html.contains("Тариф"), "{}", result.html);
    assert!(result.html.contains("990 ₽"), "{}", result.html);
    assert!(result.html.contains("Лучший"), "{}", result.html);
}

#[test]
fn template_component_schema_validates() {
    let cfg = ProjectConfig::from_toml(PRICE_TOML).unwrap();
    let mut registry = Registry::with_builtins();
    registry
        .register("price-card", template_component(&cfg.components[0]))
        .unwrap();
    let engine = Engine::with_registry(registry, RenderOptions::default());
    let result = engine.render("<price-card price=\"free\">x</price-card>\n");
    assert!(result.has_errors(), "{:?}", result.diagnostics);
}

#[test]
fn config_discovery_from_dir() {
    let dir = std::env::temp_dir().join(format!("emd-cfg-test-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::write(dir.join("emd.toml"), PRICE_TOML).unwrap();
    let (registry, diags, cfg, cfg_dir) = registry_with_config_from_dir(&dir.join("docs"));
    assert!(diags.is_empty(), "{:?}", diags);
    assert!(cfg.is_some());
    assert_eq!(cfg_dir, Some(dir.clone()));
    assert!(registry.contains("price-card"));
    let engine = Engine::with_registry(registry, RenderOptions::default());
    let out = engine.render("<price-card title=\"T\" price=\"10\">body</price-card>");
    assert!(out.html.contains("body"), "{}", out.html);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn catalog_json_and_markdown_include_schemas() {
    let registry = Registry::with_builtins();
    let catalog = registry.catalog_json();
    let arr = catalog.as_array().expect("catalog array");
    let callout = arr
        .iter()
        .find(|i| i["tag"] == "callout")
        .expect("callout in catalog");
    assert_eq!(callout["content_mode"], "markdown");
    let md = registry.catalog_markdown();
    assert!(md.contains("## `<callout>`"), "{}", md);
    assert!(md.contains("| `type` |"), "{}", md);
}

#[test]
fn plain_markdown_compatibility_corpus() {
    let samples = [
        "# Title\n\nParagraph with *emphasis*, **strong**, `code`, [link](https://example.com) and ![alt](img.png).\n",
        "## List\n\n- one\n- two\n  - nested\n\n1. first\n2. second\n\n> quote\n> more\n\n---\n",
        "| A | B |\n|---|---|\n| 1 | 2 |\n\n- [x] done\n- [ ] todo\n",
        "```rust\nfn main() { println!(\"hi\"); }\n```\n\nText with <span class=\"x\">html</span> and <br> break.\n",
        "Footnote[^1] here.\n\n[^1]: The note.\n",
    ];
    for sample in samples {
        let expected = markdown_to_html(sample);
        let got = render_default(sample).html;
        assert_eq!(got, expected, "sample:\n{}", sample);
    }
}

struct XorShift(u64);
impl XorShift {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

#[test]
fn parser_never_panics_on_random_junk() {
    let tokens = [
        "<callout>",
        "</callout>",
        "<badge>",
        "</badge>",
        "<quiz>",
        "</quiz>",
        "<json>",
        "{",
        "}",
        "```",
        "`",
        "$$",
        "$x$",
        "<",
        ">",
        "\\",
        "**",
        "\n\n",
        "text ",
        "<if var=\"a\">",
        "</if>",
        "<include src=\"x.md\" />",
        "<div>",
        "</div>",
        "\"",
        "'",
        "=",
        "<callout",
    ];
    let mut rng = XorShift(0x12345678abcdef);
    for _ in 0..800 {
        let len = (rng.next() % 60 + 1) as usize;
        let mut s = String::new();
        for _ in 0..len {
            let idx = (rng.next() as usize) % tokens.len();
            s.push_str(tokens[idx]);
        }
        // Must terminate and return (diagnostics are fine).
        let _ = render_default(&s);
    }
}

#[test]
fn large_document_renders() {
    let mut src = String::new();
    for i in 0..2000 {
        src.push_str(&format!(
            "Paragraph {} with **bold** text.\n\n<callout type=\"note\">Note {}</callout>\n\n",
            i, i
        ));
    }
    let start = std::time::Instant::now();
    let out = render_default(&src);
    assert!(out.html.contains("Note 1999"), "last block missing");
    assert!(
        start.elapsed() < std::time::Duration::from_secs(20),
        "rendering took too long: {:?}",
        start.elapsed()
    );
}

#[test]
fn xss_in_attributes_and_text_is_escaped() {
    let out = render_default("<user name=\"<script>alert(1)</script>\" />").html;
    assert!(!out.contains("<script>alert"), "{}", out);
    let out2 = render_default("<callout title=\"a&quot;b\">x</callout>").html;
    assert!(!out2.contains("title=\"a\""), "{}", out2);
}
