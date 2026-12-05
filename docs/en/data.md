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

`rof_ctx!` accepts numbers, strings, booleans, `null`, arrays, objects, and identifiers that implement `Serialize`. Prefer the macro over hand-written `from_ser` in most code. `rof_ctx!()` is an empty object (`typeof($)` → `"object"`), not `undefined`.

`RofContext` / `RofValue` are `!Send` (per-request `Rc` tree). `RofContext` is `Clone` (root `$` is a cheap `Rc` bump). To skip serde on later renders:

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
| `object` | insertion order |
| `date` | chrono datetime |
| `regexp` | `re(...)` |
| `range` | `range(...)` |
| `function` | arrow or a bound method |

Printing a value uses `Display`: arrays join with commas, objects print `[object Object]`, ranges print `[object Range]`, functions print `function(){ [native code] }`. Cyclic or very deep arrays stop at 8 levels with `...`. For structured text use `json_stringify` (object keys whose value is `undefined` are dropped; circular structures and nesting deeper than 32 error). Object `for-in` / `object_keys` follow insertion order: template literals and serde structs keep the order they were written; a `BTreeMap` converts in sorted-key order; a `HashMap` has no defined order. Integer-index keys are not pulled to the front the way ES2015 does.

## Auto-escape

Static template text is never escaped. `{% expr %}` follows that template’s `AutoEscape`.

Default is `AutoEscape::None`. HTML apps should call `Rof::html()` (or `RofOptions::html()`). You can still override a single template:

```rust
use rof::{AutoEscape, Rof, TemplateOptions, rof_ctx};

let mut rof = Rof::html();
rof.add_template_with(
  "mail.txt",
  "Hello {%$.name%}",
  TemplateOptions::new().auto_escape(AutoEscape::None),
)?;
// in the template: {%safe($.html)%}
```

`Html` escapes `& < > " '`. `safe(value)` / `RofValue::into_safe` is a trust boundary: only mark markup you generated or already sanitized. `set_template_options` can change a registered template later (cached files are dropped and recompiled on next use).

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

`include` inside a file template resolves against **that file’s directory**. Named-template includes look up other named templates first, then a file path. Resolved file paths must stay under `template_dir`.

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
| `template_dir` | process cwd | file-template root; `include` of files must stay under this directory |
| `left_delimiter` | `"{%"` | left delimiter |
| `right_delimiter` | `"%}"` | right delimiter |
| `auto_escape` | `None` | output escape when not overridden; use `Rof::html()` for HTML |
| `preload` | `false` | compile the directory at construction |
| `allow_dynamic_include` | `false` | allow `{%include(expr)%}` when the name is not a string literal |
| `report_errors` | `false` | print codespan diagnostics to stderr on compile/render failure |

`TemplateError` / `RuntimeError` `Display` is a one-line sentence (`the variable 'x' is undefined`, `map() expects a function, got number`). Byte offsets stay on the error value. Leave `report_errors` off in servers so logs stay clean; turn it on locally to get a highlighted snippet (color when stderr is a TTY). Compile failures are labeled “compiling the template failed”; render failures “rendering the template failed”.

## Cargo features

| Feature | Default | Contents |
|---|---|---|
| `dev` | on | `notify` watching + `glob` excludes |

Disable with `rof = { version = "0.1", default-features = false }`. No `watch`.

See also: [Syntax](syntax.md) · [Examples](examples.md) (escape, files, watch) · [Web](integrations.md) · [Coverage](coverage.md) · [Benchmarks](benchmarks.md) (`escape` / `page` groups turn HTML escape on)
