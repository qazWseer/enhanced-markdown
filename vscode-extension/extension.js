// Enhanced Markdown VS Code extension (thin shell around the Rust `emd` CLI).
// The core library does all rendering; this file only manages the preview
// panel, runs the CLI over stdin/stdout, and offers a check command.

const vscode = require("vscode");
const { spawn } = require("child_process");
const fs = require("fs");
const path = require("path");

let panel = null;
let previewUri = null;
let debounceTimer = null;
let disposables = [];

function escapeHtml(s) {
  return String(s)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function config() {
  return vscode.workspace.getConfiguration("enhancedMarkdown");
}

function resolveCliPath() {
  const configured = String(config().get("cliPath") || "emd");
  if (configured !== "emd") return configured;
  const folders = vscode.workspace.workspaceFolders || [];
  const exeName = process.platform === "win32" ? "emd.exe" : "emd";
  for (const folder of folders) {
    for (const rel of [path.join("target", "release", exeName), path.join("target", "debug", exeName)]) {
      const candidate = path.join(folder.uri.fsPath, rel);
      if (fs.existsSync(candidate)) return candidate;
    }
  }
  return configured;
}

function runCli(args, inputText) {
  return new Promise((resolve, reject) => {
    const cli = resolveCliPath();
    const child = spawn(cli, args, { stdio: ["pipe", "pipe", "pipe"] });
    const outChunks = [];
    const errChunks = [];
    child.stdout.on("data", (d) => outChunks.push(d));
    child.stderr.on("data", (d) => errChunks.push(d));
    child.on("error", (err) => {
      reject(new Error(
        `Не удалось запустить emd ("${cli}"): ${err.message}. ` +
        "Соберите ядро командой cargo build --release или укажите enhancedMarkdown.cliPath."
      ));
    });
    child.on("close", (code) => {
      resolve({
        code,
        stdout: Buffer.concat(outChunks).toString("utf8"),
        stderr: Buffer.concat(errChunks).toString("utf8"),
      });
    });
    child.stdin.write(inputText || "");
    child.stdin.end();
  });
}

function previewArgs() {
  const cfg = config();
  const args = ["convert", "-", "--standalone", "--title", "Enhanced Markdown"];
  let theme = String(cfg.get("theme") || "auto");
  if (theme === "auto") {
    const kind = vscode.window.activeColorTheme.kind;
    if (kind === vscode.ColorThemeKind.HighContrastLight || kind === vscode.ColorThemeKind.HighContrastDark) {
      theme = "contrast";
    } else if (kind === vscode.ColorThemeKind.Dark) {
      theme = "dark";
    } else {
      theme = "light";
    }
  }
  args.push("--theme", theme);
  if (cfg.get("withJs")) args.push("--with-js");
  if (cfg.get("strict")) args.push("--strict");
  return args;
}

async function updatePreview() {
  const editor = vscode.window.activeTextEditor;
  const document = editor ? editor.document : previewUri ? await vscode.workspace.openTextDocument(previewUri) : null;
  if (!document) return;
  previewUri = document.uri;
  try {
    const result = await runCli(previewArgs(), document.getText());
    if (!panel) return;
    if (result.stdout) {
      panel.webview.html = result.stdout;
    } else {
      panel.webview.html =
        `<!DOCTYPE html><html><body style="font-family:sans-serif;padding:1rem">` +
        `<h3>enhanced-markdown</h3><pre style="white-space:pre-wrap">${escapeHtml(result.stderr || "Пустой результат")}</pre></body></html>`;
    }
    if (panel.title === "Enhanced Markdown Preview") {
      panel.title = document.fileName ? path.basename(document.fileName) : "Enhanced Markdown Preview";
    }
  } catch (err) {
    if (!panel) return;
    panel.webview.html =
      `<!DOCTYPE html><html><body style="font-family:sans-serif;padding:1rem">` +
      `<h3>Ошибка запуска предпросмотра</h3><pre style="white-space:pre-wrap">${escapeHtml(String(err.message || err))}</pre></body></html>`;
  }
}

function scheduleUpdate() {
  const cfg = config();
  const delay = Number(cfg.get("debounceMs") || 350);
  clearTimeout(debounceTimer);
  debounceTimer = setTimeout(updatePreview, Math.max(0, delay));
}

async function showPreview() {
  const editor = vscode.window.activeTextEditor;
  if (!editor) {
    vscode.window.showWarningMessage("Откройте Markdown-документ, чтобы показать предпросмотр.");
    return;
  }
  previewUri = editor.document.uri;
  if (!panel) {
    panel = vscode.window.createWebviewPanel(
      "enhancedMarkdownPreview",
      "Enhanced Markdown Preview",
      vscode.ViewColumn.Beside,
      { enableScripts: true, retainContextWhenHidden: true }
    );
    panel.onDidDispose(() => { panel = null; });
  }
  panel.reveal(vscode.ViewColumn.Beside);
  await updatePreview();
}

async function checkDocument() {
  const editor = vscode.window.activeTextEditor;
  if (!editor) {
    vscode.window.showWarningMessage("Откройте Markdown-документ для проверки.");
    return;
  }
  const args = ["check", "-"];
  if (config().get("strict")) args.push("--strict");
  try {
    const result = await runCli(args, editor.document.getText());
    const output = (result.stdout + result.stderr).trim();
    if (result.code === 0) {
      vscode.window.showInformationMessage(output || "enhanced-markdown: OK");
    } else {
      vscode.window.showErrorMessage(output || "enhanced-markdown: найдены ошибки");
    }
  } catch (err) {
    vscode.window.showErrorMessage(String(err.message || err));
  }
}

function activate(context) {
  disposables.push(
    vscode.commands.registerCommand("enhancedMarkdown.preview", showPreview),
    vscode.commands.registerCommand("enhancedMarkdown.checkDocument", checkDocument),
    vscode.workspace.onDidChangeTextDocument((e) => {
      if (panel && previewUri && e.document.uri.toString() === previewUri.toString()) scheduleUpdate();
    }),
    vscode.window.onDidChangeActiveTextEditor((editor) => {
      if (panel && editor && (editor.document.languageId === "enhanced-markdown" || /\.(md|markdown)$/i.test(editor.document.fileName))) {
        previewUri = editor.document.uri;
        scheduleUpdate();
      }
    }),
    vscode.workspace.onDidSaveTextDocument((document) => {
      if (panel && previewUri && document.uri.toString() === previewUri.toString()) scheduleUpdate();
    })
  );
  context.subscriptions.push(...disposables);
}

function deactivate() {
  clearTimeout(debounceTimer);
  if (panel) panel.dispose();
  panel = null;
}

module.exports = { activate, deactivate };
