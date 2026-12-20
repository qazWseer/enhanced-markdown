//! Tag scanning over Markdown source.
//!
//! The scanner is deliberately small and forgiving (HTML-like): it recognises
//! opening/closing/self-closing tags and skips regions where tags must not be
//! recognised (fenced code, inline code, HTML comments, display math).
//! Unknown (unregistered) tags are left alone so they pass through the
//! Markdown parser as raw HTML, exactly like in plain Markdown.

use crate::registry::Registry;
use crate::types::{AttrValue, Attributes};

/// An opening tag parsed at a byte offset in the source.
#[derive(Debug, Clone)]
pub struct OpenTag {
    pub name: String,
    pub attrs: Attributes,
    pub self_closing: bool,
    /// Byte offset of `<`.
    pub start: usize,
    /// Byte offset just after `>`.
    pub end: usize,
}

/// A full component occurrence: opening tag + inner content + closing tag.
#[derive(Debug, Clone)]
pub struct ParsedComponent {
    pub open: OpenTag,
    pub content_start: usize,
    pub content_end: usize,
    pub end: usize,
}

/// A direct child component found inside a container's raw content.
#[derive(Debug, Clone)]
pub struct ChildNode {
    pub name: String,
    pub attrs: Attributes,
    pub content: String,
    /// Byte offset of the child's opening `<` within the container content.
    pub tag_start: usize,
    /// Byte offset where the child's inner content starts.
    pub content_start: usize,
    /// Byte offset just after the child's closing tag.
    pub end: usize,
    pub self_closing: bool,
}

fn is_name_start(b: u8) -> bool {
    b.is_ascii_alphabetic()
}
fn is_name_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}
fn is_attr_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':' | b'.')
}

fn byte_at(s: &str, i: usize) -> Option<u8> {
    s.as_bytes().get(i).copied()
}

/// Parse an opening tag starting at `start` (which must point at `<`).
/// Returns `None` if the text at `start` is not a well-formed tag.
pub fn parse_open_tag(s: &str, start: usize) -> Option<OpenTag> {
    let bytes = s.as_bytes();
    if byte_at(s, start) != Some(b'<') {
        return None;
    }
    let mut i = start + 1;
    if !byte_at(s, i).map(is_name_start).unwrap_or(false) {
        return None;
    }
    let name_start = i;
    while byte_at(s, i).map(is_name_char).unwrap_or(false) {
        i += 1;
    }
    let name = s[name_start..i].to_ascii_lowercase();

    let mut attrs = Attributes::new();
    loop {
        // Skip whitespace (including newlines).
        while byte_at(s, i)
            .map(|b| b.is_ascii_whitespace())
            .unwrap_or(false)
        {
            i += 1;
        }
        match byte_at(s, i) {
            None => return None, // unterminated tag
            Some(b'>') => {
                return Some(OpenTag {
                    name,
                    attrs,
                    self_closing: false,
                    start,
                    end: i + 1,
                });
            }
            Some(b'/') => {
                let mut j = i + 1;
                while byte_at(s, j)
                    .map(|b| b.is_ascii_whitespace())
                    .unwrap_or(false)
                {
                    j += 1;
                }
                if byte_at(s, j) == Some(b'>') {
                    return Some(OpenTag {
                        name,
                        attrs,
                        self_closing: true,
                        start,
                        end: j + 1,
                    });
                }
                return None;
            }
            Some(_) => {
                // Attribute name.
                let a_start = i;
                while byte_at(s, i).map(is_attr_char).unwrap_or(false) {
                    i += 1;
                }
                if a_start == i {
                    return None;
                }
                let a_name = s[a_start..i].to_ascii_lowercase();
                while byte_at(s, i)
                    .map(|b| b.is_ascii_whitespace())
                    .unwrap_or(false)
                {
                    i += 1;
                }
                if byte_at(s, i) == Some(b'=') {
                    i += 1;
                    while byte_at(s, i)
                        .map(|b| b.is_ascii_whitespace())
                        .unwrap_or(false)
                    {
                        i += 1;
                    }
                    let value = match byte_at(s, i) {
                        Some(q @ (b'"' | b'\'')) => {
                            let v_start = i + 1;
                            let mut j = v_start;
                            while byte_at(s, j).map(|b| b != q).unwrap_or(false) {
                                j += 1;
                            }
                            if byte_at(s, j) != Some(q) {
                                return None; // unterminated quoted value
                            }
                            let v = s[v_start..j].to_string();
                            i = j + 1;
                            v
                        }
                        Some(_) => {
                            let v_start = i;
                            while let Some(b) = byte_at(s, i) {
                                if b.is_ascii_whitespace() || b == b'>' {
                                    break;
                                }
                                // Stop before `/>`.
                                if b == b'/' && byte_at(s, i + 1) == Some(b'>') {
                                    break;
                                }
                                i += 1;
                            }
                            s[v_start..i].to_string()
                        }
                        None => return None,
                    };
                    attrs.set(&a_name, AttrValue::Text(value));
                } else {
                    attrs.set(&a_name, AttrValue::Flag);
                }
            }
        }
        let _ = bytes;
    }
}

/// Parse a closing tag `</name>` starting at `start`.
pub fn parse_close_tag(s: &str, start: usize) -> Option<(String, usize)> {
    if byte_at(s, start) != Some(b'<') || byte_at(s, start + 1) != Some(b'/') {
        return None;
    }
    let mut i = start + 2;
    if !byte_at(s, i).map(is_name_start).unwrap_or(false) {
        return None;
    }
    let name_start = i;
    while byte_at(s, i).map(is_name_char).unwrap_or(false) {
        i += 1;
    }
    let name = s[name_start..i].to_ascii_lowercase();
    while byte_at(s, i)
        .map(|b| b.is_ascii_whitespace())
        .unwrap_or(false)
    {
        i += 1;
    }
    if byte_at(s, i) == Some(b'>') {
        Some((name, i + 1))
    } else {
        None
    }
}

fn run_length(s: &str, mut i: usize, ch: u8) -> usize {
    let start = i;
    while byte_at(s, i) == Some(ch) {
        i += 1;
    }
    i - start
}

/// If a fenced code block starts at line beginning `pos`, return
/// `(fence_char, fence_len, after_opening_line)`.
fn fence_opening(s: &str, pos: usize) -> Option<(u8, usize, usize)> {
    if pos != 0 && byte_at(s, pos - 1) != Some(b'\n') {
        return None;
    }
    let mut i = pos;
    let mut spaces = 0;
    while byte_at(s, i) == Some(b' ') && spaces < 4 {
        i += 1;
        spaces += 1;
    }
    let ch = byte_at(s, i)?;
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let len = run_length(s, i, ch);
    if len < 3 {
        return None;
    }
    // Info string: for backtick fences it must not contain backticks.
    let mut j = i + len;
    while let Some(b) = byte_at(s, j) {
        if b == b'\n' {
            break;
        }
        if ch == b'`' && b == b'`' {
            return None;
        }
        j += 1;
    }
    let after = if byte_at(s, j) == Some(b'\n') {
        j + 1
    } else {
        j
    };
    Some((ch, len, after))
}

fn fence_closing_end(s: &str, mut pos: usize, ch: u8, min_len: usize) -> usize {
    // pos is at a line start; scan line by line for a closing fence.
    while pos < s.len() {
        let line_start = pos;
        let mut i = pos;
        let mut spaces = 0;
        while byte_at(s, i) == Some(b' ') && spaces < 4 {
            i += 1;
            spaces += 1;
        }
        let len = run_length(s, i, ch);
        let mut j = i + len;
        let mut only_ws = true;
        while let Some(b) = byte_at(s, j) {
            if b == b'\n' {
                break;
            }
            if !b.is_ascii_whitespace() {
                only_ws = false;
            }
            j += 1;
        }
        let line_end = if byte_at(s, j) == Some(b'\n') {
            j + 1
        } else {
            j
        };
        if len >= min_len && only_ws {
            return line_end;
        }
        pos = line_end;
        if line_start == pos {
            break;
        }
    }
    s.len()
}

/// Ranges where tag/math recognition must be skipped: fenced code, inline
/// code spans, and HTML comments.
pub fn code_ranges(s: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut i = 0usize;
    while i < s.len() {
        if let Some((ch, len, after)) = fence_opening(s, i) {
            let end = fence_closing_end(s, after, ch, len);
            ranges.push((i, end));
            i = end;
            continue;
        }
        if byte_at(s, i) == Some(b'`') {
            let n = run_length(s, i, b'`');
            // Find a closing run of exactly the same length.
            let mut j = i + n;
            let mut found = None;
            while j < s.len() {
                if byte_at(s, j) == Some(b'`') {
                    let m = run_length(s, j, b'`');
                    if m == n {
                        found = Some(j + m);
                        break;
                    }
                    j += m;
                } else {
                    j += 1;
                }
            }
            match found {
                Some(end) => {
                    ranges.push((i, end));
                    i = end;
                }
                None => {
                    i += n;
                }
            }
            continue;
        }
        if byte_at(s, i) == Some(b'<')
            && byte_at(s, i + 1) == Some(b'-')
            && byte_at(s, i + 2) == Some(b'-')
            && byte_at(s, i + 3) == Some(b'-')
        {
            match s.get(i + 4..).and_then(|rest| rest.find("-->")) {
                Some(off) => {
                    let end = i + 4 + off + 3;
                    ranges.push((i, end));
                    i = end;
                }
                None => {
                    ranges.push((i, s.len()));
                    break;
                }
            }
            continue;
        }
        i += 1;
    }
    ranges
}

/// Display-math ranges `$$ ... $$` outside code ranges.
pub fn display_math_ranges(s: &str, code: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut i = 0usize;
    while i + 1 < s.len() {
        if is_in_ranges(i, code) {
            i += 1;
            continue;
        }
        if byte_at(s, i) == Some(b'$') && byte_at(s, i + 1) == Some(b'$') && !is_escaped(s, i) {
            match s[i + 2..].find("$$") {
                Some(off) => {
                    let close = i + 2 + off;
                    if close > i + 2 {
                        ranges.push((i, close + 2));
                        i = close + 2;
                        continue;
                    }
                }
                None => break,
            }
        }
        i += 1;
    }
    ranges
}

/// All ranges where component-tag recognition is skipped.
pub fn protected_ranges(s: &str) -> Vec<(usize, usize)> {
    let mut v = code_ranges(s);
    v.extend(display_math_ranges(s, &v));
    v.sort_unstable();
    v
}

pub fn is_in_ranges(pos: usize, ranges: &[(usize, usize)]) -> bool {
    ranges.iter().any(|&(a, b)| pos >= a && pos < b)
}

/// True if the byte at `pos` is escaped by an odd number of backslashes.
pub fn is_escaped(s: &str, pos: usize) -> bool {
    let bytes = s.as_bytes();
    let mut count = 0usize;
    let mut i = pos;
    while i > 0 {
        i -= 1;
        if bytes[i] == b'\\' {
            count += 1;
        } else {
            break;
        }
    }
    count % 2 == 1
}

/// Find the next opening tag at or after `from` whose name is registered.
pub fn find_next_component(s: &str, from: usize, registry: &Registry) -> Option<OpenTag> {
    let protected = protected_ranges(s);
    find_next_component_with_protected(s, from, registry, &protected)
}

/// Same as [`find_next_component`], reusing already-computed protected ranges
/// (avoids quadratic rescanning on large documents).
pub fn find_next_component_with_protected(
    s: &str,
    from: usize,
    registry: &Registry,
    protected: &[(usize, usize)],
) -> Option<OpenTag> {
    let mut i = from;
    while i < s.len() {
        if byte_at(s, i) == Some(b'<') && !is_in_ranges(i, &protected) && !is_escaped(s, i) {
            if let Some(tag) = parse_open_tag(s, i) {
                if registry.contains(&tag.name) {
                    return Some(tag);
                }
                // Unregistered tag: skip over it (its quoted attributes may
                // contain `<` sequences that are not tags).
                i = tag.end;
                continue;
            }
        }
        i += 1;
    }
    None
}

/// Find the matching closing tag for `name`, counting nested same-name tags.
/// Returns `(content_end, after_close)`.
pub fn find_matching_close(
    s: &str,
    content_start: usize,
    name: &str,
    protected: &[(usize, usize)],
) -> Option<(usize, usize)> {
    let mut depth: usize = 1;
    let mut i = content_start;
    while i < s.len() {
        if byte_at(s, i) == Some(b'<') && !is_in_ranges(i, protected) && !is_escaped(s, i) {
            if let Some((close_name, end)) = parse_close_tag(s, i) {
                if close_name == name {
                    depth -= 1;
                    if depth == 0 {
                        return Some((i, end));
                    }
                }
                i = end;
                continue;
            }
            if let Some(tag) = parse_open_tag(s, i) {
                if tag.name == name && !tag.self_closing {
                    depth += 1;
                }
                i = tag.end;
                continue;
            }
        }
        i += 1;
    }
    None
}

/// Resolve a full component occurrence for an already-found opening tag.
pub fn resolve_component(
    s: &str,
    open: OpenTag,
    protected: &[(usize, usize)],
) -> Option<ParsedComponent> {
    if open.self_closing {
        let end = open.end;
        return Some(ParsedComponent {
            content_start: end,
            content_end: end,
            end,
            open,
        });
    }
    let (content_end, end) = find_matching_close(s, open.end, &open.name, protected)?;
    Some(ParsedComponent {
        content_start: open.end,
        content_end,
        end,
        open,
    })
}

/// Split raw container content into its direct child components.
pub fn split_children(raw: &str, registry: &Registry) -> Vec<ChildNode> {
    let protected = protected_ranges(raw);
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < raw.len() {
        let Some(open) = find_next_component_with_protected(raw, pos, registry, &protected) else {
            break;
        };
        match resolve_component(raw, open.clone(), &protected) {
            Some(parsed) => {
                out.push(ChildNode {
                    name: open.name.clone(),
                    attrs: open.attrs.clone(),
                    content: raw[parsed.content_start..parsed.content_end].to_string(),
                    tag_start: open.start,
                    content_start: parsed.content_start,
                    end: parsed.end,
                    self_closing: open.self_closing,
                });
                pos = parsed.end;
            }
            None => {
                pos = open.end.max(open.start + 1);
            }
        }
    }
    out
}
