use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn run_raw(args: &[&str], stdin: Option<&str>, cwd: Option<&PathBuf>) -> (i32, Vec<u8>, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_emd"));
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let mut child = cmd.spawn().expect("spawn emd");
    if let Some(input) = stdin {
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
    }
    let out = child.wait_with_output().expect("wait emd");
    (
        out.status.code().unwrap_or(-1),
        out.stdout,
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn tmpdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("emd-cli-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn convert_docx_and_epub_magic_bytes() {
    let (code, docx, err) = run_raw(
        &["convert", "-", "--format", "docx"],
        Some("# Hi\n\nText.\n"),
        None,
    );
    assert_eq!(code, 0, "{}", err);
    assert!(
        docx.starts_with(b"PK\x03\x04"),
        "docx is not a zip: {:?}",
        &docx[..docx.len().min(8)]
    );

    let (code, epub, err) = run_raw(
        &["convert", "-", "--format", "epub"],
        Some("# Chapter\n\nText.\n"),
        None,
    );
    assert_eq!(code, 0, "{}", err);
    assert!(epub.starts_with(b"PK\x03\x04"), "epub is not a zip");
    assert!(
        epub.windows(b"application/epub+zip".len())
            .any(|w| w == b"application/epub+zip"),
        "epub mimetype entry missing"
    );
}

#[test]
fn check_diagnostics_json() {
    let (code, stdout, _err) = run_raw(
        &["check", "-", "--diagnostics", "json"],
        Some("<callout type=\"nope\">x</callout>\n"),
        None,
    );
    assert_eq!(code, 1);
    let text = String::from_utf8_lossy(&stdout);
    let value: serde_json::Value = serde_json::from_str(&text).expect("stdout is json");
    let arr = value.as_array().expect("diagnostics array");
    assert!(arr.iter().any(|d| d["code"] == "DM105"), "{:?}", arr);
}

#[test]
fn init_and_completions() {
    let dir = tmpdir("init");
    let target = dir.join("proj");
    let (code, _out, err) = run_raw(&["init", target.to_str().unwrap()], None, None);
    assert_eq!(code, 0, "{}", err);
    assert!(target.join("emd.toml").exists());
    assert!(target.join("examples/demo.md").exists());

    let (code, out, _err) = run_raw(&["completions", "powershell"], None, None);
    assert_eq!(code, 0);
    assert!(String::from_utf8_lossy(&out).contains("Register-ArgumentCompleter"));

    let (code, out, _err) = run_raw(&["completions", "bash"], None, None);
    assert_eq!(code, 0);
    assert!(String::from_utf8_lossy(&out).contains("complete -F _emd emd"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn batch_convert_directory() {
    let dir = tmpdir("batch");
    let src = dir.join("src");
    std::fs::create_dir_all(src.join("sub")).unwrap();
    std::fs::write(src.join("a.md"), "# A\n").unwrap();
    std::fs::write(src.join("sub/b.md"), "# B\n").unwrap();
    let out_dir = dir.join("out");
    let (code, _out, err) = run_raw(
        &[
            "convert",
            src.to_str().unwrap(),
            "-o",
            out_dir.to_str().unwrap(),
        ],
        None,
        None,
    );
    assert_eq!(code, 0, "{}", err);
    assert!(out_dir.join("a.html").exists());
    assert!(out_dir.join("sub/b.html").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_template_component_via_cli() {
    let dir = tmpdir("cfg");
    std::fs::write(
        dir.join("emd.toml"),
        "[[components]]\nname = \"price-card\"\ncontent_mode = \"markdown\"\ntemplate = \"<article>{{attr:title}} {{content}}</article>\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("doc.md"),
        "<price-card title=\"T\">body</price-card>\n",
    )
    .unwrap();
    let (code, out, err) = run_raw(
        &["convert", dir.join("doc.md").to_str().unwrap()],
        None,
        None,
    );
    assert_eq!(code, 0, "{}", err);
    let text = String::from_utf8_lossy(&out);
    assert!(
        text.contains("<article>T") && text.contains("body"),
        "{}",
        text
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_links_warns_and_strict_fails() {
    let dir = tmpdir("links");
    let doc = dir.join("doc.md");
    std::fs::write(&doc, "# Hi\n\n![missing](nope.png)\n\n[bad](#nowhere)\n").unwrap();
    let (code, _out, err) = run_raw(
        &["check", doc.to_str().unwrap(), "--check-links"],
        None,
        None,
    );
    assert_eq!(code, 0, "warnings only: {}", err);
    assert!(err.contains("DM302") && err.contains("DM301"), "{}", err);
    let (code2, _o2, _e2) = run_raw(
        &["check", doc.to_str().unwrap(), "--check-links", "--strict"],
        None,
        None,
    );
    assert_eq!(code2, 1);
    let _ = std::fs::remove_dir_all(&dir);
}
