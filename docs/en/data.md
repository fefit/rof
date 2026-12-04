# Data, auto-escape, and cache

## Building `$`

Three equivalent ways to build `RofContext`:

```rust
use rof::{rof_ctx, RofContext};
use serde::Serialize;

#[derive(Serialize)]
struct Page { title: String }

let page = Page { title: "ROF".into() };
let ctx = RofContext::from_ser(&page)?;
let ctx = RofContext::from_str("{ title: 'ROF' }", None)?;
let ctx = rof_ctx!(page);
let ctx = rof_ctx!({ title: "ROF", n: 1 + 2 });
```

`rof_ctx!` accepts literals, arrays, objects, `null` / `true` / `false`, and identifiers that implement `Serialize`.

`RofContext` is `Clone` (root `$` is a cheap `Rc` bump). To skip serde on later renders:

```rust
let ctx = rof_ctx!(page);
let data = ctx.data().clone();
rof.render("page", ctx.clone(), &mut buf)?;
rof.render_value("page", data, &mut buf)?;
```

## Auto-escape

Static template text is never escaped. `{% expr %}` follows the template's `AutoEscape`.

Default is `AutoEscape::None`. Enable HTML escaping on the engine or per template:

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
// Trusted HTML: {%safe($.html)%}
```

## Named vs file templates

```rust
rof.add_template("home", "<h1>{%$.title%}</h1>")?;
rof.render("home", ctx, &mut buf)?;

let rof = Rof::new(RofOptions {
  template_dir: "views".into(),
  preload: false, // default; do not walk cwd
  ..Default::default()
});
rof.render("home.rof", ctx, &mut buf)?; // compiled on first use
rof.add_file_template("home.rof")?;     // compile now
rof.clear_file_cache();
rof.preload()?;
```

Relative file names resolve against `template_dir`. Includes inside a file template resolve against that file's directory.

With the `dev` feature (on by default), `watch` marks matching file-cache entries stale so the next render recompiles:

```rust
rof.watch(&WatchOptions::builder().add_exclude("*.tmp").build())?;
```

Call `watch` on `&mut self` before sharing `Arc<Rof>`.
