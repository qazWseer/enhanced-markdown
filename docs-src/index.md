---
title: Enhanced Markdown — документация
---

# Enhanced Markdown

<hero title="Markdown, который умеет больше" subtitle="Обычный Markdown плюс свои и встроенные элементы, которых нет в стандартном Markdown" href="install.html" button="Начать установку">
Ядро на Rust, окно на Tauri, предпросмотр в VS Code и сайт из этих же файлов.
</hero>

<toc from="2" to="2" />

## Что это

Enhanced Markdown рендерит обычный Markdown как раньше и дополнительно понимает теги-компоненты:

```markdown
<callout type="warning" title="Внимание">
Текст **Markdown** внутри, а рядом <badge color="green">NEW</badge> и <kbd>Ctrl+K</kbd>.
</callout>
```

Файл без новых тегов даёт тот же результат, что и обычный Markdown. Неизвестный HTML, например `<div>`, проходит как есть.

## Чем читать дальше

- [Установка](install.html) — Rust, компонент Visual Studio для Tauri, сборка CLI и окна.
- [Синтаксис](syntax.html) — атрибуты, режимы содержимого, переменные, диагностика.
- [Все теги](tags.html) — встроенные и 50 новых элементов с живыми примерами.
- [Свои элементы](custom.html) — компонент на Rust за полчаса и элементы из файла настроек без кода.
- [Окно приложения](desktop.html) — Tauri: редактор, вкладки, поиск, версии и экспорт.
- [VS Code](vscode.html) — подсветка, сниппеты, предпросмотр и сервер подсказок.
- [Командная строка](cli.html) — `emd convert/check/watch/serve/init` и форматы HTML, DOCX, EPUB.

## Быстрый старт

<steps>
<step title="Собрать ядро" state="current">Команда `cargo build --release` в корне проекта даёт программу `emd`.</step>
<step title="Превратить файл в страницу" state="todo">Команда `emd convert doc.md --standalone -o doc.html` делает готовую страницу с оформлением.</step>
<step title="Открыть окно" state="todo">Команда из [установки](install.html) собирает приложение Enhanced Markdown.</step>
</steps>

<callout type="tip" title="Этот сайт собран тем же ядром">
Каждая страница лежит в исходниках как `docs-src/*.md` и собирается скриптом `scripts/build-docs.ps1`. Примеры в разделе [«Все теги»](tags.html) — настоящие, а не картинки.
</callout>
