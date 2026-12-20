# enhanced-markdown

[![CI](https://github.com/qazWseer/enhanced-markdown/actions/workflows/ci.yml/badge.svg)](https://github.com/qazWseer/enhanced-markdown/actions/workflows/ci.yml)
[![Документация](https://img.shields.io/badge/docs-online-brightgreen)](https://qazwseer.github.io/enhanced-markdown/)
[![Playground](https://img.shields.io/badge/playground-%D0%B2%20%D0%B1%D1%80%D0%B0%D1%83%D0%B7%D0%B5%D1%80%D0%B5-blue)](https://qazwseer.github.io/enhanced-markdown/playground.html)
[![Лицензия](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

![Enhanced Markdown — сайт документации](docs/readme-preview.png)

> [!TIP]
> **Живые примеры:** [документация с примерами всех тегов](https://qazwseer.github.io/enhanced-markdown/tags.html) и [playground в браузере](https://qazwseer.github.io/enhanced-markdown/playground.html) работают на GitHub Pages. Сам GitHub наши теги не запускает — он показывает этот README своим рендером, а настоящие `<callout>`, `<tabs>` и остальные живут на сайте и в приложении.

Markdown-суперсет с расширяемыми самописными и встроенными элементами,
недоступными в обычном Markdown. База — стандартный Markdown (CommonMark/GFM,
парсер `pulldown-cmark`), новые элементы — тегоподобные компоненты поверх AST:

```markdown
<callout type="warning" title="Внимание">
Текст — обычный Markdown. Внутри можно вкладывать другие элементы:
<badge color="green">NEW</badge>
</callout>

<spoiler title="Подробности">Скрытый текст</spoiler>
<kbd>Ctrl+K</kbd>
<youtube id="dQw4w9WgXcQ" />
<mermaid>graph TD; A-->B;</mermaid>
```

Файл без расширений рендерится точно так же, как обычный Markdown;
незарегистрированные теги (`<div>`, `<span>`) уходят в вывод как сырой HTML.

Полная документация с живыми примерами всех элементов:
<https://qazwseer.github.io/enhanced-markdown/> (на этом компьютере —
`docs/index.html`; исходники — `docs-src/*.md`, пересборка —
`scripts/build-docs.ps1`).

## Быстрый старт

```powershell
cargo build --release
.\target\release\emd.exe convert examples\demo.md --standalone --with-js -o demo.html
.\target\release\emd.exe check examples\demo.md
echo "# Hi" | .\target\release\emd.exe convert -
```

CLI (`emd`):

| Команда | Что делает |
|---|---|
| `emd convert in.md\|папка\|- [-o out] [--format html\|docx\|epub] [--standalone] [--with-js] [--strict] [--theme T] [--check-links] [--config emd.toml]` | Конвертация файла или папки в HTML/DOCX/EPUB |
| `emd check in.md [--strict] [--diagnostics json]` | Только проверка: диагностика `line:col` с кодами `DM…` |
| `emd watch in.md\|папка` | Пересборка при изменениях на диске |
| `emd serve in.md [--port 8000]` | Локальный предпросмотр в браузере |
| `emd init [папка]` | Создать проект с настройками и примером |
| `emd completions powershell\|bash\|zsh` | Автодополнение для терминала |
| `emd docs папка output [--clean]` | Сайт документации: страницы + страница на каждый тег из схем кода, оглавление, поиск |
| `emd --help`, `--version` | Справка / версия |

Коды выхода: `0` — ok, `1` — ошибки диагностики (в `--strict`/`check`),
`2` — ошибки использования/IO.

## Синтаксис расширений

- Блочные: `<callout>…</callout>`, `<tabs><tab title="…">…</tab></tabs>`
- Inline: `<kbd>Ctrl+K</kbd>`, `<badge>NEW</badge>`
- Leaf (self-closing): `<youtube id="…" />`, `<icon name="check" />`
- Атрибуты — HTML-стиль: `name="quoted"`, `name=bare`, boolean-флаг.
  Значения валидируются по схеме компонента (text, integer, number, boolean,
  enum, url, date, list — с границами min/max), недостающие заполняются
  default-значениями, неизвестные получают код `DM109` с подсказкой похожего имени.
- Режим содержимого задаёт компонент: `markdown` (парсится рекурсивно),
  `raw` (mermaid/код — без парсинга), `plain` (kbd — только текст),
  `leaf` (embed-ы без содержимого).
- Теги не распознаются внутри fenced/inline-code, HTML-комментариев и `$$…$$`;
  `\<callout>` — литеральный текст. Одинаковые теги вкладываются стеком.
- Незакрытый тег, неверные атрибуты, неизвестные атрибуты — диагностика
  с позицией `line:col` (stderr у CLI, поле `diagnostics` у API).
- Имена стандартных HTML-элементов зарезервированы: зарегистрировать свой
  `<div>` можно только через явный override.

## Встроенные элементы

| Группа | Элементы |
|---|---|
| Выделения | `callout` (+ алиасы `note`, `tip`, `warning`, `danger`, `important`, `success`), `spoiler`/`toggle`, `panel` |
| Структура | `tabs`+`tab`, `accordion`+`panel`/`item`, `columns`+`col`/`column`, `cards`+`card` |
| Inline | `badge`, `kbd`, `highlight`, `icon` |
| Медиа | `youtube`, `vimeo`, `video`, `audio`, `figure`/`image` |
| Код и схемы | `codeblock` (lang, filename, copy-кнопка), `mermaid`, `run`/`playground` (код с кнопкой запуска: JS/HTML в браузере, Python и Rust — по нажатию) |
| Математика | `$…$`, `$$…$$` в тексте и `<math>`/` <math inline>` |
| Текст (новые) | `abbr`, `ruby`, `date`, `user`, `tooltip`, `blur`, `copy`, `shortcut`, `color`, `unit`, `rating`, `progress`, `counter`, `timer` |
| Структура (новые) | `hero`, `section`, `toc`, `grid`+`cell`, `steps`+`step`, `timeline`+`event` |
| Медиа и данные (новые) | `gallery`, `before-after`, `qrcode`, `chart`+`row`, `csv-table`, `map`, `embed`, `file`, `playlist`+`track`, `video-chapters`+`chapter` |
| Обучение (новые) | `quiz`+`question`/`option`, `flashcard`, `fill-blank`+`blank`, `checklist`, `poll`, `dialog` |
| Для разработчиков (новые) | `api`, `diff`, `json`, `file-tree`, `commit`, `terminal`+`cmd`/`out` |
| Служебные (новые) | `recipe`+`ingredient`, `pricing`+`plan`, `pros-cons`, `breadcrumb`+`crumb`, `reading-progress`, `backtotop`, `include`, `if`/`else`, `var` |

Все элементы с живыми примерами: [`docs/tags.html`](docs/tags.html).

Интерактив работает в двух режимах: без JS (табы — radio-inputs,
аккордеоны/спойлеры — `<details>`, всё остальное — чистый HTML/CSS) и с JS
(`--with-js`: копирование кода, клиентский рендер mermaid и KaTeX; библиотеки
подгружаются с CDN лениво, для offline-сборок их можно положить рядом локально).

## Свой элемент на Rust

Реализуйте трейт `Component` и зарегистрируйте его в реестре — элемент сразу
появится в парсере, валидаторе и рендерере. Полный рабочий пример — в
`tests/custom_component.rs`; суть:

```rust
use std::sync::Arc;
use enhanced_markdown::{AttrSpec, Component, ComponentInput, Engine, Registry, RenderCtx};

struct PriceCard;
impl Component for PriceCard {
    fn name(&self) -> &str { "price-card" }
    fn schema(&self) -> Vec<AttrSpec> {
        vec![
            AttrSpec::text("title").required(),
            AttrSpec::integer("price").required(),
            AttrSpec::text("currency").with_default("₽"),
        ]
    }
    fn render(&self, _ctx: &mut RenderCtx, i: &ComponentInput) -> Result<String, String> {
        Ok(format!("<article><h3>{}</h3><b>{}{}</b>{}</article>",
            i.attrs.get_str("title").unwrap_or(""),
            i.attrs.get_str("price").unwrap_or("0"),
            i.attrs.get_str("currency").unwrap_or("₽"),
            i.html))
    }
}

let mut registry = Registry::with_builtins();
registry.register("price-card", Arc::new(PriceCard))?;
let engine = Engine::with_registry(registry, Default::default());
let out = engine.render("<price-card title=\"Тариф\" price=\"990\">Лучший план</price-card>");
assert!(out.diagnostics.is_empty());
```

Второй уровень — без кода: элементы-шаблоны в `emd.toml` (секции
`[[components]]` с полями `name`, `content_mode`, `template` и `schema`).
Места в шаблоне: `{{content}}`, `{{content_raw}}`, `{{attr:имя}}`, `{{tag}}`.
Тот же файл хранит настройки рендера и переменные документа. Подробнее —
в [документации](docs/custom.html).

## Архитектура

```text
Один крейт: библиотека + два бинарника (`emd`, `emd-lsp`)
├─ src/types.rs          Attributes, AttrSpec/AttrType (text/int/number/bool/url/date/enum/list), Component, Diagnostic с кодами DM…
├─ src/parser.rs         сканер тегов: open/close/self-closing, вложенность-стек,
│                        пропуск code-блоков/комментариев/math, split_children
├─ src/markdown.rs       pulldown-cmark (GFM) + поиск math-спаннов (без перекрытий)
├─ src/registry.rs       реестр компонентов, резерв HTML-имён, override, catalog_json/markdown из схем
├─ src/renderer.rs       Engine + RenderCtx: рекурсивный обход, frontmatter, переменные,
│                        оглавление, <include>, inline-сглаживание вокруг тегов, темы
├─ src/builtins.rs       первая волна встроенных компонентов
├─ src/builtins_extra*.rs 50 новых компонентов второй волны
├─ src/config.rs         emd.toml: настройки, переменные, компоненты-шаблоны
├─ src/export.rs         экспорт DOCX/EPUB из HTML-фрагмента
├─ src/tagdocs.rs        описания и примеры тегов (Javadoc-слой в коде)
├─ src/docsgen.rs        генератор сайта документации (`emd docs`)
├─ src/assets.rs         CSS/JS (include_str!), темы, минификация, standalone-шаблон
├─ assets/               style.css, script.js (интерактив новых тегов)
├─ src/main.rs           CLI emd: convert/check/watch/serve/init/completions
├─ src/lsp.rs            сервер подсказок emd-lsp (диагностика, completion, hover, definition, links)
├─ src-tauri/ + ui/      desktop-окно Tauri и его интерфейс
├─ vscode-extension/     расширение VS Code (грамматика, сниппеты, превью через CLI)
└─ docs-src/ + docs/     исходники и готовая страница документации
```

Ядро одно — превью в окне, VS Code, CLI и сайте рендерятся идентично.

## Desktop-приложение (Tauri)

Каркас окна лежит в `src-tauri/` (Rust-команды) и `ui/` (само окно:
слева текст, справа результат, внизу ошибки с `строка:столбец`).
Окно само ничего не считает — при изменениях текста оно отправляет текст
в Rust-команду `render_markdown`, а ядро возвращает готовый HTML.

Запуск на Windows:

1. Поставить компонент Visual Studio **«Разработка классических приложений
   на C++»** (Visual Studio Installer → изменить VS 2022 → нужная галочка).
   Без него не будет `link.exe` (MSVC-линкера), и Rust не сможет собрать
   `.exe`. Текущее ядро для проверок собирается GNU-тулчейном
   (`cargo +stable-x86_64-pc-windows-gnu test`), но Tauri на Windows
   собирается именно MSVC-тулчейном по умолчанию.
2. Собрать готовое окно (интерфейс вшивается прямо в `.exe`, никакой
   сервер не нужен). Флаг `tauri/custom-protocol` специальный: без него
   готовая версия будет искать интерфейс на `localhost:1420`:

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo build --release --manifest-path src-tauri\Cargo.toml --features tauri/custom-protocol
.\src-tauri\target\release\enhanced-markdown-desktop.exe
```

   Готовая копия программы уже собрана здесь:
   `src-tauri\target\release\enhanced-markdown-desktop.exe` — можно просто
   запустить её.

Для разработки с перезагрузкой окна при изменениях понадобится Tauri CLI
(`cargo install tauri-cli --version "^2"`, только один раз), затем
`cargo tauri dev` из корня проекта (CLI сама запускает сервер интерфейса
и собирает окно правильно).

Окно умеет: вкладки документов и папку проекта слева; настоящие диалоги
открытия/сохранения/папки; сохранение на диске со снимком прежней версии;
историю версий рядом с файлом; поиск и замену в документе и по проекту;
форму служебной шапки; перетаскивание файлов и картинок (картинки кладутся
в `assets/` рядом с документом); вставку картинок из буфера; защиту от
внешних правок файла; автосохранение черновиков в хранилище приложения;
подсветку синтаксиса с номерами строк, автодополнение тегов и свойств из
схем ядра, автозакрытие тегов; экспорт в HTML, PDF, DOCX и EPUB; темы
оформления результата. Подробно — в [документации окна](docs/desktop.html).

VS Code: расширение в `vscode-extension/` (подсветка, сниппеты всех тегов,
живое превью через CLI). Сервер подсказок `emd-lsp` собирается
`cargo build --release --bin emd-lsp`.

## Известные ограничения

- Форматирование Markdown, которое *перекрывает* inline-тег
  (`**жир <badge/> текст**`), всё ещё может разрезаться на сегменты:
  текст вокруг тегов сглаживается в один абзац, но полноценный переход
  на событийный трансформер pulldown-cmark не сделан (API компонентов
  от этого не изменится).
- Позиции диагностики внутри raw-контейнеров относительны фрагменту.
- Mermaid/KaTeX в JS-режиме грузятся с CDN лениво; локальные шрифты KaTeX
  в desktop-сборку пока не вложены, без интернета останется исходник.
- Установщик и автообновление приложения требуют сертификата подписи
  и ключей обновлений: `scripts/build-release.ps1` собирает exe и CLI
  с контрольными суммами, а установщики делает только при наличии
  Tauri CLI и ключей.

## Разработка

```powershell
cargo test       # рендер, новые теги, конфиг, CLI, LSP, fuzz-стойкость парсера
cargo run -- check examples\demo.md
.\scripts\build-docs.ps1      # пересобрать сайт документации
.\scripts\build-release.ps1   # готовые exe в dist/ с SHA-256
.\scripts\build-playground.ps1  # один HTML-файл для браузера (playground.html, ~1.2 МБ, без установки)
```

Запуск без установки: `playground.html` в корне проекта открывается в обычном
браузере (ядро на WebAssembly встроено в файл), `emd.exe` и exe окна работают
как одиночные файлы без установщиков. Подробно — в документации,
раздел «Без установки».
