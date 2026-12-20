use enhanced_markdown::{render_default, Engine, RenderOptions};

fn html(src: &str) -> String {
    render_default(src).html
}

#[test]
fn plain_markdown_passes_through() {
    let out =
        html("# Title\n\nSome **bold** text and a [link](https://example.com).\n\n- a\n- b\n");
    assert!(out.contains("<h1>Title</h1>"), "{}", out);
    assert!(out.contains("<strong>bold</strong>"), "{}", out);
    assert!(out.contains("<li>a</li>"), "{}", out);
}

#[test]
fn unknown_html_passes_through() {
    let out = html("Text with <span class=\"x\">inline html</span> and <custom-unknown>tag</custom-unknown>.\n");
    assert!(out.contains("<span class=\"x\">"), "{}", out);
    assert!(out.contains("inline html"), "{}", out);
    assert!(out.contains("<custom-unknown>"), "{}", out);
}

#[test]
fn callout_renders_markdown_inside() {
    let r = render_default(
        "<callout type=\"warning\" title=\"Careful\">Watch **out** now.</callout>\n",
    );
    assert!(r.html.contains("emd-callout--warning"), "{}", r.html);
    assert!(r.html.contains("Careful"), "{}", r.html);
    assert!(r.html.contains("<strong>out</strong>"), "{}", r.html);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
}

#[test]
fn callout_aliases_and_default_title() {
    let out = html("<note>plain</note>\n\n<danger>boom</danger>\n");
    assert!(out.contains("emd-callout--note"), "{}", out);
    assert!(out.contains(">Note<"), "{}", out);
    assert!(out.contains("emd-callout--danger"), "{}", out);
    assert!(out.contains(">Danger<"), "{}", out);
}

#[test]
fn spoiler_and_badge_and_kbd() {
    let out = html("<spoiler title=\"Secret\">hidden *text*</spoiler>\n\nPrice <badge color=\"green\">NEW</badge> press <kbd>Ctrl+K</kbd>\n");
    assert!(out.contains("<details class=\"emd-spoiler\""), "{}", out);
    assert!(out.contains("Secret"), "{}", out);
    assert!(out.contains("<em>text</em>"), "{}", out);
    assert!(out.contains("emd-badge--green"), "{}", out);
    assert!(out.contains(">NEW</span>"), "{}", out);
    assert!(
        out.contains("<kbd class=\"emd-kbd\">Ctrl+K</kbd>"),
        "{}",
        out
    );
}

#[test]
fn badge_self_closing_with_text_attr() {
    let out = html("Status: <badge text=\"beta\" color=\"orange\" />\n");
    assert!(out.contains("emd-badge--orange"), "{}", out);
    assert!(out.contains(">beta</span>"), "{}", out);
}

#[test]
fn nested_components() {
    let out = html("<callout type=\"tip\">Outer <badge>inner</badge> done.</callout>\n");
    assert!(out.contains("emd-callout--tip"), "{}", out);
    assert!(out.contains("emd-badge--blue"), "{}", out);
}

#[test]
fn nested_same_tag_counts_depth() {
    let r = render_default("<panel title=\"Outer\">A <panel title=\"Inner\">B</panel> C</panel>\n");
    assert!(r.html.contains("Outer"), "{}", r.html);
    assert!(r.html.contains("Inner"), "{}", r.html);
    assert!(r.html.contains("emd-panel__body"), "{}", r.html);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
}

#[test]
fn tabs_css_only_structure() {
    let src = "<tabs>\n<tab title=\"One\">First **tab**</tab>\n<tab title=\"Two\">Second</tab>\n</tabs>\n";
    let r = render_default(src);
    assert!(r.html.contains("emd-tab-input"), "{}", r.html);
    assert!(r.html.contains("checked"), "{}", r.html);
    assert!(r.html.contains(">One</label>"), "{}", r.html);
    assert!(r.html.contains(">Two</label>"), "{}", r.html);
    assert!(r.html.contains("<strong>tab</strong>"), "{}", r.html);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
}

#[test]
fn tabs_active_out_of_range_clamps_to_last() {
    let src = "<tabs active=\"9\">\n<tab title=\"One\">First</tab>\n<tab title=\"Two\">Second</tab>\n</tabs>\n";
    let r = render_default(src);
    assert!(
        r.html.contains("checked"),
        "a tab must stay checked:\n{}",
        r.html
    );
    assert!(
        r.diagnostics
            .iter()
            .any(|d| d.level == enhanced_markdown::DiagnosticLevel::Warning),
        "expected a clamp warning: {:?}",
        r.diagnostics
    );
    // The stylesheet must keep all labels on one row above the panels:
    // labels are reordered before panels in the flex container.
    let css = enhanced_markdown::assets::DEFAULT_CSS;
    assert!(css.contains(".emd-tab-label"), "tab label styles missing");
    assert!(
        css.contains("order: 1"),
        "tab labels must come first:\n{}",
        css
    );
    assert!(
        css.contains("order: 2"),
        "tab panels must come after labels"
    );
}

#[test]
fn accordion_renders_panels() {
    let src = "<accordion><panel title=\"Q1\">Answer one</panel><panel title=\"Q2\" open>Answer two</panel></accordion>\n";
    let out = html(src);
    assert!(out.contains("emd-accordion-item"), "{}", out);
    assert!(out.contains("Q1"), "{}", out);
    assert!(out.contains("Answer two"), "{}", out);
}

#[test]
fn columns_and_cards() {
    let src = "<columns cols=\"2\"><col>Left</col><col>Right</col></columns>\n\n<cards><card title=\"Docs\" href=\"https://example.com\" description=\"Read it\">Body</card></cards>\n";
    let r = render_default(src);
    assert!(r.html.contains("--emd-columns:2"), "{}", r.html);
    assert!(r.html.contains("emd-column"), "{}", r.html);
    assert!(r.html.contains("emd-card"), "{}", r.html);
    assert!(
        r.html.contains("href=\"https://example.com\""),
        "{}",
        r.html
    );
    assert!(r.html.contains("Read it"), "{}", r.html);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
}

#[test]
fn youtube_mermaid_math_codeblock() {
    let src = "<youtube id=\"dQw4w9WgXcQ\" />\n\n<mermaid>graph TD; A-->B;</mermaid>\n\n$$\nE = mc^2\n$$\n\nInline $x^2 + y^2$ math.\n\n<codeblock lang=\"rust\" filename=\"main.rs\" copy>let x = 1 < 2;</codeblock>\n";
    let r = render_default(src);
    assert!(
        r.html.contains("youtube-nocookie.com/embed/dQw4w9WgXcQ"),
        "{}",
        r.html
    );
    assert!(
        r.html.contains("class=\"mermaid emd-mermaid\""),
        "{}",
        r.html
    );
    assert!(r.html.contains("A--&gt;B"), "{}", r.html);
    assert!(r.html.contains("emd-math--display"), "{}", r.html);
    assert!(r.html.contains("E = mc^2"), "{}", r.html);
    assert!(r.html.contains("emd-math"), "{}", r.html);
    assert!(r.html.contains("language-rust"), "{}", r.html);
    assert!(r.html.contains("main.rs"), "{}", r.html);
    assert!(r.html.contains("1 &lt; 2"), "{}", r.html);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
}

#[test]
fn tags_inside_code_are_not_parsed() {
    let src = "```md\n<callout>not a component</callout>\n```\n\nInline `<badge>x</badge>` code.\n";
    let r = render_default(src);
    assert!(!r.html.contains("emd-callout__body"), "{}", r.html);
    assert!(!r.html.contains("emd-badge"), "{}", r.html);
    assert!(r.html.contains("&lt;callout&gt;"), "{}", r.html);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
}

#[test]
fn unclosed_tag_is_diagnostic_not_crash() {
    let r = render_default("<callout type=\"note\">forgot to close\n");
    assert!(r.has_errors(), "{:?}", r.diagnostics);
    assert!(
        r.diagnostics[0].message.contains("unclosed"),
        "{:?}",
        r.diagnostics
    );
}

#[test]
fn invalid_attribute_values_are_diagnostics() {
    let r = render_default("<callout type=\"unknown-kind\">x</callout>\n");
    assert!(r.has_errors(), "{:?}", r.diagnostics);

    let r2 = render_default("<columns cols=\"many\"><col>x</col></columns>\n");
    assert!(r2.has_errors(), "{:?}", r2.diagnostics);
}

#[test]
fn unknown_attribute_warns_but_renders() {
    let r = render_default("<badge color=\"red\" bogus=\"1\">x</badge>\n");
    assert!(!r.has_errors(), "{:?}", r.diagnostics);
    assert!(!r.diagnostics.is_empty(), "expected a warning");
    assert!(r.html.contains("emd-badge--red"), "{}", r.html);
}

#[test]
fn missing_required_attribute_is_error() {
    let r = render_default("<youtube />\n");
    assert!(r.has_errors(), "{:?}", r.diagnostics);
}

#[test]
fn unsafe_href_rejected() {
    let r = render_default("<card title=\"x\" href=\"javascript:alert(1)\">body</card>\n");
    assert!(r.has_errors(), "{:?}", r.diagnostics);
    assert!(!r.html.contains("javascript:"), "{}", r.html);
}

#[test]
fn standalone_wraps_document() {
    let engine = Engine::with_options(RenderOptions {
        standalone: true,
        with_js: true,
        title: "My Doc".into(),
        ..RenderOptions::default()
    });
    let out = engine.render("# Hi\n").html;
    assert!(out.starts_with("<!DOCTYPE html>"), "{}", out);
    assert!(out.contains("<title>My Doc</title>"), "{}", out);
    assert!(out.contains(".emd-callout"), "{}", out);
    assert!(out.contains("data-copy"), "{}", out);
}

#[test]
fn figure_and_icon_and_highlight() {
    let out = html("<figure src=\"img.png\" alt=\"Pic\" caption=\"A picture\" align=\"left\" width=\"320px\" />\n\n<icon name=\"check\" /> <highlight>important</highlight>\n");
    assert!(out.contains("emd-figure--left"), "{}", out);
    assert!(out.contains("A picture"), "{}", out);
    assert!(out.contains("data-icon=\"check\""), "{}", out);
    assert!(
        out.contains("<mark class=\"emd-highlight\">important</mark>"),
        "{}",
        out
    );
}

#[test]
fn github_alerts_become_callouts() {
    let src = "> [!NOTE]\n> Полезная **заметка**\n> вторая строка\n\n> [!CAUTION]\n> Осторожно.\n\n> Обычная цитата без маркера\n";
    let r = render_default(src);
    assert!(r.diagnostics.is_empty(), "{:?}\n{}", r.diagnostics, r.html);
    assert!(r.html.contains("emd-callout--note"), "{}", r.html);
    assert!(r.html.contains("<strong>заметка</strong>"), "{}", r.html);
    assert!(r.html.contains("emd-callout--danger"), "{}", r.html);
    assert!(r.html.contains("Caution"), "{}", r.html);
    assert!(
        r.html.contains("<blockquote>"),
        "plain blockquote must stay:\n{}",
        r.html
    );
}

#[test]
fn gfm_tables_and_tasklists_still_work() {
    let out = html("| A | B |\n|---|---|\n| 1 | 2 |\n\n- [x] done\n- [ ] todo\n");
    assert!(out.contains("<table>"), "{}", out);
    assert!(out.contains("done"), "{}", out);
}
