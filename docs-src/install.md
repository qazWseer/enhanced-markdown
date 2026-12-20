---
title: Установка
---

# Установка

<toc from="2" to="2" />

## Что нужно

- **Rust** — для ядра, командной программы и окна. Ставится с rustup с официального сайта Rust.
- **Компонент Visual Studio для C++** — нужен только для сборки окна на Tauri в Windows (без него нет `link.exe`).
- **VS Code или другой редактор** — сам редактор ничего не собирает, только показывает код.
- **Python** — необязательно, используется только локальным сервером при разработке окна через Tauri CLI.

<callout type="warning" title="Visual Studio и VS Code — разные вещи">
Visual Studio (полный пакет Microsoft) нужен как поставщик сборочных инструментов Windows. VS Code — только редактор текста: в нём удобно писать код, но .exe он сам не собирает. Для Tauri достаточно установить в Visual Studio компонент **«Разработка классических приложений на C++»** или отдельный пакет Build Tools for Visual Studio с той же галочкой.
</callout>

## Шаг 1. Rust

Установите Rustup и проверьте:

```powershell
winget install --id Rustlang.Rustup -e
cargo --version
rustc --version
```

По умолчанию Rustup ставит MSVC-набор инструментов для Windows (он и нужен Tauri).

## Шаг 2. Компонент Visual Studio для C++

1. Откройте **Visual Studio Installer**.
2. У установленной версии VS 2022 Community нажмите **«Изменить»**.
3. Отметьте **«Разработка классических приложений на C++»** (Desktop development with C++).
4. Дождитесь установки и проверьте, что появился линкер:

```powershell
Get-ChildItem "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Tools\MSVC\*\bin\Hostx64\x64\link.exe"
```

<callout type="note" title="А если Visual Studio нет совсем?">
Поставьте пакет **Build Tools for Visual Studio 2022** и в нём ту же галочку C++. Полный Visual Studio для сборки не обязателен, а писать код можно в VS Code.
</callout>

## Шаг 3. Собрать командную программу

В корне проекта:

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo build --release
.\target\release\emd.exe --help
echo "# Привет" | .\target\release\emd.exe convert -
```

Ядро можно собирать и GNU-набором (`cargo +stable-x86_64-pc-windows-gnu test`) — он не требует Visual Studio, потому что приносит свой линкер. Но окно Tauri собирается именно MSVC-набором.

## Шаг 4. Собрать окно приложения

Готовая версия, в которой интерфейс «вшит» в exe-файл:

```powershell
cargo build --release --manifest-path src-tauri\Cargo.toml --features tauri/custom-protocol
.\src-tauri\target\release\enhanced-markdown-desktop.exe
```

<callout type="danger" title="Если окно показывает localhost refused">
Тестовая (debug) сборка окна ищет интерфейс на `localhost:1420`, потому что так устроен режим разработки. Для обычного запуска нужна либо готовая версия выше (с флагом `tauri/custom-protocol`), либо разработка через `cargo tauri dev`, которая сама поднимает локальный сервер.
</callout>

Для разработки с перезагрузкой окна один раз установите Tauri CLI и запускайте из корня проекта:

```powershell
cargo install tauri-cli --version "^2"
cargo tauri dev
```

## Шаг 5. Собрать этот сайт

```powershell
.\scripts\build-docs.ps1
```

Скрипт соберёт ядро и превратит `docs-src/*.md` в `docs/*.html`. Открывайте `docs\index.html` в браузере.

## Собрать всё одной командой

Скрипт `scripts/build-release.ps1` собирает CLI и окно, кладёт их в папку `dist/` и считает контрольные суммы SHA-256.
