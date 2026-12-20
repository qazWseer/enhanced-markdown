use enhanced_markdown::{generate_docs, DocsOptions};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn tmpdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("emd-docs-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn fixture(name: &str) -> (PathBuf, PathBuf) {
    let root = tmpdir(name);
    let input = root.join("src");
    let output = root.join("site");
    std::fs::create_dir_all(input.join("guide")).unwrap();
    std::fs::write(
        input.join("index.md"),
        "---\ntitle: Мой проект\n---\n# Главная\n\n<toc />\n\n## Раздел\n\nСсылка на [вторую страницу](page2.md).\n",
    )
    .unwrap();
    std::fs::write(
        input.join("page2.md"),
        "# Вторая\n\nУникальное слово фруктмолоко для поиска.\n",
    )
    .unwrap();
    std::fs::write(input.join("guide/start.md"), "# Старт\n\nНачало.\n").unwrap();
    (input, output)
}

#[test]
fn generates_site_with_manual_and_tag_pages() {
    let (input, output) = fixture("basic");
    let report = generate_docs(&input, &output).expect("generate docs");
    assert!(
        report.pages.contains(&PathBuf::from("index.html")),
        "{:?}",
        report.pages
    );
    assert!(report.pages.contains(&PathBuf::from("page2.html")));
    assert!(report.pages.contains(&PathBuf::from("guide/start.html")));
    assert!(
        report.tag_pages.len() > 100,
        "tag pages: {}",
        report.tag_pages.len()
    );
    assert!(report
        .tag_pages
        .contains(&PathBuf::from("tags/callout.html")));

    let index = std::fs::read_to_string(output.join("index.html")).unwrap();
    assert!(
        index.contains("href=\"page2.html\""),
        "md link rewritten:\n{}",
        index
    );
    assert!(
        index.contains("guide/start.html"),
        "nav must link nested page"
    );
    assert!(
        index.contains("id=\"раздел\""),
        "heading id missing:\n{}",
        index
    );
    assert!(index.contains("search-index.js"), "search script missing");
    assert!(index.contains("docsSearchInput"), "search box missing");
    assert!(
        index.contains("href=\"tags/callout.html\""),
        "sidebar tag links missing"
    );

    let tags_index = std::fs::read_to_string(output.join("tags/index.html")).unwrap();
    assert!(tags_index.contains("callout.html"), "{}", tags_index);
    assert!(tags_index.contains("Блок выделения"), "{}", tags_index);

    let callout = std::fs::read_to_string(output.join("tags/callout.html")).unwrap();
    assert!(callout.contains("Блок выделения"), "{}", callout);
    assert!(
        callout.contains("<code>type</code>"),
        "schema table missing:\n{}",
        callout
    );
    assert!(
        callout.contains("&lt;callout"),
        "example source not shown escaped"
    );
    assert!(
        callout.contains("emd-callout"),
        "live example result missing"
    );
    assert!(
        callout.contains("docs-example__result"),
        "example result block missing"
    );

    let quiz = std::fs::read_to_string(output.join("tags/quiz.html")).unwrap();
    assert!(
        quiz.contains("emd-quiz"),
        "quiz live example missing:\n{}",
        quiz
    );

    let index_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(output.join("search-index.json")).unwrap())
            .unwrap();
    let entries = index_json.as_array().expect("search index array");
    assert!(
        entries.iter().any(|e| e["url"] == "page2.html"
            && e["text"].as_str().unwrap_or("").contains("фруктмолоко")),
        "search entry missing: {:?}",
        entries.iter().take(3).collect::<Vec<_>>()
    );
    let js = std::fs::read_to_string(output.join("search-index.js")).unwrap();
    assert!(js.starts_with("window.EMD_SEARCH_INDEX"));

    let _ = std::fs::remove_dir_all(input.parent().unwrap());
}

#[test]
fn generated_home_when_no_index_page() {
    let root = tmpdir("noindex");
    let input = root.join("src");
    let output = root.join("site");
    std::fs::create_dir_all(&input).unwrap();
    std::fs::write(input.join("only.md"), "# Только страница\n\nТекст.\n").unwrap();
    let report = generate_docs_with_title(&input, &output);
    assert!(output.join("index.html").exists(), "{:?}", report.pages);
    let _ = std::fs::remove_dir_all(&root);
}

fn generate_docs_with_title(
    input: &std::path::Path,
    output: &std::path::Path,
) -> enhanced_markdown::DocsReport {
    enhanced_markdown::generate_docs_with_registry(
        input,
        output,
        &enhanced_markdown::Registry::with_builtins(),
        DocsOptions {
            title: Some("Тестовый проект".to_string()),
            ..DocsOptions::default()
        },
    )
    .expect("generate docs")
}

#[test]
fn rejects_missing_input_and_overlapping_output() {
    let root = tmpdir("errors");
    let missing = root.join("nope");
    assert!(generate_docs(&missing, &root.join("out")).is_err());
    let input = root.join("src");
    std::fs::create_dir_all(&input).unwrap();
    std::fs::write(input.join("index.md"), "# Hi\n").unwrap();
    assert!(
        generate_docs(&input, &input.join("site")).is_err(),
        "output inside input must fail"
    );
    assert!(
        generate_docs(&input, &input).is_err(),
        "same folder must fail"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn cli_docs_command_builds_site() {
    let (input, output) = fixture("cli");
    let mut child = Command::new(env!("CARGO_BIN_EXE_emd"))
        .args(["docs", input.to_str().unwrap(), output.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn emd docs");
    child.stdin.as_mut().unwrap().write_all(b"").unwrap();
    let out = child.wait_with_output().expect("wait emd docs");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("docs ready"), "{}", stdout);
    assert!(output.join("index.html").exists());
    assert!(output.join("tags/quiz.html").exists());
    let _ = std::fs::remove_dir_all(input.parent().unwrap());
}
