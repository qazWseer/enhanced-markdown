//! Built-in stylesheet and progressive-enhancement script.
//!
//! The markup produced by the renderer works without JavaScript (CSS-only
//! tabs/accordions via radio inputs and `<details>`). When `with_js` is
//! enabled, this small script is appended/inlined: it wires copy buttons and
//! lazily loads mermaid/KaTeX from a CDN to render diagrams/math client-side.

/// Default stylesheet for all built-in components.
pub const DEFAULT_CSS: &str = include_str!("../assets/style.css");
/// Progressive-enhancement script (copy buttons, mermaid/math client rendering).
pub const DEFAULT_JS: &str = include_str!("../assets/script.js");

/// Wrap an HTML fragment into a standalone document with the default assets.
pub fn wrap_standalone(fragment_html: &str, title: &str, with_js: bool) -> String {
    wrap_standalone_with_options(fragment_html, title, with_js, "light", false)
}

/// Same as [`wrap_standalone`], with theme choice and optional minification
/// of the inlined CSS/JS (conservative: comments and blank lines are removed,
/// code text itself is untouched).
pub fn wrap_standalone_with_options(
    fragment_html: &str,
    title: &str,
    with_js: bool,
    theme: &str,
    minify: bool,
) -> String {
    let theme = match theme {
        "dark" | "sepia" | "contrast" => theme,
        _ => "light",
    };
    let css = if minify {
        minify_css(DEFAULT_CSS)
    } else {
        DEFAULT_CSS.to_string()
    };
    let mut out = String::with_capacity(fragment_html.len() + css.len() + 512);
    out.push_str("<!DOCTYPE html>\n<html lang=\"ru\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str(&format!(
        "<title>{}</title>\n",
        crate::renderer::escape_html(title)
    ));
    out.push_str("<style>\n");
    out.push_str(&css);
    out.push_str("\n</style>\n</head>\n");
    out.push_str(&format!(
        "<body data-emd-theme=\"{}\">\n<main class=\"emd-document\">\n",
        theme
    ));
    out.push_str(fragment_html);
    out.push_str("\n</main>\n");
    if with_js {
        out.push_str("<script>\n");
        if minify {
            out.push_str(&minify_js(DEFAULT_JS));
        } else {
            out.push_str(DEFAULT_JS);
        }
        out.push_str("\n</script>\n");
    }
    out.push_str("</body>\n</html>\n");
    out
}

fn minify_css(css: &str) -> String {
    let mut no_comments = String::with_capacity(css.len());
    let mut rest = css;
    loop {
        match rest.find("/*") {
            Some(start) => {
                no_comments.push_str(&rest[..start]);
                match rest[start + 2..].find("*/") {
                    Some(end) => rest = &rest[start + 2 + end + 2..],
                    None => break,
                }
            }
            None => {
                no_comments.push_str(rest);
                break;
            }
        }
    }
    no_comments
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn minify_js(js: &str) -> String {
    js.lines()
        .filter(|line| {
            let t = line.trim();
            !t.is_empty() && !t.starts_with("//")
        })
        .collect::<Vec<_>>()
        .join("\n")
}
