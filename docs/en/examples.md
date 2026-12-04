# Examples

Run the crates in this repo:

```bash
cargo run --example basic       # named templates, HTML escape, include, custom fn
cargo run --example axum        # http://127.0.0.1:3000
cargo run --example actix
cargo run --example concurrent  # Arc<Rof> across threads
```

## Named template + serde data

```rust
use rof::{rof_ctx, AutoEscape, Rof, RofOptions};
use serde::Serialize;

#[derive(Serialize)]
struct Page<'a> {
  title: &'a str,
  items: Vec<&'a str>,
}

let mut rof = Rof::new(RofOptions {
  auto_escape: AutoEscape::Html,
  ..Default::default()
});
rof.add_template(
  "page",
  "<h1>{%$.title%}</h1><ul>{%for(item in $.items)%}<li>{%item%}</li>{%/for%}</ul>",
)?;
let mut html = Vec::new();
rof.render(
  "page",
  rof_ctx!(Page { title: "ROF", items: vec!["a", "b"] }),
  &mut html,
)?;
```

## File templates

```rust
use rof::{rof_ctx, Rof, RofOptions};
use std::path::PathBuf;

let rof = Rof::new(RofOptions {
  template_dir: PathBuf::from("views"),
  ..Default::default()
});
let mut buf = Vec::new();
rof.render("home.rof", rof_ctx!({ title: "Hi" }), &mut buf)?;
```

`$.title` reads from the root object. Missing fields are `undefined`.

## Include, capture, and `safe`

```
{%include("header", $)%}
{%card = include("card", { title: $.name })%}
<div>{%card%}</div>
<p>trusted: {%safe($.html)%}</p>
```

Assignment `h = include(...)` captures the child output as a string. If the child uses HTML auto-escape, the captured string is marked safe so the parent does not escape it twice.

## Filters vs methods

ROF is not Jinja. Write `{%safe($.html)%}` and `{%$.items.join(',')%}`, not `{% $.html | safe %}`. The pipe operator is JavaScript-style:

```
{%[1, 2, 3] |> ((xs) => xs.join("-"))(%)%}
```

`%` inside the right-hand side is the piped value.

## Custom function (closure)

```rust
use rof::{func::FuncType, value::RofValue, Rof};

let mut rof = Rof::new(Default::default());
rof.register_fn("upper", |args, _| {
  Ok(RofValue::from(
    args.first().map(|v| v.to_string().to_uppercase()).unwrap_or_default(),
  ))
});
rof.register_method(FuncType::StringProto, "shout", |this, _, _| {
  Ok(RofValue::from(format!(
    "{}!",
    this.as_str().unwrap_or_default()
  )))
});
```

Process macros: see [custom.md](custom.md). Web servers: [integrations.md](integrations.md).

## Share across threads

```rust
use rof::{rof_ctx, Rof};
use std::sync::Arc;
use std::thread;

let mut rof = Rof::new(Default::default());
rof.add_template("hello", "hi {%$.name%}")?;
let rof = Arc::new(rof);
let handle = thread::spawn({
  let rof = Arc::clone(&rof);
  move || {
    let mut buf = Vec::new();
    rof.render("hello", rof_ctx!({ name: "Ada" }), &mut buf).unwrap();
    buf
  }
});
handle.join().unwrap();
```
