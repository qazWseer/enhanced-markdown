# enhanced-markdown — demo

Обычный Markdown работает как раньше: **жирный**, списки, таблицы.

| A | B |
|---|---|
| 1 | 2 |

<callout type="warning" title="Внимание">
Это callout с вложенными элементами: <badge color="red">важно</badge>
и клавишей <kbd>Ctrl+S</kbd>.
</callout>

<note>Обычная заметка без заголовка — тип подставится из имени тега.</note>

<spoiler title="Спойлер">Скрытый текст с *markdown*.</spoiler>

<tabs>
<tab title="Первый">Содержимое первого таба.</tab>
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

<youtube id="dQw4w9WgXcQ" />

<mermaid>
graph TD
    A[Старт] --> B[enhanced-markdown]
    B --> C{Готово?}
    C -->|да| D[HTML]
    C -->|нет| B
</mermaid>

Формула инлайн: $E = mc^2$. Блочная:

$$
\int_0^\infty e^{-x^2} dx = \frac{\sqrt{\pi}}{2}
$$

<codeblock lang="rust" filename="main.rs" copy>
fn main() {
    println!("hello, enhanced-markdown");
}
</codeblock>

<figure src="https://example.com/image.png" alt="Пример" caption="Подпись" width="640px" />

Видео локально: <video src="movie.mp4" poster="poster.jpg" />

Иконка <icon name="check" /> и подсветка <highlight>важного</highlight>.
