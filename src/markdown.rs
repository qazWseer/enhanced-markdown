//! Standard Markdown rendering (via pulldown-cmark) and math-span scanning.

use crate::parser::{code_ranges, display_math_ranges, is_escaped, is_in_ranges};
use pulldown_cmark::{html, Options, Parser};

/// Render a plain Markdown fragment to an HTML fragment.
pub fn markdown_to_html(text: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_HEADING_ATTRIBUTES);
    let parser = Parser::new_ext(text, options);
    let mut out = String::with_capacity(text.len() + 16);
    html::push_html(&mut out, parser);
    out
}

/// A math span found in source: `$$...$$` (display) or `$...$` (inline).
#[derive(Debug, Clone)]
pub struct MathSpan {
    pub start: usize,
    pub end: usize,
    pub display: bool,
    pub tex: String,
}

fn byte_at(s: &str, i: usize) -> Option<u8> {
    s.as_bytes().get(i).copied()
}

/// Find display and inline math spans outside fenced/inline code.
///
/// Inline rules (deliberately conservative to avoid currency false positives):
/// opening `$` must not be followed by whitespace and must not be preceded by
/// an alphanumeric; closing `$` must not be preceded by whitespace and must
/// not be followed by an alphanumeric; content stays on one line.
pub fn find_math_spans(s: &str) -> Vec<MathSpan> {
    let code = code_ranges(s);
    let mut spans: Vec<MathSpan> = display_math_ranges(s, &code)
        .into_iter()
        .map(|(a, b)| MathSpan {
            start: a,
            end: b,
            display: true,
            tex: s[a + 2..b - 2].to_string(),
        })
        .collect();

    let mut i = 0usize;
    while i < s.len() {
        if is_in_ranges(i, &code) || spans.iter().any(|sp| i >= sp.start && i < sp.end) {
            i += 1;
            continue;
        }
        if byte_at(s, i) == Some(b'$') && !is_escaped(s, i) {
            let prev_ok = match byte_at(s, i.wrapping_sub(1)) {
                None => true,
                Some(b) => !(b.is_ascii_alphanumeric() || b == b'$'),
            };
            let next = byte_at(s, i + 1);
            let next_ok = matches!(next, Some(b) if !b.is_ascii_whitespace() && b != b'$');
            if prev_ok && next_ok {
                // Find closing `$` on the same line.
                let mut j = i + 1;
                let mut found = None;
                while j < s.len() && byte_at(s, j) != Some(b'\n') {
                    if is_in_ranges(j, &code) {
                        break;
                    }
                    if byte_at(s, j) == Some(b'$') && !is_escaped(s, j) {
                        let prev_j = byte_at(s, j - 1);
                        let next_j = byte_at(s, j + 1);
                        let prev_ok_j = matches!(prev_j, Some(b) if !b.is_ascii_whitespace());
                        let next_ok_j = match next_j {
                            None => true,
                            Some(b) => !b.is_ascii_alphanumeric(),
                        };
                        if prev_ok_j && next_ok_j && j > i + 1 {
                            found = Some(j);
                            break;
                        }
                    }
                    j += 1;
                }
                if let Some(close) = found {
                    spans.push(MathSpan {
                        start: i,
                        end: close + 1,
                        display: false,
                        tex: s[i + 1..close].to_string(),
                    });
                    i = close + 1;
                    continue;
                }
            }
        }
        i += 1;
    }

    spans.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
    // Drop overlapping spans (an inline $...$ can end inside a $$...$$
    // display block in adversarial input); keep the earliest, widest one.
    let mut filtered: Vec<MathSpan> = Vec::with_capacity(spans.len());
    let mut last_end = 0usize;
    for sp in spans {
        if sp.start >= last_end {
            last_end = sp.end;
            filtered.push(sp);
        }
    }
    filtered
}
