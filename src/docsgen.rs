//! Static documentation site generator (`emd docs`).
//!
//! Sources are ordinary enhanced-Markdown pages plus the component schemas
//! in code. For every registered tag the generator emits a page with its
//! description, attribute table and a live example (source + rendered
//! result side by side). Manual pages keep their relative structure;
//! internal `.md` links are rewritten to `.html`.

use std::collections::HashMap;
use std::path::{Component as PathComponent, Path, PathBuf};

use serde_json::json;

use crate::assets::{DEFAULT_CSS, DEFAULT_JS};
use crate::registry::Registry;
use crate::renderer::{
    add_heading_ids, collect_headings, escape_attr, escape_html, parse_frontmatter, slugify,
    Engine, HeadingInfo,
};
use crate::types::{AttrSpec, AttrType, Component, ContentMode, Diagnostic};

/// Options for [`generate_docs_with_registry`].
#[derive(Debug, Clone)]
pub struct DocsOptions {
    pub title: Option<String>,
    pub theme: String,
    pub with_js: bool,
    pub strict: bool,
    pub clean: bool,
    pub variables: HashMap<String, String>,
}

impl Default for DocsOptions {
    fn default() -> Self {
        Self {
            title: None,
            theme: "light".to_string(),
            with_js: true,
            strict: false,
            clean: false,
            variables: HashMap::new(),
        }
    }
}

/// What the generator produced.
#[derive(Debug, Default)]
pub struct DocsReport {
    /// Manual (and generated home) pages written, relative to output.
    pub pages: Vec<PathBuf>,
    /// Per-tag pages written, relative to output.
    pub tag_pages: Vec<PathBuf>,
    /// Copied static asset files, relative to output.
    pub assets: Vec<PathBuf>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, PartialEq)]
enum PageKind {
    Manual,
    GeneratedHome,
    TagIndex,
    Tag(String),
}

#[derive(Debug, Clone)]
struct PageInfo {
    rel_output: PathBuf,
    title: String,
    kind: PageKind,
    headings: Vec<HeadingInfo>,
}

struct RenderedPage {
    info: PageInfo,
    content_html: String,
}

fn normalize_absolute(path: &Path) -> PathBuf {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    let mut out = PathBuf::new();
    for comp in abs.components() {
        match comp {
            PathComponent::CurDir => {}
            PathComponent::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn rel_posix(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn rel_link(from_rel: &Path, to_rel: &Path) -> String {
    let from_dir: Vec<String> = from_rel
        .parent()
        .map(|p| {
            p.components()
                .filter_map(|c| match c {
                    PathComponent::Normal(s) => Some(s.to_string_lossy().into_owned()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    let to_parts: Vec<String> = to_rel
        .components()
        .filter_map(|c| match c {
            PathComponent::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    let mut common = 0usize;
    while common < from_dir.len() && common < to_parts.len() && from_dir[common] == to_parts[common]
    {
        common += 1;
    }
    let mut parts: Vec<String> = Vec::new();
    for _ in common..from_dir.len() {
        parts.push("..".to_string());
    }
    parts.extend(to_parts[common..].iter().cloned());
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

fn root_prefix(from_rel: &Path) -> String {
    let depth = from_rel
        .parent()
        .map(|p| {
            p.components()
                .filter(|c| matches!(c, PathComponent::Normal(_)))
                .count()
        })
        .unwrap_or(0);
    "../".repeat(depth)
}

fn title_from_text(text: &str, fallback: &str) -> String {
    for line in text.lines() {
        let trimmed = line.trim_start_matches('#').trim();
        if line.starts_with('#') && !trimmed.is_empty() {
            return trimmed.trim_end_matches('#').trim().to_string();
        }
    }
    fallback.to_string()
}

fn mode_label_ru(mode: ContentMode) -> &'static str {
    match mode {
        ContentMode::Markdown => "Markdown внутри",
        ContentMode::Raw => "сырой текст без разбора",
        ContentMode::Plain => "только текст",
        ContentMode::Leaf => "без содержимого",
    }
}

fn example_value_for(spec: &AttrSpec) -> String {
    if let Some(def) = &spec.default {
        return def.clone();
    }
    match &spec.ty {
        AttrType::Integer => "1".to_string(),
        AttrType::Number => "1.5".to_string(),
        AttrType::Bool => "true".to_string(),
        AttrType::Url => "https://example.com".to_string(),
        AttrType::Date => "2026-12-20".to_string(),
        AttrType::Enum(values) => values.first().cloned().unwrap_or_default(),
        AttrType::List(inner) => {
            let inner_spec = AttrSpec {
                name: spec.name.clone(),
                ty: (**inner).clone(),
                required: false,
                default: None,
                min: None,
                max: None,
            };
            format!(
                "{},{}",
                example_value_for(&inner_spec),
                example_value_for(&inner_spec)
            )
        }
        AttrType::Text => match spec.name.as_str() {
            "title" => "Пример".to_string(),
            "label" => "Метка".to_string(),
            "text" => "текст".to_string(),
            "name" => "Пример".to_string(),
            "path" => "/example".to_string(),
            "id" => "example".to_string(),
            "hash" => "a1b2c3".to_string(),
            "time" => "00:32".to_string(),
            "amount" => "1".to_string(),
            "answer" => "да".to_string(),
            "value" => "значение".to_string(),
            _ => "пример".to_string(),
        },
    }
}

fn synthetic_example(tag: &str, comp: &std::sync::Arc<dyn Component>) -> String {
    let mut attrs = String::new();
    for spec in comp.schema() {
        if spec.required {
            attrs.push_str(&format!(
                " {}=\"{}\"",
                spec.name,
                escape_attr(&example_value_for(&spec))
            ));
        }
    }
    match comp.content_mode() {
        ContentMode::Leaf => format!("<{}{} />", tag, attrs),
        _ => format!("<{}{}>пример текста</{}>", tag, attrs, tag),
    }
}

fn description_for(tag: &str, comp: &std::sync::Arc<dyn Component>) -> String {
    if let Some(d) = crate::tagdocs::description(tag) {
        return d.to_string();
    }
    let own = comp.description();
    if !own.is_empty() {
        return own.to_string();
    }
    format!(
        "Встроенный элемент `<{}>`: {}.",
        tag,
        mode_label_ru(comp.content_mode()).to_lowercase()
    )
}

fn example_for(tag: &str, comp: &std::sync::Arc<dyn Component>) -> String {
    if let Some(ex) = crate::tagdocs::example(tag) {
        return ex.to_string();
    }
    let own = comp.example();
    if !own.is_empty() {
        return own.to_string();
    }
    synthetic_example(tag, comp)
}

fn rewrite_md_links(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(pos) = rest.find("href=\"") {
        out.push_str(&rest[..pos + 6]);
        let after = &rest[pos + 6..];
        let Some(end) = after.find('"') else {
            out.push_str(after);
            return out;
        };
        let href = &after[..end];
        let (path_part, fragment) = match href.split_once('#') {
            Some((p, f)) => (p, Some(f)),
            None => (href, None),
        };
        let rewritten = if path_part.ends_with(".md") || path_part.ends_with(".markdown") {
            let stem = path_part
                .rsplit_once('.')
                .map(|(s, _)| s)
                .unwrap_or(path_part);
            format!("{}.html", stem)
        } else {
            path_part.to_string()
        };
        out.push_str(&rewritten);
        if let Some(f) = fragment {
            out.push('#');
            out.push_str(f);
        }
        out.push('"');
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn strip_html(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

const DOCS_CSS: &str = r#"
body{background:#f4f3f1;color:#292524;font-family:"Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;font-size:15px}
.docs-header{position:sticky;top:0;z-index:50;display:flex;align-items:center;gap:1rem;flex-wrap:wrap;padding:.5rem 1rem;background:#f4f3f1;color:#292524;border-bottom:1px solid #ddd9d2}
.docs-header a{color:#292524;text-decoration:none}
.docs-brand{font-weight:650;font-size:.98rem;display:inline-flex;gap:.5rem;align-items:center}
.docs-brand-badge{display:inline-flex;width:1.55rem;height:1.55rem;border-radius:6px;background:#0f766e;color:#fff;align-items:center;justify-content:center;font-weight:700;font-size:.85rem}
.docs-search{margin-left:auto;position:relative;min-width:min(22rem,100%)}
.docs-search input{width:100%;padding:.38rem .65rem;border-radius:7px;border:1px solid #cfcbc4;background:#fff;color:#292524;font:inherit;font-size:.92rem}
.docs-search-results{position:absolute;right:0;top:calc(100% + .35rem);width:min(26rem,92vw);background:#fff;color:#292524;border:1px solid #cfcbc4;border-radius:9px;box-shadow:0 8px 24px rgba(41,37,36,.14);padding:.35rem;max-height:22rem;overflow:auto}
.docs-search-results a{display:block;padding:.45rem .6rem;border-radius:6px;color:#292524;text-decoration:none}
.docs-search-results a:hover{background:#e3f0ee}
.docs-search-results small{display:block;color:#78716c;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.docs-layout{display:grid;grid-template-columns:16.5rem minmax(0,1fr) 13.5rem;gap:1.25rem;max-width:88rem;margin:0 auto;padding:1.25rem;align-items:start}
.docs-sidebar{position:sticky;top:4.2rem;font-size:.92rem;max-height:calc(100vh - 5.5rem);overflow:auto}
.docs-sidebar h3{font-size:.8rem;font-weight:650;color:#78716c;margin:1rem 0 .4rem}
.docs-sidebar ul{list-style:none;margin:0;padding:0}
.docs-sidebar li{margin:.15rem 0}
.docs-sidebar a{color:inherit;text-decoration:none;display:block;padding:.22rem .45rem;border-radius:6px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.docs-sidebar a:hover{background:#e7e5e4}
.docs-sidebar a.is-current{background:#e3f0ee;font-weight:650;color:#115e59}
.docs-sidebar details summary{cursor:pointer;font-weight:650;padding:.25rem .45rem}
.docs-main{min-width:0}
.docs-article{background:#fff;border:1px solid #ddd9d2;border-radius:6px;padding:1.3rem 1.5rem}
.docs-toc{position:sticky;top:4.2rem;font-size:.88rem;max-height:calc(100vh - 5.5rem);overflow:auto}
.docs-toc h3{font-size:.8rem;font-weight:650;color:#78716c;margin:.2rem 0 .4rem}
.docs-toc ol{margin:0;padding-left:1.15rem}
.docs-toc li{margin:.2rem 0}
.docs-toc a{color:inherit;text-decoration:none}
.docs-toc a:hover{text-decoration:underline}
.docs-prevnext{display:flex;justify-content:space-between;gap:1rem;margin-top:1rem}
.docs-prevnext a{border:1px solid #ddd9d2;background:#fff;border-radius:9px;padding:.55rem .85rem;text-decoration:none;color:inherit;max-width:48%}
.docs-prevnext span{display:block;font-size:.75rem;color:#78716c}
.docs-example{border:1px solid #ddd9d2;border-radius:9px;overflow:hidden;margin:1rem 0}
.docs-example figcaption{background:#f5f4f2;font-weight:650;padding:.45rem .8rem;font-size:.85rem}
.docs-example pre{margin:0;background:#0f172a;color:#e2e8f0;padding:.9rem 1rem;overflow-x:auto}
.docs-example__result{padding:.4rem 1rem 1rem}
.docs-example__result>:first-child{margin-top:.6rem}
.docs-tag-table{width:100%}
.docs-footer{max-width:88rem;margin:0 auto;padding:0 1.25rem 2rem;color:#78716c;font-size:.88rem}
body[data-emd-theme="dark"]{background:#1c1917;color:#e7e5e4}
body[data-emd-theme="dark"] .docs-header{background:#1c1917;color:#e7e5e4;border-bottom-color:#44403c}
body[data-emd-theme="dark"] .docs-header a{color:#e7e5e4}
body[data-emd-theme="dark"] .docs-search input{background:#292524;border-color:#44403c;color:#e7e5e4}
body[data-emd-theme="dark"] .docs-article{background:#292524;border-color:#44403c;color:#e7e5e4}
body[data-emd-theme="dark"] .docs-sidebar a:hover{background:#292524}
body[data-emd-theme="dark"] .docs-sidebar a.is-current{background:#134e4a;color:#ccfbf1}
body[data-emd-theme="dark"] .docs-prevnext a{background:#292524;border-color:#44403c;color:#e7e5e4}
body[data-emd-theme="sepia"]{background:#efe6cf}
body[data-emd-theme="sepia"] .docs-article{background:#fffaf0;border-color:#d9c9a3}
body[data-emd-theme="contrast"]{background:#000}
body[data-emd-theme="contrast"] .docs-article{background:#000;border-color:#fff;color:#fff}
body[data-emd-theme="contrast"] .docs-sidebar a.is-current{background:#facc15;color:#000}
body[data-emd-theme="dark"] .docs-search-results{background:#292524;color:#e7e5e4;border-color:#44403c}
body[data-emd-theme="dark"] .docs-search-results a{color:#e7e5e4}
body[data-emd-theme="dark"] .docs-search-results a:hover{background:#3a3632}
body[data-emd-theme="dark"] .docs-example figcaption{background:#292524}
body[data-emd-theme="sepia"] .docs-header{background:#efe6cf;border-bottom-color:#d9c9a3}
body[data-emd-theme="sepia"] .docs-search input{background:#fffbf0;border-color:#c9b78d}
body[data-emd-theme="contrast"] .docs-header{background:#000;color:#fff;border-bottom-color:#fff}
body[data-emd-theme="contrast"] .docs-header a{color:#fff}
body[data-emd-theme="contrast"] .docs-search input{background:#000;border-color:#fff;color:#fff}
body[data-emd-theme="contrast"] .docs-search-results{background:#000;color:#fff;border-color:#fff}
body[data-emd-theme="contrast"] .docs-search-results a{color:#fff}
body[data-emd-theme="contrast"] .docs-prevnext a{background:#000;border-color:#fff;color:#fff}
@media (max-width:980px){.docs-layout{grid-template-columns:1fr}.docs-sidebar{position:static;max-height:none;border:1px solid #ddd9d2;border-radius:10px;padding:.8rem 1rem;background:#fff}.docs-toc{display:none}body[data-emd-theme="dark"] .docs-sidebar{background:#292524;border-color:#44403c}}
"#;

const DOCS_SEARCH_JS: &str = r#"
(function(){
  var input=document.getElementById('docsSearchInput');
  var box=document.getElementById('docsSearchResults');
  if(!input||!box||!window.EMD_SEARCH_INDEX) return;
  var base=input.getAttribute('data-search-base')||'';
  function render(items){
    box.replaceChildren();
    if(!items.length){box.hidden=true;return;}
    box.hidden=false;
    items.slice(0,8).forEach(function(e){
      var a=document.createElement('a');
      a.href=base+e.url;
      var t=document.createElement('strong'); t.textContent=e.title;
      var s=document.createElement('small'); s.textContent=e.text.slice(0,140);
      a.appendChild(t); a.appendChild(s); box.appendChild(a);
    });
  }
  input.addEventListener('input',function(){
    var q=input.value.trim().toLowerCase();
    if(q.length<2){box.hidden=true;return;}
    var words=q.split(/\s+/);
    var scored=window.EMD_SEARCH_INDEX.map(function(e){
      var hay=(e.title+' '+e.headings+' '+e.text).toLowerCase();
      var score=0;
      words.forEach(function(w){ if(e.title.toLowerCase().indexOf(w)>=0) score+=3; if(hay.indexOf(w)>=0) score+=1; });
      return {e:e,score:score};
    }).filter(function(x){return x.score>0;}).sort(function(a,b){return b.score-a.score;});
    render(scored.map(function(x){return x.e;}));
  });
  input.addEventListener('keydown',function(e){
    if(e.key==='Enter'){var first=box.querySelector('a'); if(first) window.location.href=first.href;}
    if(e.key==='Escape'){box.hidden=true;}
  });
  document.addEventListener('click',function(e){ if(!box.contains(e.target)&&e.target!==input) box.hidden=true; });
  document.addEventListener('keydown',function(e){
    if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='k'){e.preventDefault();input.focus();input.select();}
  });
})();
"#;

fn rel_link_str(from: &Path, to: &Path) -> String {
    rel_link(from, to)
}

fn wrap_page(
    page_title: &str,
    project_title: &str,
    current_rel: &Path,
    nav_pages: &[(String, PathBuf)],
    tag_links: &[(String, PathBuf)],
    headings: &[HeadingInfo],
    content_html: &str,
    prev_next: Option<((String, PathBuf), (String, PathBuf))>,
    options: &DocsOptions,
) -> String {
    let theme = match options.theme.as_str() {
        "dark" | "sepia" | "contrast" => options.theme.clone(),
        _ => "light".to_string(),
    };
    let search_base = root_prefix(current_rel);
    let search_src = format!("{}search-index.js", search_base);

    let mut nav_html = String::from("<h3>Разделы</h3><ul>");
    for (label, rel) in nav_pages {
        let href = rel_link_str(current_rel, rel);
        let current = *rel == current_rel;
        nav_html.push_str(&format!(
            "<li><a href=\"{}\"{}>{}</a></li>",
            escape_attr(&href),
            if current {
                " class=\"is-current\" aria-current=\"page\""
            } else {
                ""
            },
            escape_html(label)
        ));
    }
    nav_html.push_str("</ul><details open><summary>Теги</summary><ul>");
    for (label, rel) in tag_links {
        let href = rel_link_str(current_rel, rel);
        let current = *rel == current_rel;
        nav_html.push_str(&format!(
            "<li><a href=\"{}\"{}>{}</a></li>",
            escape_attr(&href),
            if current {
                " class=\"is-current\" aria-current=\"page\""
            } else {
                ""
            },
            escape_html(label)
        ));
    }
    nav_html.push_str("</ul></details>");

    let toc_html = if headings.len() > 1 {
        let mut s = String::from("<h3>На этой странице</h3><ol>");
        for h in headings.iter().filter(|h| h.level >= 2) {
            s.push_str(&format!(
                "<li><a href=\"#{}\">{}</a></li>",
                escape_attr(&h.id),
                escape_html(&h.text)
            ));
        }
        s.push_str("</ol>");
        s
    } else {
        String::new()
    };

    let prev_next_html = match prev_next {
        Some(((plabel, prel), (nlabel, nrel))) => format!(
            "<nav class=\"docs-prevnext\" aria-label=\"Навигация по страницам\"><a href=\"{}\"><span>Назад</span>{}</a><a href=\"{}\"><span>Вперёд</span>{}</a></nav>",
            escape_attr(&rel_link_str(current_rel, &prel)),
            escape_html(&plabel),
            escape_attr(&rel_link_str(current_rel, &nrel)),
            escape_html(&nlabel)
        ),
        None => String::new(),
    };

    let home_rel = PathBuf::from("index.html");
    let home_href = rel_link_str(current_rel, &home_rel);

    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"ru\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str(&format!(
        "<title>{} · {}</title>\n",
        escape_html(page_title),
        escape_html(project_title)
    ));
    out.push_str("<style>\n");
    out.push_str(DEFAULT_CSS);
    out.push_str(DOCS_CSS);
    out.push_str("\n</style>\n</head>\n");
    out.push_str(&format!(
        "<body data-emd-theme=\"{}\">\n",
        escape_attr(&theme)
    ));
    out.push_str("<header class=\"docs-header\">\n");
    out.push_str(&format!(
        "<a class=\"docs-brand\" href=\"{}\"><span class=\"docs-brand-badge\">E</span>{}</a>\n",
        escape_attr(&home_href),
        escape_html(project_title)
    ));
    out.push_str(&format!(
        "<div class=\"docs-search\"><input id=\"docsSearchInput\" type=\"search\" placeholder=\"Поиск по документации… (Ctrl+K)\" aria-label=\"Поиск по документации\" data-search-base=\"{}\"><div id=\"docsSearchResults\" class=\"docs-search-results\" hidden></div></div>\n",
        escape_attr(&search_base)
    ));
    out.push_str("</header>\n");
    out.push_str("<div class=\"docs-layout\">\n");
    out.push_str(&format!(
        "<aside class=\"docs-sidebar\"><nav aria-label=\"Документация\">{}</nav></aside>\n",
        nav_html
    ));
    out.push_str("<main class=\"docs-main\"><article class=\"emd-document docs-article\">");
    out.push_str(content_html);
    out.push_str(&prev_next_html);
    out.push_str("</article></main>\n");
    if toc_html.is_empty() {
        out.push_str("<aside class=\"docs-toc\"></aside>\n");
    } else {
        out.push_str(&format!(
            "<aside class=\"docs-toc\"><nav aria-label=\"На этой странице\">{}</nav></aside>\n",
            toc_html
        ));
    }
    out.push_str("</div>\n");
    out.push_str("<footer class=\"docs-footer\">Собрано генератором документации enhanced-markdown.</footer>\n");
    out.push_str(&format!(
        "<script src=\"{}\"></script>\n",
        escape_attr(&search_src)
    ));
    if options.with_js {
        out.push_str("<script>\n");
        out.push_str(DEFAULT_JS);
        out.push_str("\n</script>\n");
    }
    out.push_str("<script>\n");
    out.push_str(DOCS_SEARCH_JS);
    out.push_str("\n</script>\n</body>\n</html>\n");
    out
}

fn discover_manual_pages(input_root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![input_root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if path.is_dir() {
                if !name.starts_with('.') && !name.starts_with('_') {
                    stack.push(path);
                }
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| matches!(e.to_ascii_lowercase().as_str(), "md" | "markdown"))
                .unwrap_or(false)
            {
                if let Ok(rel) = path.strip_prefix(input_root) {
                    out.push(rel.to_path_buf());
                }
            }
        }
    }
    out.sort();
    out
}

fn copy_assets(
    input_root: &Path,
    output_root: &Path,
    report: &mut DocsReport,
) -> Result<(), String> {
    let mut stack = vec![input_root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if path.is_dir() {
                if !name.starts_with('.') {
                    stack.push(path);
                }
            } else {
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if ext == "md" || ext == "markdown" {
                    continue;
                }
                if let Ok(rel) = path.strip_prefix(input_root) {
                    let dest = output_root.join(rel);
                    if let Some(parent) = dest.parent() {
                        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                    }
                    std::fs::copy(&path, &dest)
                        .map_err(|e| format!("cannot copy asset {}: {}", path.display(), e))?;
                    report.assets.push(rel.to_path_buf());
                }
            }
        }
    }
    Ok(())
}

fn page_rank(rel: &Path) -> (usize, String) {
    let stem = rel
        .file_stem()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let parent_count = rel.parent().map(|p| p.components().count()).unwrap_or(0);
    let preferred = match stem.as_str() {
        "index" if parent_count == 0 => 0,
        "install" => 1,
        "syntax" => 2,
        "tags" => 3,
        "custom" => 4,
        "desktop" => 5,
        "vscode" => 6,
        "cli" => 7,
        _ => 50,
    };
    (preferred, rel_posix(rel))
}

fn render_with(
    registry: &Registry,
    source: &str,
    base_dir: PathBuf,
    options: &DocsOptions,
) -> (String, Vec<Diagnostic>) {
    let engine = Engine::with_registry(
        registry.clone(),
        crate::renderer::RenderOptions {
            standalone: false,
            with_js: false,
            theme: options.theme.clone(),
            variables: options.variables.clone(),
            base_dir: Some(base_dir),
            allow_include: true,
            ..crate::renderer::RenderOptions::default()
        },
    );
    let result = engine.render(source);
    (rewrite_md_links(&result.html), result.diagnostics)
}

fn prefixed(diags: Vec<Diagnostic>, prefix: &str) -> Vec<Diagnostic> {
    diags
        .into_iter()
        .map(|mut d| {
            d.message = format!("{}: {}", prefix, d.message);
            d
        })
        .collect()
}

/// Generate a documentation site with the default built-in registry.
pub fn generate_docs(input_dir: &Path, output_dir: &Path) -> Result<DocsReport, String> {
    generate_docs_with_registry(
        input_dir,
        output_dir,
        &Registry::with_builtins(),
        DocsOptions::default(),
    )
}

/// Canonicalize the longest existing ancestor of `path` and re-append the
/// rest. This resolves short 8.3 names (e.g. `RUNNER~1` on GitHub's Windows
/// runners) that make a plain normalized path differ from the canonical one.
fn canonicalize_fuzzy(path: &Path) -> PathBuf {
    let abs = normalize_absolute(path);
    let mut existing = abs.clone();
    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    while !existing.exists() {
        match existing.file_name() {
            Some(name) => {
                suffix.push(name.to_os_string());
                existing.pop();
            }
            None => break,
        }
    }
    let mut out = existing.canonicalize().unwrap_or(existing);
    for part in suffix.iter().rev() {
        out.push(part);
    }
    out
}

/// Generate a documentation site from Markdown pages plus one page per tag.
pub fn generate_docs_with_registry(
    input_dir: &Path,
    output_dir: &Path,
    registry: &Registry,
    options: DocsOptions,
) -> Result<DocsReport, String> {
    if !input_dir.is_dir() {
        return Err(format!(
            "input folder `{}` does not exist",
            input_dir.display()
        ));
    }
    let input_canon = input_dir
        .canonicalize()
        .map_err(|e| format!("cannot resolve input folder: {}", e))?;
    let output_abs = canonicalize_fuzzy(output_dir);
    // Windows canonical paths get a verbatim prefix (\\?\) that plain
    // normalized paths do not have, so compare by a cleaned string key.
    let comparable = |p: &Path| -> String {
        let s = p.to_string_lossy();
        let s = s
            .strip_prefix(r"\\?\UNC\")
            .map(|rest| format!("//{}", rest))
            .unwrap_or_else(|| s.strip_prefix(r"\\?\").unwrap_or(&s).to_string());
        s.replace('\\', "/").to_ascii_lowercase()
    };
    let input_key = comparable(&input_canon);
    let output_key = comparable(&output_abs);
    if output_key == input_key
        || output_key.starts_with(&format!("{}/", input_key))
        || input_key.starts_with(&format!("{}/", output_key))
    {
        return Err("output folder must be separate from the source folder".to_string());
    }
    if options.clean && output_abs.parent().is_none() {
        return Err("refusing to clean a filesystem root folder".to_string());
    }
    if options.clean && output_abs.exists() {
        std::fs::remove_dir_all(&output_abs)
            .map_err(|e| format!("cannot clean output folder: {}", e))?;
    }
    std::fs::create_dir_all(output_dir)
        .map_err(|e| format!("cannot create output folder: {}", e))?;

    let mut report = DocsReport::default();
    copy_assets(input_dir, output_dir, &mut report)?;

    // --- manual pages -----------------------------------------------------
    let manual_rels = discover_manual_pages(input_dir);
    struct ManualPage {
        rel_source: PathBuf,
        rel_output: PathBuf,
        title: String,
        headings: Vec<HeadingInfo>,
        prepared: String,
        base_dir: PathBuf,
    }
    let mut manual: Vec<ManualPage> = Vec::new();
    for rel in &manual_rels {
        let source_path = input_dir.join(rel);
        let text = std::fs::read_to_string(&source_path)
            .map_err(|e| format!("cannot read {}: {}", source_path.display(), e))?;
        let fm = parse_frontmatter(&text);
        let body = &text[fm.body_start..];
        let prepared = add_heading_ids(body);
        let headings = collect_headings(&prepared);
        let fallback = rel
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Страница".to_string());
        let title = fm
            .metadata
            .get("title")
            .cloned()
            .unwrap_or_else(|| title_from_text(&prepared, &fallback));
        let base_dir = source_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| input_dir.to_path_buf());
        manual.push(ManualPage {
            rel_source: rel.clone(),
            rel_output: rel.with_extension("html"),
            title,
            headings,
            prepared,
            base_dir,
        });
    }
    manual.sort_by(|a, b| page_rank(&a.rel_source).cmp(&page_rank(&b.rel_source)));

    let has_root_index = manual
        .iter()
        .any(|p| p.rel_output == PathBuf::from("index.html"));
    let project_title = options
        .title
        .clone()
        .or_else(|| {
            manual
                .iter()
                .find(|p| p.rel_output == PathBuf::from("index.html"))
                .map(|p| p.title.clone())
        })
        .unwrap_or_else(|| {
            input_dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Документация".to_string())
        });

    // --- tag pages ----------------------------------------------------------
    let tag_names = registry.names();
    let mut tag_infos: Vec<PageInfo> = Vec::new();
    for tag in &tag_names {
        tag_infos.push(PageInfo {
            rel_output: PathBuf::from(format!("tags/{}.html", tag)),
            title: format!("<{}>", tag),
            kind: PageKind::Tag(tag.clone()),
            headings: vec![
                HeadingInfo {
                    level: 1,
                    text: format!("<{}>", tag),
                    id: slugify(tag),
                },
                HeadingInfo {
                    level: 2,
                    text: "Свойства".to_string(),
                    id: "svoystva".to_string(),
                },
                HeadingInfo {
                    level: 2,
                    text: "Пример".to_string(),
                    id: "primer".to_string(),
                },
            ],
        });
    }
    let tag_index_info = PageInfo {
        rel_output: PathBuf::from("tags/index.html"),
        title: "Теги".to_string(),
        kind: PageKind::TagIndex,
        headings: vec![HeadingInfo {
            level: 1,
            text: "Теги".to_string(),
            id: "tegi".to_string(),
        }],
    };
    let tags_landing_rel = if manual
        .iter()
        .any(|p| p.rel_output == PathBuf::from("tags.html"))
    {
        PathBuf::from("tags.html")
    } else {
        PathBuf::from("tags/index.html")
    };
    let generated_home_info = if has_root_index {
        None
    } else {
        Some(PageInfo {
            rel_output: PathBuf::from("index.html"),
            title: project_title.clone(),
            kind: PageKind::GeneratedHome,
            headings: vec![HeadingInfo {
                level: 1,
                text: project_title.clone(),
                id: slugify(&project_title),
            }],
        })
    };

    // Navigation lists (label, output rel path).
    let mut nav_pages: Vec<(String, PathBuf)> = Vec::new();
    for p in &manual {
        nav_pages.push((p.title.clone(), p.rel_output.clone()));
    }
    if generated_home_info.is_some() {
        nav_pages.insert(0, (project_title.clone(), PathBuf::from("index.html")));
    }
    // Ensure the tags landing is reachable even without a manual tags page.
    if !nav_pages.iter().any(|(_, r)| *r == tags_landing_rel) {
        if let Some(pos) = nav_pages
            .iter()
            .position(|(_, r)| r.file_name().map(|n| n == "tags.html").unwrap_or(false))
        {
            nav_pages[pos] = ("Все теги".to_string(), tags_landing_rel.clone());
        } else {
            nav_pages.push(("Все теги".to_string(), tags_landing_rel.clone()));
        }
    }
    let tag_links: Vec<(String, PathBuf)> = tag_infos
        .iter()
        .map(|info| (info.title.clone(), info.rel_output.clone()))
        .collect();

    // Prev/next sequences.
    let manual_sequence: Vec<(String, PathBuf)> = nav_pages.clone();
    let tag_sequence: Vec<(String, PathBuf)> =
        std::iter::once(("Все теги".to_string(), tag_index_info.rel_output.clone()))
            .chain(
                tag_infos
                    .iter()
                    .map(|i| (i.title.clone(), i.rel_output.clone())),
            )
            .collect();

    let prev_next_for = |sequence: &[(String, PathBuf)],
                         current: &Path|
     -> Option<((String, PathBuf), (String, PathBuf))> {
        let pos = sequence.iter().position(|(_, r)| r == current)?;
        if sequence.len() < 2 {
            return None;
        }
        let prev = sequence[(pos + sequence.len() - 1) % sequence.len()].clone();
        let next = sequence[(pos + 1) % sequence.len()].clone();
        Some((prev, next))
    };

    let mut rendered: Vec<RenderedPage> = Vec::new();

    // Manual pages.
    for page in &manual {
        let (html, diags) = render_with(registry, &page.prepared, page.base_dir.clone(), &options);
        report
            .diagnostics
            .extend(prefixed(diags, &page.rel_source.to_string_lossy()));
        let info = PageInfo {
            rel_output: page.rel_output.clone(),
            title: page.title.clone(),
            kind: PageKind::Manual,
            headings: page.headings.clone(),
        };
        rendered.push(RenderedPage {
            info,
            content_html: html,
        });
        report.pages.push(page.rel_output.clone());
    }

    // Generated home (only when there is no manual index).
    if let Some(home) = &generated_home_info {
        let mut content = format!(
            "<h1 id=\"{}\">{}</h1>\n",
            slugify(&project_title),
            escape_html(&project_title)
        );
        content.push_str("<ul>");
        for p in &manual {
            content.push_str(&format!(
                "<li><a href=\"{}\">{}</a></li>",
                escape_attr(&rel_posix(&p.rel_output)),
                escape_html(&p.title)
            ));
        }
        content.push_str(&format!(
            "<li><a href=\"{}\">Все теги</a></li></ul>",
            escape_attr(&rel_posix(&tags_landing_rel))
        ));
        rendered.push(RenderedPage {
            info: home.clone(),
            content_html: content,
        });
        report.pages.push(home.rel_output.clone());
    }

    // Tag index.
    {
        let mut content = String::from("<h1 id=\"tegi\">Теги</h1>\n");
        content.push_str(&format!(
            "<p>Всего зарегистрировано тегов: {}. У каждого — страница со схемой свойств и живым примером.</p>\n<table class=\"docs-tag-table\"><thead><tr><th>Тег</th><th>Описание</th><th>Содержимое</th></tr></thead><tbody>",
            tag_names.len()
        ));
        for tag in &tag_names {
            let Some(comp) = registry.get(tag) else {
                continue;
            };
            let desc = description_for(tag, &comp);
            content.push_str(&format!(
                "<tr><td><a href=\"{}.html\">&lt;{}&gt;</a></td><td>{}</td><td>{}</td></tr>",
                escape_attr(tag),
                escape_html(tag),
                escape_html(&desc),
                escape_html(mode_label_ru(comp.content_mode()))
            ));
        }
        content.push_str("</tbody></table>");
        rendered.push(RenderedPage {
            info: tag_index_info.clone(),
            content_html: content,
        });
        report.pages.push(tag_index_info.rel_output.clone());
    }

    // Tag pages.
    for tag in &tag_names {
        let Some(comp) = registry.get(tag) else {
            continue;
        };
        let description = description_for(tag, &comp);
        let example_src = example_for(tag, &comp);
        let (example_html, mut diags) =
            render_with(registry, &example_src, input_dir.to_path_buf(), &options);
        report
            .diagnostics
            .append(&mut prefixed(diags, &format!("tag <{}>", tag)));
        diags = Vec::new();
        let _ = &mut diags;

        let mut content = format!(
            "<h1 id=\"{}\">&lt;{}&gt;</h1>\n<p>{}</p>\n",
            escape_attr(&slugify(tag)),
            escape_html(tag),
            escape_html(&description)
        );
        if comp.name() != tag.as_str() {
            content.push_str(&format!(
                "<p>Вариант компонента <code>{}</code>.</p>\n",
                escape_html(comp.name())
            ));
        }
        content.push_str(&format!(
            "<p>Режим содержимого: <b>{}</b>.</p>\n<h2 id=\"svoystva\">Свойства</h2>\n",
            escape_html(mode_label_ru(comp.content_mode()))
        ));
        let schema = comp.schema();
        if schema.is_empty() {
            content.push_str("<p>Свойств нет.</p>\n");
        } else {
            content.push_str("<table><thead><tr><th>Свойство</th><th>Тип</th><th>Обязательное</th><th>По умолчанию</th></tr></thead><tbody>");
            for a in &schema {
                let mut type_text = format!("{}", a.ty);
                if let AttrType::Enum(values) = &a.ty {
                    type_text = format!("один из: {}", values.join(", "));
                }
                if let (Some(min), Some(max)) = (a.min, a.max) {
                    type_text.push_str(&format!(" ({}…{})", min, max));
                }
                content.push_str(&format!(
                    "<tr><td><code>{}</code></td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    escape_html(&a.name),
                    escape_html(&type_text),
                    if a.required { "да" } else { "нет" },
                    escape_html(a.default.as_deref().unwrap_or("—"))
                ));
            }
            content.push_str("</tbody></table>\n");
        }
        content.push_str(&format!(
            "<h2 id=\"primer\">Пример</h2>\n<figure class=\"docs-example\"><figcaption>Исходник</figcaption><pre><code>{}</code></pre><figcaption>Результат</figcaption><div class=\"docs-example__result\">{}</div></figure>\n",
            escape_html(&example_src),
            example_html
        ));
        let related: Vec<&String> = tag_names
            .iter()
            .filter(|other| {
                *other != tag
                    && registry
                        .get(other)
                        .map(|c| c.name() == comp.name())
                        .unwrap_or(false)
            })
            .collect();
        if !related.is_empty() {
            content.push_str("<h2>Похожие теги</h2><ul>");
            for other in related {
                content.push_str(&format!(
                    "<li><a href=\"{}.html\">&lt;{}&gt;</a></li>",
                    escape_attr(other),
                    escape_html(other)
                ));
            }
            content.push_str("</ul>");
        }

        let info = tag_infos
            .iter()
            .find(|i| i.rel_output == PathBuf::from(format!("tags/{}.html", tag)))
            .expect("tag info exists")
            .clone();
        rendered.push(RenderedPage {
            info,
            content_html: content,
        });
        report
            .tag_pages
            .push(PathBuf::from(format!("tags/{}.html", tag)));
    }

    // Search index (JSON for machines + JS file for pages opened via file://).
    let mut entries: Vec<serde_json::Value> = Vec::new();
    for page in &rendered {
        let headings_text = page
            .info
            .headings
            .iter()
            .map(|h| h.text.clone())
            .collect::<Vec<_>>()
            .join(" ");
        let text = strip_html(&page.content_html);
        let truncated: String = text.chars().take(6000).collect();
        entries.push(json!({
            "title": page.info.title,
            "url": rel_posix(&page.info.rel_output),
            "headings": headings_text,
            "text": truncated,
        }));
    }
    let index_json = serde_json::to_string_pretty(&entries).unwrap_or_else(|_| "[]".to_string());
    std::fs::write(output_dir.join("search-index.json"), &index_json)
        .map_err(|e| format!("cannot write search index: {}", e))?;
    let index_js = format!(
        "window.EMD_SEARCH_INDEX = {};\n",
        serde_json::to_string(&entries).unwrap_or_else(|_| "[]".to_string())
    );
    std::fs::write(output_dir.join("search-index.js"), &index_js)
        .map_err(|e| format!("cannot write search index js: {}", e))?;

    // Wrap and write every page.
    for page in &rendered {
        let prev_next = match &page.info.kind {
            PageKind::Manual | PageKind::GeneratedHome => {
                prev_next_for(&manual_sequence, &page.info.rel_output)
            }
            PageKind::TagIndex | PageKind::Tag(_) => {
                prev_next_for(&tag_sequence, &page.info.rel_output)
            }
        };
        let html = wrap_page(
            &page.info.title,
            &project_title,
            &page.info.rel_output,
            &nav_pages,
            &tag_links,
            &page.info.headings,
            &page.content_html,
            prev_next,
            &options,
        );
        let dest = output_dir.join(&page.info.rel_output);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&dest, html)
            .map_err(|e| format!("cannot write {}: {}", dest.display(), e))?;
    }

    if options.strict
        && report
            .diagnostics
            .iter()
            .any(|d| d.level == crate::types::DiagnosticLevel::Error)
    {
        // Generation succeeded; callers turn this into exit code 1.
    }
    Ok(report)
}
