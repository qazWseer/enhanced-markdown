//! Exporters to DOCX and EPUB.
//!
//! Both start from the rendered HTML fragment produced by the core and use
//! only the standard library plus the `zip` crate. They intentionally keep
//! the structure (headings, paragraphs, lists as text, code, tables) and
//! degrade interactive components to readable text.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 1..];
        let Some(semi) = after.find(';') else {
            out.push_str("&rest");
            break;
        };
        let entity = &after[..semi];
        let decoded: Option<String> = if let Some(num) = entity.strip_prefix("#x") {
            u32::from_str_radix(num, 16)
                .ok()
                .and_then(char::from_u32)
                .map(|c| c.to_string())
        } else if let Some(num) = entity.strip_prefix('#') {
            num.parse::<u32>()
                .ok()
                .and_then(char::from_u32)
                .map(|c| c.to_string())
        } else {
            match entity {
                "amp" => Some("&".into()),
                "lt" => Some("<".into()),
                "gt" => Some(">".into()),
                "quot" => Some("\"".into()),
                "apos" => Some("'".into()),
                "nbsp" => Some(" ".into()),
                _ => None,
            }
        };
        match decoded {
            Some(text) => out.push_str(&text),
            None => {
                out.push('&');
                out.push_str(entity);
                out.push(';');
            }
        }
        rest = &after[semi + 1..];
    }
    out.push_str(rest);
    out
}

fn collapse_ws(s: &str) -> String {
    // '\u{1}' marks an explicit <br> line break and survives collapsing.
    let mut out = String::with_capacity(s.len());
    let mut last_space = false;
    for c in s.chars() {
        if c == '\u{1}' {
            out.push(c);
            last_space = true;
        } else if c.is_whitespace() {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(c);
            last_space = false;
        }
    }
    out.trim().to_string()
}

#[derive(Debug, Clone)]
enum Block {
    Paragraph(String),
    Heading(u8, String),
    Code(String),
    Quote(String),
    TableRow(Vec<String>),
}

fn tag_name(tag_inner: &str) -> (String, bool) {
    let t = tag_inner.trim();
    let closing = t.starts_with('/');
    let rest = t.trim_start_matches('/');
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect::<String>()
        .to_ascii_lowercase();
    (name, closing)
}

fn attr_value(tag_inner: &str, attr: &str) -> Option<String> {
    let needle = format!("{}=\"", attr);
    let start = tag_inner.find(&needle)? + needle.len();
    let rest = &tag_inner[start..];
    let end = rest.find('"')?;
    Some(decode_entities(&rest[..end]))
}

#[allow(unused_assignments)]
fn html_to_blocks(html: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut cur = String::new();
    let mut in_pre = false;
    let mut pre_buf = String::new();
    let mut skip_tag: Option<String> = None;
    let mut quote_depth = 0usize;
    let mut heading_level: Option<u8> = None;
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut in_cell = false;

    macro_rules! flush_para {
        () => {
            let text = collapse_ws(&cur);
            if !text.is_empty() {
                let text = text.trim_start_matches('•').trim_start().to_string();
                if !text.is_empty() {
                    // A bullet line kept its marker in `cur` before trimming.
                    blocks.push(if quote_depth > 0 {
                        Block::Quote(text)
                    } else {
                        Block::Paragraph(text)
                    });
                }
            }
            cur = String::new();
        };
    }

    let mut rest = html;
    while let Some(lt) = rest.find('<') {
        let text = &rest[..lt];
        if skip_tag.is_none() {
            if in_pre {
                pre_buf.push_str(&decode_entities(text));
            } else if in_cell {
                cell.push_str(&decode_entities(text));
            } else {
                cur.push_str(&decode_entities(text));
            }
        }
        let after_lt = &rest[lt + 1..];
        let Some(gt_rel) = after_lt.find('>') else {
            break;
        };
        let inner = &after_lt[..gt_rel];
        rest = &after_lt[gt_rel + 1..];
        let (name, closing) = tag_name(inner);

        if let Some(skip) = &skip_tag {
            if closing && &name == skip {
                skip_tag = None;
            }
            continue;
        }
        match name.as_str() {
            "script" | "style" => {
                if !closing {
                    skip_tag = Some(name.clone());
                }
            }
            "pre" => {
                if closing {
                    for line in pre_buf.lines() {
                        blocks.push(Block::Code(line.to_string()));
                    }
                    pre_buf = String::new();
                    in_pre = false;
                } else {
                    flush_para!();
                    in_pre = true;
                }
            }
            "blockquote" => {
                flush_para!();
                if closing {
                    quote_depth = quote_depth.saturating_sub(1);
                } else {
                    quote_depth += 1;
                }
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let level: u8 = name[1..].parse().unwrap_or(1);
                if closing {
                    let text = collapse_ws(&cur);
                    cur = String::new();
                    if !text.is_empty() {
                        blocks.push(Block::Heading(level, text));
                    }
                    heading_level = None;
                } else {
                    flush_para!();
                    heading_level = Some(level);
                }
            }
            "p" | "div" | "section" | "article" | "aside" | "figure" | "figcaption" | "header"
            | "footer" | "main" | "details" | "summary" | "ul" | "ol" => {
                flush_para!();
            }
            "li" => {
                flush_para!();
                if !closing {
                    cur.push_str("• ");
                }
            }
            "tr" => {
                if closing {
                    if !row.is_empty() {
                        blocks.push(Block::TableRow(std::mem::take(&mut row)));
                    }
                } else {
                    row = Vec::new();
                }
            }
            "td" | "th" => {
                if closing {
                    row.push(collapse_ws(&cell));
                    cell = String::new();
                    in_cell = false;
                } else {
                    in_cell = true;
                    cell = String::new();
                }
            }
            "br" => {
                if in_pre {
                    pre_buf.push('\n');
                } else if !in_cell {
                    cur.push('\u{1}');
                }
            }
            "img" => {
                if !in_pre {
                    let label = attr_value(inner, "alt").unwrap_or_default();
                    let text = if label.is_empty() {
                        "[изображение]".to_string()
                    } else {
                        format!("[изображение: {}]", label)
                    };
                    if in_cell {
                        cell.push_str(&text);
                    } else {
                        cur.push_str(&text);
                    }
                }
            }
            "input" => {
                if inner.contains("checkbox") && !in_cell && !in_pre {
                    cur.push_str(if inner.contains("checked") {
                        "[x] "
                    } else {
                        "[ ] "
                    });
                }
            }
            _ => {}
        }
        let _ = heading_level;
    }
    if in_pre {
        for line in pre_buf.lines() {
            blocks.push(Block::Code(line.to_string()));
        }
    }
    flush_para!();
    blocks
}

fn runs_xml(text: &str) -> String {
    let mut out = String::new();
    for (i, part) in text.split('\u{1}').enumerate() {
        if i > 0 {
            out.push_str("<w:r><w:br/></w:r>");
        }
        if !part.is_empty() {
            out.push_str(&format!(
                "<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>",
                xml_escape(part)
            ));
        }
    }
    if out.is_empty() {
        out.push_str("<w:r><w:t></w:t></w:r>");
    }
    out
}

fn paragraph_xml(style: Option<&str>, text: &str) -> String {
    match style {
        Some(s) => format!(
            "<w:p><w:pPr><w:pStyle w:val=\"{}\"/></w:pPr>{}</w:p>",
            s,
            runs_xml(text)
        ),
        None => format!("<w:p>{}</w:p>", runs_xml(text)),
    }
}

/// Render an HTML fragment to a `.docx` byte stream (basic structure).
pub fn html_to_docx(html: &str, title: &str) -> Result<Vec<u8>, String> {
    let blocks = html_to_blocks(html);
    let mut body = String::new();
    let mut i = 0usize;
    while i < blocks.len() {
        match &blocks[i] {
            Block::Heading(level, text) => {
                body.push_str(&paragraph_xml(
                    Some(&format!("Heading{}", (*level).min(3))),
                    text,
                ));
                i += 1;
            }
            Block::Code(line) => {
                body.push_str(&paragraph_xml(Some("Code"), line));
                i += 1;
            }
            Block::Quote(text) => {
                body.push_str(&paragraph_xml(Some("Quote"), text));
                i += 1;
            }
            Block::Paragraph(text) => {
                if text.starts_with("•") {
                    body.push_str(&paragraph_xml(Some("ListBullet"), text));
                } else {
                    body.push_str(&paragraph_xml(None, text));
                }
                i += 1;
            }
            Block::TableRow(_) => {
                let mut rows: Vec<&Vec<String>> = Vec::new();
                while i < blocks.len() {
                    if let Block::TableRow(r) = &blocks[i] {
                        rows.push(r);
                        i += 1;
                    } else {
                        break;
                    }
                }
                body.push_str("<w:tbl><w:tblPr><w:tblBorders>");
                for edge in ["top", "left", "bottom", "right", "insideH", "insideV"] {
                    body.push_str(&format!(
                        "<w:{} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"B0B7C3\"/>",
                        edge
                    ));
                }
                body.push_str("</w:tblBorders></w:tblPr>");
                for (ri, row) in rows.iter().enumerate() {
                    body.push_str("<w:tr>");
                    for cell in row.iter() {
                        let shade = if ri == 0 {
                            "<w:shd w:val=\"clear\" w:fill=\"D9E2F3\"/>"
                        } else {
                            ""
                        };
                        body.push_str(&format!(
                            "<w:tc><w:tcPr>{}</w:tcPr>{}</w:tc>",
                            shade,
                            paragraph_xml(None, cell)
                        ));
                    }
                    body.push_str("</w:tr>");
                }
                body.push_str("</w:tbl>");
            }
        }
    }

    let document_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/></w:sectPr></w:body></w:document>",
        body
    );
    let styles_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/><w:rPr><w:b/><w:sz w:val=\"32\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Heading2\"><w:name w:val=\"heading 2\"/><w:basedOn w:val=\"Normal\"/><w:rPr><w:b/><w:sz w:val=\"28\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Heading3\"><w:name w:val=\"heading 3\"/><w:basedOn w:val=\"Normal\"/><w:rPr><w:b/><w:sz w:val=\"24\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"ListBullet\"><w:name w:val=\"List Bullet\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:ind w:left=\"420\"/></w:pPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Code\"><w:name w:val=\"Code\"/><w:basedOn w:val=\"Normal\"/><w:rPr><w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\"/><w:sz w:val=\"20\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Quote\"><w:name w:val=\"Quote\"/><w:basedOn w:val=\"Normal\"/><w:rPr><w:i/></w:rPr></w:style>\
</w:styles>";
    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/></Types>";
    let root_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>";
    let doc_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>";
    let core_props = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title></cp:coreProperties>",
        xml_escape(title)
    );

    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, content) in [
        ("[Content_Types].xml", content_types),
        ("_rels/.rels", root_rels),
        ("word/document.xml", document_xml.as_str()),
        ("word/styles.xml", styles_xml),
        ("word/_rels/document.xml.rels", doc_rels),
        ("docProps/core.xml", core_props.as_str()),
    ] {
        zip.start_file(name, opts).map_err(|e| e.to_string())?;
        zip.write_all(content.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    zip.finish()
        .map(|c| c.into_inner())
        .map_err(|e| e.to_string())
}

fn make_xhtml(body_html: &str) -> String {
    // Close void elements so the fragment is XML-well-formed enough for EPUB.
    let mut out = String::with_capacity(body_html.len() + 64);
    let mut rest = body_html;
    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..lt]);
        let after = &rest[lt + 1..];
        let Some(gt) = after.find('>') else {
            out.push_str(&rest[lt..]);
            break;
        };
        let inner = &after[..gt];
        let (name, closing) = tag_name(inner);
        let self_closing = inner.trim_end().ends_with('/');
        const VOID: [&str; 6] = ["img", "br", "hr", "input", "meta", "link"];
        if VOID.contains(&name.as_str()) && !closing && !self_closing {
            out.push_str(&format!("<{}/>", inner.trim_end()));
        } else {
            out.push_str(&format!("<{}>", inner));
        }
        rest = &after[gt + 1..];
    }
    out.push_str(rest);
    out
}

fn text_of_tag(html: &str, tag: &str) -> Option<String> {
    let open = format!("<{}", tag);
    let start = html.find(&open)?;
    let gt = html[start..].find('>')? + start + 1;
    let close = format!("</{}>", tag);
    let end = html[gt..].find(&close)? + gt;
    let inner = &html[gt..end];
    // strip nested tags crudely
    let mut text = String::new();
    let mut in_tag = false;
    for c in inner.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    Some(decode_entities(text.trim()))
}

/// Render an HTML fragment to an `.epub` byte stream (basic structure).
pub fn html_to_epub(html: &str, title: &str) -> Result<Vec<u8>, String> {
    // Split into chapters at <h1>.
    let mut starts: Vec<usize> = Vec::new();
    let mut search_from = 0usize;
    while let Some(pos) = html[search_from..].find("<h1") {
        starts.push(search_from + pos);
        search_from += pos + 3;
    }
    let mut chapters: Vec<String> = Vec::new();
    if starts.is_empty() || starts[0] > 0 {
        let end = if starts.is_empty() {
            html.len()
        } else {
            starts[0]
        };
        chapters.push(html[..end].to_string());
    }
    for (i, start) in starts.iter().enumerate() {
        let end = if i + 1 < starts.len() {
            starts[i + 1]
        } else {
            html.len()
        };
        chapters.push(html[*start..end].to_string());
    }
    if chapters.is_empty() {
        chapters.push(String::new());
    }

    let mut hasher = DefaultHasher::new();
    title.hash(&mut hasher);
    html.len().hash(&mut hasher);
    let uid = format!("urn:emd:{:016x}", hasher.finish());

    let mut manifest = String::new();
    let mut spine = String::new();
    let mut nav_items = String::new();
    let mut files: Vec<(String, String)> = Vec::new();
    for (i, chapter) in chapters.iter().enumerate() {
        let fname = format!("chapter{}.xhtml", i + 1);
        let label = text_of_tag(chapter, "h1")
            .or_else(|| text_of_tag(chapter, "h2"))
            .unwrap_or_else(|| format!("Глава {}", i + 1));
        let xhtml = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\"><head><title>{}</title></head><body>{}</body></html>",
            xml_escape(&label),
            make_xhtml(chapter)
        );
        manifest.push_str(&format!(
            "<item id=\"ch{}\" href=\"{}\" media-type=\"application/xhtml+xml\"/>",
            i + 1,
            fname
        ));
        spine.push_str(&format!("<itemref idref=\"ch{}\"/>", i + 1));
        nav_items.push_str(&format!(
            "<li><a href=\"{}\">{}</a></li>",
            fname,
            xml_escape(&label)
        ));
        files.push((format!("OEBPS/{}", fname), xhtml));
    }
    let nav = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\"><head><title>Содержание</title></head><body><nav epub:type=\"toc\"><h1>Содержание</h1><ol>{}</ol></nav></body></html>",
        nav_items
    );
    let opf = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" unique-identifier=\"bookid\" version=\"3.0\"><metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:identifier id=\"bookid\">{}</dc:identifier><dc:title>{}</dc:title><dc:language>ru</dc:language></metadata><manifest><item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>{}</manifest><spine toc=\"nav\">{}</spine></package>",
        xml_escape(&uid),
        xml_escape(title),
        manifest,
        spine
    );
    let container = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>";

    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    zip.start_file("mimetype", stored)
        .map_err(|e| e.to_string())?;
    zip.write_all(b"application/epub+zip")
        .map_err(|e| e.to_string())?;
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, content) in [
        ("META-INF/container.xml", container.to_string()),
        ("OEBPS/content.opf", opf),
        ("OEBPS/nav.xhtml", nav),
    ] {
        zip.start_file(name, deflated).map_err(|e| e.to_string())?;
        zip.write_all(content.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    for (name, content) in files {
        zip.start_file(name, deflated).map_err(|e| e.to_string())?;
        zip.write_all(content.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    zip.finish()
        .map(|c| c.into_inner())
        .map_err(|e| e.to_string())
}
