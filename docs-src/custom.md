---
title: Свои элементы
---

# Свои элементы

<toc from="2" to="2" />

Новых элементов можно добавить двумя способами: кодом на Rust и шаблоном в файле `emd.toml` без кода. В обоих случаях элемент сразу получает проверку свойств, диагностику и место в подсказках редактора.

## Способ 1. Компонент на Rust

Реализуйте трейт `Component` и зарегистрируйте его в реестре:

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
            AttrSpec::boolean("featured"),
        ]
    }

    fn render(&self, _ctx: &mut RenderCtx, i: &ComponentInput) -> Result<String, String> {
        Ok(format!(
            "<article class=\"price-card{}\"><h3>{}</h3><b>{} {}</b>{}</article>",
            if i.attrs.get_bool("featured", false) { " featured" } else { "" },
            enhanced_markdown::escape_html(i.attrs.get_str("title").unwrap_or("")),
            enhanced_markdown::escape_html(i.attrs.get_str("price").unwrap_or("0")),
            enhanced_markdown::escape_html(i.attrs.get_str("currency").unwrap_or("₽")),
            i.html,
        ))
    }
}

let mut registry = Registry::with_builtins();
registry.register("price-card", Arc::new(PriceCard))?;
let engine = Engine::with_registry(registry, Default::default());
let out = engine.render("<price-card title=\"Тариф\" price=\"990\">Описание</price-card>");
assert!(out.diagnostics.is_empty());
```

Полный рабочий пример с проверками лежит в `tests/custom_component.rs` в корне проекта.

Что важно помнить:

- `input.html` — содержимое уже подготовлено по режиму элемента: для `markdown` это готовый HTML, для `plain` — экранированный текст, для `raw` — исходник, для `leaf` — пусто.
- Текст свойств всегда экранируйте функциями `escape_html` / `escape_attr`.
- `ctx.render_markdown(text)` рендерит вложенный кусок, `ctx.split_children(raw)` делит контейнер на прямых детей (табы, карточки).
- Возврат `Err(...)` не роняет программу: место превращается в блок с ошибкой, а причина попадает в диагностику с кодом `DM003`.
- Имя стандартного HTML-тега зарегистрировать нельзя, для сознательного перекрытия есть `register_override`.

## Способ 2. Шаблон в emd.toml

Простой элемент можно описать без Rust. Создайте `emd.toml` рядом с документом:

```toml
[[components]]
name = "price-card"
content_mode = "markdown"
template = "<article class=\"price-card\"><h3>{{attr:title}}</h3><b>{{attr:price}} {{attr:currency}}</b>{{content}}</article>"

[[components.schema]]
name = "title"
type = "text"
required = true

[[components.schema]]
name = "price"
type = "integer"
required = true

[[components.schema]]
name = "currency"
type = "text"
default = "₽"
```

Доступные места в шаблоне:

| Место | Что подставится |
|---|---|
| `{{content}}` | подготовленное содержимое (HTML для markdown, экранированный текст для raw/plain) |
| `{{content_raw}}` | исходное содержимое с HTML-экранированием |
| `{{attr:имя}}` | значение свойства с экранированием для атрибута |
| `{{tag}}` | имя тега как в тексте |

Конфиг ищется от папки документа вверх до корня диска, но не дальше 20 папок. В командной программе путь можно указать явно: `--config путь\к\emd.toml`.

## Тот же файл отвечает за настройки

В `emd.toml` живут значения по умолчанию и переменные документа:

```toml
title = "Мой документ"
standalone = true
with_js = true
theme = "dark"
strict = false

[variables]
version = "1.0"
```

Флаги командной строки всегда сильнее файла настроек. Имена переменных доступны тегам `<var>` и `<if>`.

## Проверка своего элемента

Перед использованием проверьте документ: `emd check файл.md` покажет ошибки свойств с кодами `DM101`–`DM111`. В окне приложения те же ошибки кликаются и ведут на нужную строку.
