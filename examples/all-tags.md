---
title: Все теги enhanced-markdown
---

# Все теги enhanced-markdown

<toc from="2" to="3" />

## Встроенные элементы: выделения

<callout type="warning" title="Callout">Обычный блок с **Markdown** внутри.</callout>

<note>Заметка note.</note>

<tip>Совет tip.</tip>

<warning>Предупреждение warning.</warning>

<danger>Опасность danger.</danger>

<important>Важно important.</important>

<success>Успех success.</success>

<spoiler title="Spoiler">Скрытый текст spoiler.</spoiler>

<toggle title="Toggle">Скрытый текст toggle.</toggle>

<panel title="Panel">Текст панели panel.</panel>

## Встроенные элементы: структура

<tabs>
<tab title="Первый">Первый таб.</tab>
<tab title="Второй">Второй таб.</tab>
</tabs>

<accordion>
<panel title="Панель 1">Ответ 1</panel>
<item title="Панель 2">Ответ 2 через item</item>
</accordion>

<columns cols="3">
<col>Колонка col 1</col>
<column>Колонка column 1</column>
<col>Колонка col 2</col>
</columns>

<cards cols="2">
<card title="Карточка" description="Описание карточки" href="https://example.com">Текст карточки.</card>
</cards>

## Встроенные элементы: строчные, медиа, код

Статус <badge color="green">NEW</badge>, клавиша <kbd>Ctrl+S</kbd>, <highlight>подсветка</highlight>, иконка <icon name="star" />.

<youtube id="dQw4w9WgXcQ" />

<vimeo id="76979871" />

<video src="https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4" poster="https://example.com/poster.jpg">Видео video</video>

<audio src="https://interactive-examples.mdn.mozilla.net/media/cc0-audio/t-rex-roar.mp3" />

<figure src="https://example.com/image.png" alt="Картинка figure" caption="Подпись figure" width="320px" />

<image src="https://example.com/image2.png" alt="Картинка image" caption="Подпись image" align="left" width="240px" />

<codeblock lang="rust" filename="main.rs" copy>
fn main() { println!("all tags"); }
</codeblock>

<run lang="js" title="Запуск JavaScript" auto="true">
console.log("Привет из запущенного кода!");
</run>

<run lang="html" title="Запуск HTML">
<b>Жирный</b> текст из запущенного HTML.
</run>

<run lang="python" title="Python">
print("Привет из Python!")
</run>

<playground lang="rust" title="Rust">
fn main() { println!("Привет из Rust!"); }
</playground>

<run lang="bash">
echo "Команды отсюда не запускаются"
</run>

<mermaid>
graph TD
    A-->B
</mermaid>

Формула $x^2 + y^2$ и <math inline="true">a^2+b^2=c^2</math>:

<math>\frac{1}{2}</math>

## Новые текстовые теги

<abbr title="Расширяемый язык разметки">MD+</abbr>

<ruby>東京<rt>Tōkyō</rt></ruby>

<date value="2026-12-20" format="long" relative="true" />

<user name="Анна Соколова" role="автор" status="online" href="https://example.com" />

<tooltip text="Подсказка">слово с подсказкой</tooltip>

<blur>скрытый текст</blur>

<copy>cargo test</copy>

<shortcut keys="ctrl+shift+p" />

<color value="#2563EB" />

<unit value="16" from="px" to="rem" />

## Интерактивный текст

<rating value="4.5" max="5" />

<rating value="3" max="5" readonly="false" />

<progress value="70" max="100" label="Готово" />

<counter to="10000" suffix="+" />

<timer mode="countdown" seconds="90" label="Перерыв" />

## Структура страницы

<hero title="Hero" subtitle="Подзаголовок hero" href="https://example.com" button="Кнопка">Текст hero.</hero>

<section title="Раздел section" id="razdel-section">Текст раздела.</section>

<grid cols="3" gap="0.75rem">
<cell span="2">Широкая cell.</cell>
<cell>Обычная cell.</cell>
</grid>

<steps>
<step title="Шаг 1" state="done">Готово.</step>
<step title="Шаг 2" state="current">Сейчас.</step>
</steps>

<timeline>
<event date="2026-01-01" title="Событие">Текст события.</event>
</timeline>

## Медиа и данные

<gallery cols="2">
<image src="https://example.com/a.png" alt="Первая" />
<image src="https://example.com/b.png" alt="Вторая" />
</gallery>

<before-after before="https://example.com/before.png" after="https://example.com/after.png" alt="До и после" />

<qrcode value="https://example.com" caption="Пример QR" />

<chart type="bar" title="График bar">
<row label="Янв" value="10" color="#2563EB" />
<row label="Фев" value="20" />
</chart>

<chart type="line">
<row label="A" value="1" />
<row label="B" value="4" />
</chart>

<chart type="pie">
<row label="A" value="1" />
<row label="B" value="3" />
</chart>

<csv-table search="true" sort="true" caption="Таблица">
name,price
Хлеб,50
Молоко,80
</csv-table>

<map lat="55.75" lon="37.61" zoom="11" label="Москва" />

<embed url="https://example.com" title="Example" height="220" />

<file src="_shared-test.md" name="Служебный файл" meta="Markdown" />

<playlist title="Плейлист">
<track src="https://interactive-examples.mdn.mozilla.net/media/cc0-audio/t-rex-roar.mp3" title="Трек 1" artist="Исполнитель" />
</playlist>

<video-chapters src="https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4">
<chapter time="0:01" title="Начало" />
<chapter time="0:03" title="Конец" />
</video-chapters>

## Обучение и опросы

<quiz title="Тест">
<question text="2 + 2?" answer="4" explain="Потому что 4.">
<option value="3">3</option>
<option value="4">4</option>
</question>
<question type="multiple" text="Что верно?" answer="да|нет2">
<option value="да">Да</option>
<option value="нет2">Тоже да</option>
</question>
</quiz>

<flashcard front="Что такое MVP?" back="Минимальная рабочая версия" />

<fill-blank>Столица Франции — <blank answer="Париж" />.</fill-blank>

<checklist title="Дела">
<item done="true">Сделано</item>
<item>Осталось</item>
</checklist>

<ul><list-item>Служебный пункт list-item</list-item></ul>

<poll id="all-tags-poll" title="Опрос">
<option votes="5">Вариант A</option>
<option votes="2">Вариант B</option>
</poll>

<dialog title="Окно" button="Открыть окно">Текст всплывающего окна.</dialog>

## Документация для разработчиков

<api method="POST" path="/items" status="201" auth="Bearer" title="Создать">Описание команды.</api>

<diff title="main.rs">
-старая строка
+новая строка
 общий контекст
</diff>

<diff view="split">
-a
+b
</diff>

<json title="JSON">{"ok": true, "items": [1, 2, 3]}</json>

<file-tree root="проект">
src/
  main.rs
ui/
  index.html
</file-tree>

## Служебные и продуктовые

<commit hash="a1b2c3d" message="Тестовый коммит" author="Анна" date="2026-12-20" url="https://example.com" />

<terminal title="Терминал">
<cmd>cargo test</cmd>
<out>все проверки пройдены</out>
</terminal>

<recipe title="Чай" servings="2" time="5 мин">
<ingredient amount="200" unit="мл" name="воды" />
<ingredient amount="1/2" unit="ст. л." name="заварки" />
<recipe-step>Вскипятить воду и заварить чай.</recipe-step>
</recipe>

<pricing>
<plan title="Старт" price="0" currency="₽" period="мес" features="1 проект|Базовые теги" href="https://example.com" />
<plan title="Про" price="990" currency="₽" period="мес" features="Все теги" href="https://example.com" featured />
</pricing>

<pros-cons>
<pros><item>Быстро</item></pros>
<cons><item>Нужна сборка для окна</item></cons>
</pros-cons>

<breadcrumb>
<crumb href="https://example.com">Главная</crumb>
<crumb current="yes">Все теги</crumb>
</breadcrumb>

<reading-progress />

<backtotop threshold="300" />

<include src="_shared-test.md" />

<if var="title" equals="Все теги enhanced-markdown">Виден текст условия if.<else>Виден текст else.</else></if>

Переменная из шапки: <var name="title" />.
