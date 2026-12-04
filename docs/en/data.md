# Data and engine

How `$` is built, what values look like, escaping / cache / render APIs. Tag syntax: [Syntax](syntax.md). Web wiring: [Integrations](integrations.md).

## Building `$`

Three equivalent constructors:

```rust
use rof::{rof_ctx, RofContext};
use serde::Serialize;

#[derive(Serialize)]
struct Page { title: String }

let page = Page { title: "ROF".into() };
let ctx = RofContext::from_ser(&page)?;
let ctx = RofContext::from_str("{ title: 'ROF' }", None)?;
let ctx = rof_ctx!(page);
let ctx = rof_ctx!({ title: "ROF", n: 1 + 2, ok: true, items: ["a", "b"] });
```

`rof_ctx!` accepts numbers, strings, booleans, `null`, arrays, objects, and identifiers that implement `Serialize`. Prefer the macro over hand-written `from_ser` in most code.

`RofContext` is `Clone` (root `$` is a cheap `Rc` bump). To skip serde on later renders:

```rust
let ctx = rof_ctx!(page);
let data = ctx.data().clone();
rof.render("page", ctx.clone(), &mut buf)?;
rof.render_value("page", data, &mut buf)?;
```

## Runtime types

| `typeof(x)` | Value |
|---|---|
| `undefined` | missing field, unset name, failed `find` |
| `null` | JSON / literal `null` |
| `boolean` | `true` / `false` |
| `number` | `i64` or `f64` (including `Infinity`) |
| `string` | Unicode; `.length` = `.chars().count()` |
| `array` | ordered list |
| `object` | `BTreeMap` key order |
| `date` | chrono datetime |
| `regexp` | `re(...)` |
| `range` | `range(...)` |
| `function` | arrow or a bound method |

Printing a value uses `Display`: arrays join with commas, objects print `[object Object]`, functions print `function(){ [native code] }`. For structured text use `json_stringify` (object keys whose value is `undefined` are dropped).

## Auto-escape

Static template text is never escaped. `{% expr %}` follows that template’s `AutoEscape`.

Default is `AutoEscape::None`. Turn HTML escaping on for the engine or one template:

```rust
use rof::{AutoEscape, Rof, RofOptions, TemplateOptions, rof_ctx};

let mut rof = Rof::new(RofOptions {
  auto_escape: AutoEscape::Html,
  ..Default::default()
});
rof.add_template_with(
  "mail.txt",
  "Hello {%$.name%}",
  TemplateOptions::new().auto_escape(AutoEscape::None),
)?;
// in the template: {%safe($.html)%}
```

`Html` escapes `& < > " '`. `set_template_options` can change a registered template later (cached files are dropped and recompiled on next use).

## Named vs file vs one-shot code

```rust
// Named (stored on the engine, frozen with Arc<Rof>)
rof.add_template("home", "<h1>{%$.title%}</h1>")?;
rof.render("home", ctx, &mut buf)?;

// File (relative to template_dir; compiled on first render by default)
let rof = Rof::new(RofOptions {
  template_dir: "views".into(),
  preload: false,
  ..Default::default()
});
rof.render("home.rof", ctx, &mut buf)?;
rof.add_file_template("home.rof")?;
rof.clear_file_cache();
rof.preload()?;

// One-shot source (cached by source hash)
rof.render_code("Hi {%$.name%}", ctx, &mut buf)?;
rof.render_code_with(code, ctx, &mut buf, TemplateOptions::new().auto_escape(AutoEscape::Html))?;
```

`include` inside a file template resolves against **that file’s directory**. Named-template includes look up other named templates first, then a file path.

## watch (`dev` feature, on by default)

`watch` marks matching paths stale; the **next render** recompiles from disk. Other cached files stay. Call it on `&mut self` **before** sharing `Arc<Rof>`.

```rust
rof.watch(&WatchOptions::builder().add_exclude("*.tmp").add_exclude("*.swp").build())?;
```

Exclude patterns are globs relative to `template_dir`.

## Render APIs

| Method | Role |
|---|---|
| `render(key, ctx, &mut W)` | named or file |
| `render_value(key, RofValue, &mut W)` | existing `$` |
| `render_code(src, ctx, &mut W)` | string source |
| `render_code_with(..., TemplateOptions)` | with this render’s escape |
| `render_code_value(src, RofValue, &mut W)` | source + existing `$` |

`W: std::io::Write`. `Vec<u8>` is the usual sink; a file or custom writer works too.

## `RofOptions`

| Field | Default | Meaning |
|---|---|---|
| `template_dir` | process cwd | file-template root |
| `left_delimiter` | `"{%"` | left delimiter |
| `right_delimiter` | `"%}"` | right delimiter |
| `auto_escape` | `None` | output escape when not overridden |
| `preload` | `false` | compile the directory at construction |

## Cargo features

| Feature | Default | Contents |
|---|---|---|
| `dev` | on | `notify` watching + `glob` excludes |

Disable with `rof = { version = "0.1", default-features = false }`. No `watch`.

See also: [Syntax](syntax.md) · [Examples](examples.md) (escape, files, watch) · [Web](integrations.md) · [Coverage](coverage.md) · [Benchmarks](benchmarks.md) (`escape` / `page` groups turn HTML escape on)
