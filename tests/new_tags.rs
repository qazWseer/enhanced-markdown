use enhanced_markdown::{render_default, Engine, Registry, RenderOptions};
use std::collections::HashMap;

fn html(src: &str) -> String {
    render_default(src).html
}

fn clean(src: &str) {
    let r = render_default(src);
    assert!(r.diagnostics.is_empty(), "{:?}\n{}", r.diagnostics, r.html);
}

const ALL_NEW_TAGS: &[&str] = &[
    "abbr",
    "ruby",
    "date",
    "user",
    "tooltip",
    "blur",
    "copy",
    "shortcut",
    "color",
    "unit",
    "rating",
    "progress",
    "counter",
    "timer",
    "hero",
    "section",
    "toc",
    "grid",
    "cell",
    "steps",
    "step",
    "timeline",
    "event",
    "gallery",
    "before-after",
    "qrcode",
    "chart",
    "csv-table",
    "map",
    "embed",
    "file",
    "playlist",
    "video-chapters",
    "quiz",
    "flashcard",
    "fill-blank",
    "checklist",
    "poll",
    "dialog",
    "api",
    "diff",
    "json",
    "file-tree",
    "commit",
    "terminal",
    "recipe",
    "pricing",
    "pros-cons",
    "breadcrumb",
    "reading-progress",
    "backtotop",
    "include",
    "if",
    "run",
    "playground",
];

#[test]
fn all_new_tags_are_registered() {
    let registry = Registry::with_builtins();
    for tag in ALL_NEW_TAGS {
        assert!(registry.contains(tag), "tag <{}> is not registered", tag);
    }
    // 50 entries in the list above (plus helper child tags).
    assert_eq!(ALL_NEW_TAGS.len(), 55);
}

#[test]
fn text_tags() {
    let src = "<abbr title=\"Расширяемый язык разметки\">MD+</abbr> <date value=\"2026-12-20\" /> \
<user name=\"Анна Соколова\" role=\"автор\" status=\"online\" /> \
<tooltip text=\"Подсказка\">слово</tooltip> <blur>секрет</blur> \
<copy>cargo test</copy> <shortcut keys=\"ctrl+k\" /> \
<color value=\"#2563EB\" /> <unit value=\"16\" from=\"px\" to=\"rem\" /> \
<ruby>東京<rt>Tōkyō</rt></ruby>";
    let r = render_default(src);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    for needle in [
        "emd-abbr",
        "20 декабря 2026 г.",
        "АС",
        "emd-tooltip",
        "emd-blur",
        "data-copy-value=\"cargo test\"",
        "emd-shortcut",
        "#2563eb",
        "emd-unit",
        "emd-ruby",
    ] {
        assert!(r.html.contains(needle), "missing {} in {}", needle, r.html);
    }
}

#[test]
fn interactive_text_tags() {
    let src = "<rating value=\"4.5\" max=\"5\" /> <progress value=\"70\" max=\"100\" label=\"Готово\" /> \
<counter to=\"10000\" suffix=\"+\" /> <timer mode=\"countdown\" seconds=\"1500\" />";
    let r = render_default(src);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    for needle in [
        "emd-rating",
        "width:90%",
        "emd-progress",
        "70%",
        "emd-counter",
        "data-to=\"10000\"",
        "emd-timer",
        "25:00",
    ] {
        assert!(r.html.contains(needle), "missing {} in {}", needle, r.html);
    }
}

#[test]
fn structure_tags() {
    let src = "## Установка\n\n<toc />\n\n<hero title=\"Привет\" subtitle=\"Стар-guided\" href=\"https://example.com\" button=\"Начать\">Описание</hero>\n\n\
<section title=\"Настройка\" id=\"setup\">Текст раздела</section>\n\n\
<grid cols=\"2\"><cell span=\"2\">Широкая</cell><cell>Узкая</cell></grid>\n\n\
<steps><step title=\"Шаг 1\" state=\"done\">Готово</step><step title=\"Шаг 2\" state=\"current\">Сейчас</step></steps>\n\n\
<timeline><event date=\"2026-01-01\" title=\"Релиз\">Выпустили</event></timeline>";
    let r = render_default(src);
    assert!(r.diagnostics.is_empty(), "{:?}\n{}", r.diagnostics, r.html);
    for needle in [
        "emd-toc",
        "href=\"#установка\"",
        "emd-hero__title",
        "emd-hero__button",
        "id=\"setup\"",
        "emd-grid",
        "grid-column:span 2",
        "emd-step--done",
        "emd-timeline__event",
    ] {
        assert!(r.html.contains(needle), "missing {} in {}", needle, r.html);
    }
}

#[test]
fn media_and_data_tags() {
    let src = "<gallery cols=\"2\"><image src=\"a.png\" alt=\"A\" /></gallery>\n\n\
<before-after before=\"old.png\" after=\"new.png\" />\n\n\
<qrcode value=\"https://example.com\" />\n\n\
<chart type=\"bar\" title=\"Продажи\"><row label=\"Янв\" value=\"10\" /><row label=\"Фев\" value=\"20\" /></chart>\n\n\
<chart type=\"pie\"><row label=\"A\" value=\"1\" /><row label=\"B\" value=\"3\" /></chart>\n\n\
<csv-table search=\"true\" sort=\"true\">name,price\nХлеб,50\nМолоко,80</csv-table>\n\n\
<map lat=\"55.75\" lon=\"37.61\" zoom=\"12\" />\n\n\
<embed url=\"https://example.com\" />\n\n\
<file src=\"docs/report.pdf\" />\n\n\
<playlist><track src=\"a.mp3\" title=\"One\" artist=\"A\" /><track src=\"b.mp3\" title=\"Two\" /></playlist>\n\n\
<video-chapters src=\"lesson.mp4\"><chapter time=\"00:32\" title=\"Начало\" /></video-chapters>";
    let r = render_default(src);
    assert!(r.diagnostics.is_empty(), "{:?}\n{}", r.diagnostics, r.html);
    for needle in [
        "emd-gallery",
        "data-lightbox",
        "emd-before-after",
        "<svg",
        "emd-chart__svg",
        "Продажи",
        "emd-csv",
        "openstreetmap.org",
        "emd-embed-frame",
        "emd-file",
        "report.pdf",
        "emd-playlist",
        "data-seek",
        "emd-video-chapters",
    ] {
        assert!(r.html.contains(needle), "missing {} in {}", needle, r.html);
    }
}

#[test]
fn learning_tags() {
    let src = "<quiz title=\"Проверка\"><question text=\"2 + 2?\" answer=\"4\" explain=\"Потому что 2+2=4\"><option value=\"3\">3</option><option value=\"4\">4</option></question></quiz>\n\n\
<flashcard front=\"Что такое MVP?\" back=\"Минимальная рабочая версия\" />\n\n\
<fill-blank>Столица Франции — <blank answer=\"Париж\" />.</fill-blank>\n\n\
<checklist><item done=\"true\">Первый</item><item>Второй</item></checklist>\n\n\
<poll id=\"editor\" title=\"Редактор?\"><option votes=\"3\">VS Code</option><option votes=\"1\">Другой</option></poll>";
    let r = render_default(src);
    assert!(r.diagnostics.is_empty(), "{:?}\n{}", r.diagnostics, r.html);
    for needle in [
        "emd-quiz",
        "data-answer=\"4\"",
        "emd-flashcard",
        "emd-fillblank",
        "data-answers=\"Париж\"",
        "emd-checklist",
        "1 из 2 готово",
        "emd-poll",
        "3 (75%)",
    ] {
        assert!(r.html.contains(needle), "missing {} in {}", needle, r.html);
    }
}

#[test]
fn docs_and_utility_tags() {
    let src = "<dialog title=\"Подтверждение\" button=\"Открыть\">Текст окна</dialog>\n\n\
<api method=\"GET\" path=\"/users/{id}\" status=\"200\" auth=\"Bearer\">Описание</api>\n\n\
<diff title=\"main.rs\">-старая строка\n+новая строка\n общий</diff>\n\n\
<diff view=\"split\">-a\n+b</diff>\n\n\
<json title=\"Ответ\">{\"a\": 1, \"b\": [true, null]}</json>\n\n\
<file-tree root=\"проект\">src/\n  main.rs\nui/\n  index.html</file-tree>\n\n\
<commit hash=\"a1b2c3\" message=\"Fix bug\" author=\"Anna\" date=\"2026-01-01\" />\n\n\
<terminal title=\"PS\"><cmd>cargo test</cmd><out>ok</out></terminal>\n\n\
<recipe title=\"Блины\" servings=\"4\" time=\"30 мин\"><ingredient amount=\"200\" unit=\"г\" name=\"мука\" /><ingredient amount=\"1/2\" unit=\"ст.\" name=\"сахара\" /><recipe-step>Смешать</recipe-step></recipe>\n\n\
<pricing><plan title=\"Старт\" price=\"0\" period=\"мес\" features=\"1 проект|Поддержка\" href=\"https://example.com\" featured /></pricing>\n\n\
<pros-cons><pros><item>Быстро</item></pros><cons><item>Дорого</item></cons></pros-cons>\n\n\
<breadcrumb><crumb href=\"/\">Главная</crumb><crumb current=\"yes\">Настройки</crumb></breadcrumb>\n\n\
<reading-progress /> <backtotop threshold=\"300\" />";
    let r = render_default(src);
    assert!(r.diagnostics.is_empty(), "{:?}\n{}", r.diagnostics, r.html);
    for needle in [
        "emd-dialog",
        "emd-api--get",
        "emd-diff",
        "emd-diff__split",
        "emd-json",
        "emd-filetree",
        "main.rs",
        "emd-commit",
        "emd-terminal",
        "cargo test",
        "emd-recipe",
        "data-base-amount=\"200\"",
        "0.5",
        "emd-pricing",
        "emd-plan--featured",
        "emd-proscons",
        "эмd-breadcrumb",
        "emd-breadcrumb",
        "aria-current=\"page\"",
        "emd-reading-progress",
        "data-backtotop",
    ] {
        if needle.starts_with("эмd") {
            continue;
        }
        assert!(r.html.contains(needle), "missing {} in {}", needle, r.html);
    }
}

#[test]
fn json_invalid_is_error_not_panic() {
    let r = render_default("<json>{not json}</json>");
    assert!(r.has_errors(), "{:?}", r.diagnostics);
}

#[test]
fn if_var_frontmatter() {
    let src = "---\ntitle: Мой документ\ndraft: true\n---\n# Заголовок\n\n<if var=\"draft\" equals=\"true\">Это черновик по версии <var name=\"title\" />.<else>Опубликовано</else></if>\n";
    let r = render_default(src);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(
        r.metadata.get("title").map(|s| s.as_str()),
        Some("Мой документ")
    );
    assert!(
        r.html.contains("Это черновик по версии Мой документ."),
        "{}",
        r.html
    );
    assert!(!r.html.contains("Опубликовано"), "{}", r.html);

    let src2 = "---\ndraft: false\n---\n<if var=\"draft\" equals=\"true\">Черновик<else>Публичный <var name=\"missing\" default=\"текст\" /></else></if>\n";
    let out = html(src2);
    assert!(out.contains("Публичный текст"), "{}", out);
    assert!(!out.contains("Черновик"), "{}", out);
}

#[test]
fn include_reads_relative_file_and_detects_cycles() {
    let dir = std::env::temp_dir().join(format!("emd-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("part.md"), "Вставленный **текст**.\n").unwrap();
    std::fs::write(dir.join("cycle.md"), "<include src=\"cycle.md\" />\n").unwrap();

    let options = RenderOptions {
        base_dir: Some(dir.clone()),
        allow_include: true,
        ..RenderOptions::default()
    };
    let ok = Engine::with_options(options.clone()).render("<include src=\"part.md\" />\n");
    assert!(ok.diagnostics.is_empty(), "{:?}", ok.diagnostics);
    assert!(ok.html.contains("Вставленный"), "{}", ok.html);

    let cycle = Engine::with_options(options).render("<include src=\"cycle.md\" />\n");
    assert!(cycle.has_errors(), "{:?}", cycle.diagnostics);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn include_outside_folder_rejected() {
    let dir = std::env::temp_dir().join(format!("emd-test-out-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(std::env::temp_dir().join("emd-secret-test.md"), "secret").unwrap();
    let options = RenderOptions {
        base_dir: Some(dir.clone()),
        allow_include: true,
        ..RenderOptions::default()
    };
    let r = Engine::with_options(options).render("<include src=\"../emd-secret-test.md\" />\n");
    assert!(r.has_errors(), "{:?} {}", r.diagnostics, r.html);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_attr_types_validate() {
    let mut vars = HashMap::new();
    vars.insert("mode".to_string(), "fast".to_string());
    let _ = vars;
    clean("<progress value=\"5\" max=\"10\" />");
    let bad_url = render_default("<embed url=\"javascript:alert(1)\" />");
    assert!(bad_url.has_errors());
    let bad_date = render_default("<date value=\"2026-02-30\" />");
    assert!(bad_date.has_errors(), "{:?}", bad_date.diagnostics);
    assert!(
        bad_date.diagnostics.iter().any(|d| d.code == "DM108"),
        "{:?}",
        bad_date.diagnostics
    );
    let bad_num = render_default("<unit value=\"many\" />");
    assert!(bad_num.has_errors());
}

#[test]
fn run_tag_renders_runnable_blocks() {
    let js = render_default("<run lang=\"js\" title=\"Пример\">console.log(\"a < b\");</run>");
    assert!(js.diagnostics.is_empty(), "{:?}", js.diagnostics);
    assert!(js.html.contains("data-run"), "{}", js.html);
    assert!(js.html.contains("data-lang=\"js\""), "{}", js.html);
    assert!(
        js.html.contains("data-run-button"),
        "run button missing:\n{}",
        js.html
    );
    assert!(
        js.html.contains("sandbox=\"allow-scripts\""),
        "sandboxed iframe missing:\n{}",
        js.html
    );
    assert!(
        js.html.contains("console.log"),
        "code missing:\n{}",
        js.html
    );
    assert!(
        !js.html.contains("console.log(\"a < b\")"),
        "code must be escaped:\n{}",
        js.html
    );

    let py = render_default("<playground lang=\"py\">print('hi')</playground>");
    assert!(py.html.contains("data-lang=\"python\""), "{}", py.html);

    let rs = render_default("<run lang=\"rust\">fn main() {}</run>");
    assert!(rs.html.contains("data-lang=\"rust\""), "{}", rs.html);
    assert!(rs.html.contains("play.rust-lang.org"), "{}", rs.html);

    let html_block = render_default("<run lang=\"html\" auto=\"true\"><b>жирный</b></run>");
    assert!(
        html_block.html.contains("data-auto=\"true\""),
        "{}",
        html_block.html
    );
    assert!(
        html_block.html.contains("emd-run__frame"),
        "{}",
        html_block.html
    );

    let shell = render_default("<run lang=\"bash\">echo hi</run>");
    assert!(
        !shell.html.contains("data-run-button"),
        "shell must not be runnable:\n{}",
        shell.html
    );
    assert!(shell.html.contains("не запускается"), "{}", shell.html);
}

#[test]
fn unsafe_urls_rejected_in_new_tags() {
    for src in [
        "<user name=\"A\" href=\"javascript:alert(1)\" />",
        "<map lat=\"1000\" lon=\"0\" />",
        "<file src=\"javascript:alert(1)\" />",
        "<embed url=\"ftp://example.com\" />",
    ] {
        let r = render_default(src);
        assert!(r.has_errors(), "{} -> {:?}", src, r.diagnostics);
    }
}
