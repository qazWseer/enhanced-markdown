---
title: Все теги
draft: false
---

# Все теги

<toc from="2" to="2" />

Здесь собраны встроенные элементы ядра и 50 новых. Примеры ниже — живые: страница собрана этим же ядром, поэтому результат можно крутить прямо здесь (вкладки, опросы и тесты работают в браузере при включённом JS).

## Встроенные элементы ядра

### Выделения: callout, spoiler, panel

```markdown
<callout type="warning" title="Осторожно">Текст</callout>
<note>Короткая заметка</note>
<spoiler title="Подробности">Скрыто</spoiler>
<panel title="Панель">Содержимое</panel>
```

<callout type="warning" title="Осторожно">Это <b>важно</b>.</callout>

<note>Короткая заметка без своего заголовка.</note>

<spoiler title="Подробности">Скрытый текст, который раскрывается.</spoiler>

<tip>Совет из алиаса tip.</tip>

### Структура: tabs, accordion, columns, cards

<tabs>
<tab title="Первый">Содержимое **первого** таба.</tab>
<tab title="Второй">Содержимое второго таба.</tab>
</tabs>

<accordion>
<panel title="Вопрос 1">Ответ 1</panel>
<panel title="Вопрос 2">Ответ 2</panel>
</accordion>

<columns cols="2">
<col>Левая колонка</col>
<col>Правая колонка</col>
</columns>

<cards cols="2">
<card title="Документация" href="https://example.com" description="Ссылка наружу">Текст карточки</card>
<card title="Вторая карточка" icon="★">Ещё текст</card>
</cards>

### Inline: badge, kbd, highlight, icon

Статус <badge color="green">NEW</badge>, клавиша <kbd>Ctrl+S</kbd>, <highlight>важное место</highlight> и иконка <icon name="check" />.

### Медиа: youtube, vimeo, video, audio

<youtube id="dQw4w9WgXcQ" />

<video src="https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4" poster="https://example.com/poster.jpg">Короткое видео</video>

<audio src="https://interactive-examples.mdn.mozilla.net/media/cc0-audio/t-rex-roar.mp3" />

<figure src="https://example.com/image.png" alt="Пример картинки" caption="Подпись под картинкой" align="center" width="320px" />

### Запуск кода: `<run>`

Блок кода с кнопкой «Запустить». JavaScript и HTML выполняются прямо в браузере в защищённой рамке (песочнице), Python — через Pyodide, а Rust отправляется на play.rust-lang.org; нужна только кнопка пользователя и, для последних двух, интернет. Остальные языки показываются без кнопки запуска.

<run lang="js" title="Живой пример на JavaScript" auto="true">
console.log("Привет из запущенного кода!");
console.log({-tags: 3, ok: true});
</run>

```markdown
<run lang="python">print("Привет!")</run>
<run lang="rust">fn main() { println!("Привет!"); }</run>
<run lang="bash">echo "не запускается"</run>
```

Свойства: `lang` (js, html, python, rust и алиасы), `title`, `filename`, `auto` (запустить при открытии страницы), `copy`, `height` (высота результата для js/html).

### Код, схемы и математика

<codeblock lang="rust" filename="main.rs" copy>
fn main() {
    println!("hello, enhanced-markdown");
}
</codeblock>

<mermaid>
graph TD
    A[Старт] --> B[Готово]
</mermaid>

Формула $E = mc^2$ и блочная:

$$
\int_0^\infty e^{-x^2} dx = \frac{\sqrt{\pi}}{2}
$$

<math inline="true">a^2 + b^2 = c^2</math>

## Новые текстовые теги

### `<abbr>` сокращение

<abbr title="Расширяемый язык разметки">MD+</abbr>

### `<ruby>` подсказка над текстом

<ruby>東京<rt>Tōkyō</rt></ruby>

### `<date>` дата

<date value="2026-12-20" format="long" relative="true" />

### `<user>` человек

<user name="Анна Соколова" role="автор" status="online" href="https://example.com" />

### `<tooltip>` подсказка

<tooltip text="Горячая клавиша для сохранения">Ctrl+S</tooltip>

### `<blur>` скрытый текст

<blur>секретный текст</blur>

### `<copy>` копирование

<copy>cargo test --release</copy>

### `<shortcut>` горячая клавиша

<shortcut keys="ctrl+shift+p" />

### `<color>` цвет

<color value="#2563EB" />

### `<unit>` единицы измерения

<unit value="16" from="px" to="rem" /> — нажмите, чтобы перевести.

## Интерактивный текст

### `<rating>` оценка

<rating value="4.5" max="5" /> и интерактивная: <rating value="3" max="5" readonly="false" />

### `<progress>` прогресс

<progress value="70" max="100" label="Готово" />

### `<counter>` растущее число

<counter to="10000" suffix="+" />

### `<timer>` таймер

<timer mode="countdown" seconds="90" label="Перерыв" />

## Структура страницы

### `<hero>` большой первый экран

<hero title="Заголовок страницы" subtitle="Короткое описание" href="https://example.com" button="Подробнее">Текст под заголовком.</hero>

### `<section>` раздел с якорем

<section title="Пример раздела" id="primer-razdela">Содержимое раздела. Заголовок попадёт в оглавление, а сам раздел получит ссылку-якорь.</section>

### `<toc>` оглавление

<toc from="2" to="2" />

### `<grid>` и `<cell>` сетка

<grid cols="3" gap="0.75rem">
<cell span="2">Широкая ячейка на две колонки.</cell>
<cell>Обычная ячейка.</cell>
</grid>

### `<steps>` и `<step>` шаги

<steps>
<step title="Подготовить файлы" state="done">Собрать исходники.</step>
<step title="Собрать программу" state="current">Запустить сборку.</step>
<step title="Проверить результат" state="todo">Открыть готовый файл.</step>
</steps>

### `<timeline>` и `<event>` лента событий

<timeline>
<event date="2026-01-01" title="Старт">Проект начат.</event>
<event date="2026-12-20" title="Релиз">Первая готовая версия.</event>
</timeline>

## Медиа и данные

### `<gallery>` галерея

<gallery cols="2">
<image src="https://example.com/a.png" alt="Первая картинка" />
<image src="https://example.com/b.png" alt="Вторая картинка" />
</gallery>

### `<before-after>` сравнение картинок

<before-after before="https://example.com/before.png" after="https://example.com/after.png" alt="До и после" />

### `<qrcode>` QR-код

<qrcode value="https://example.com" caption="example.com" />

### `<chart>` график

<chart type="bar" title="Продажи по месяцам">
<row label="Янв" value="10" />
<row label="Фев" value="25" />
<row label="Мар" value="18" />
</chart>

<chart type="pie">
<row label="Код" value="60" />
<row label="Текст" value="30" />
<row label="Прочее" value="10" />
</chart>

### `<csv-table>` таблица из CSV

<csv-table search="true" sort="true" caption="Цены">
name,price
Хлеб,50
Молоко,80
Сыр,320
</csv-table>

### `<map>` карта

<map lat="55.75" lon="37.61" zoom="11" label="Москва" />

### `<embed>` встроенная страница

<embed url="https://example.com" title="Example" height="220" />

### `<file>` карточка файла

<file src="_shared/note.md" name="Пример файла" meta="Markdown · служебный файл документации" />

### `<playlist>` список аудио

<playlist title="Демо-плейлист">
<track src="https://interactive-examples.mdn.mozilla.net/media/cc0-audio/t-rex-roar.mp3" title="Рёв" artist="MDN" />
</playlist>

### `<video-chapters>` видео с главами

<video-chapters src="https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4">
<chapter time="0:01" title="Начало" />
<chapter time="0:03" title="Середина" />
</video-chapters>

## Обучение и опросы

### `<quiz>` тест

<quiz title="Мини-проверка">
<question text="Сколько будет 2 + 2?" answer="4" explain="Потому что 2 + 2 = 4.">
<option value="3">Три</option>
<option value="4">Четыре</option>
</question>
<question type="multiple" text="Что относится к Markdown?" answer="заголовки|списки">
<option value="заголовки">Заголовки</option>
<option value="таблицы-заголовки">Таблицы-заголовки</option>
<option value="списки">Списки</option>
</question>
</quiz>

### `<flashcard>` карточка

<flashcard front="Что такое MVP?" back="Минимальная рабочая первая версия" />

### `<fill-blank>` пропуски

<fill-blank>Столица Франции — <blank answer="Париж" />, а Италии — <blank answer="Рим" />.</fill-blank>

### `<checklist>` список дел

<checklist title="Релиз">
<item done="true">Код написан</item>
<item done="true">Тесты проходят</item>
<item>Документация обновлена</item>
</checklist>

### `<poll>` опрос

<poll id="editor-demo" title="Ваш любимый редактор?">
<option votes="7">VS Code</option>
<option votes="2">Другой</option>
<option votes="1">Блокнот</option>
</poll>

### `<dialog>` всплывающее окно

<dialog title="Подтверждение" button="Открыть окно">Текст всплывающего окна. Закрывается крестиком или клавишей Esc.</dialog>

## Документация для разработчиков

### `<api>` описание команды

<api method="GET" path="/users/{id}" status="200 OK" auth="Bearer token" title="Получить пользователя">Возвращает пользователя по идентификатору.</api>

### `<diff>` сравнение кода

<diff title="main.rs">
-Let x = 1;
+let x = 2;
 общий контекст
</diff>

### `<json>` просмотр JSON

<json title="Ответ сервера">{"user": {"name": "Анна", "tags": ["a", "b"]}, "ok": true}</json>

### `<file-tree>` дерево файлов

<file-tree root="проект">
src/
  main.rs
  lib.rs
ui/
  index.html
</file-tree>

## Служебные и продуктовые

### `<commit>` коммит

<commit hash="a1b2c3d" message="Исправлена сборка окна" author="Анна" date="2026-12-20" />

### `<terminal>` терминал

<terminal title="PowerShell">
<cmd>cargo test</cmd>
<out>test result: ok. 59 passed</out>
</terminal>

### `<recipe>` рецепт

<recipe title="Блины" servings="4" time="30 мин">
<ingredient amount="200" unit="г" name="мука" />
<ingredient amount="1/2" unit="ст. л." name="сахара" />
<recipe-step>Смешать всё и испечь блины.</recipe-step>
</recipe>

### `<pricing>` тарифы

<pricing>
<plan title="Старт" price="0" currency="₽" period="мес" features="1 проект|Базовые теги" href="https://example.com" />
<plan title="Про" price="990" currency="₽" period="мес" features="100 проектов|Все теги|Поддержка" href="https://example.com" featured />
</pricing>

### `<pros-cons>` плюсы и минусы

<pros-cons>
<pros><item>Быстро собирается</item><item>Работает без интернета</item></pros>
<cons><item>Нужен компонент Visual Studio для окна</item></cons>
</pros-cons>

### `<breadcrumb>` путь по разделам

<breadcrumb>
<crumb href="index.html">Главная</crumb>
<crumb href="tags.html">Теги</crumb>
<crumb current="yes">Все теги</crumb>
</breadcrumb>

### `<reading-progress>` полоса чтения

<reading-progress />

### `<backtotop>` кнопка наверх

<backtotop threshold="300" />

### `<include>` вставка файла

<include src="_shared/note.md" />

### `<if>` условие

<if var="draft" equals="true">Сейчас показан черновик.<else>Сейчас показан опубликованный вариант, потому что draft=false.</else></if>
