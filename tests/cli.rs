use std::io::Write;
use std::process::{Command, Stdio};

fn run(args: &[&str], stdin: Option<&str>) -> (bool, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_emd"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn emd");
    if let Some(input) = stdin {
        child
            .stdin
            .as_mut()
            .expect("stdin")
            .write_all(input.as_bytes())
            .expect("write stdin");
    }
    let out = child.wait_with_output().expect("wait emd");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn cli_convert_from_stdin() {
    let (ok, stdout, stderr) = run(
        &["convert", "-"],
        Some("<callout type=\"tip\">hi</callout>\n"),
    );
    assert!(ok, "stderr: {}", stderr);
    assert!(stdout.contains("emd-callout--tip"), "{}", stdout);
}

#[test]
fn cli_check_fails_on_errors() {
    let (ok, _stdout, stderr) = run(
        &["check", "-"],
        Some("<callout type=\"nope\">x</callout>\n"),
    );
    assert!(!ok);
    assert!(stderr.contains("error:"), "{}", stderr);
}

#[test]
fn cli_check_ok_on_clean_document() {
    let (ok, stdout, stderr) = run(&["check", "-"], Some("# Title\n\nplain <b>html</b>\n"));
    assert!(ok, "stderr: {}", stderr);
    assert!(stdout.contains("OK"), "{}", stdout);
}

#[test]
fn cli_help() {
    let (ok, stdout, _) = run(&["--help"], None);
    assert!(ok);
    assert!(stdout.contains("emd convert"), "{}", stdout);
}

#[test]
fn cli_standalone_to_stdout() {
    let (ok, stdout, stderr) = run(
        &["convert", "-", "--standalone", "--title", "T"],
        Some("# Hi\n"),
    );
    assert!(ok, "stderr: {}", stderr);
    assert!(stdout.starts_with("<!DOCTYPE html>"), "{}", stdout);
    assert!(stdout.contains("<title>T</title>"), "{}", stdout);
}
