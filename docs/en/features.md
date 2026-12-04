# Feature tour

A short map of what ROF can do. Full rules: [syntax](syntax.md), [functions](functions.md), [data](data.md).

## 1. JavaScript-shaped expressions

```
Hello {%$.user.name%}
{%n = 0x2a%}{%n++%}{%++n%}
{%$.gone?.email ?? "n/a"%}
{%flag ? "yes" : "no"%}
{%[1,2,3] |> ((xs) => xs.map(x => x * 2).join("-"))(%)%}
```

Root data is `$`. Optional chaining (`?.`), nullish coalescing (`??`), strict equality (`===` / `!==`), bitwise ops, `**`, template strings, and object/array literals work like JS (no statement blocks).

`%}` closes a tag, so remainder uses a space or grouping: `{% n % 3 %}` not `{%n%3%}`.

## 2. Control flow

```
{%if($.n > 10)%}large{%elseif($.n > 0)%}small{%else%}empty{%/if%}
{%for(item in $.items)%}{%item%}{%/for%}
{%for((value, key, index) in $.map)%}{%index%}:{%key%}={%value%}{%/for%}
{%for(n in range(1, 5))%}{%if(n === 3)%}{%break%}{%/if%}{%n%}{%/for%}
```

Object `for-in` follows `BTreeMap` key order.

## 3. Include and capture

```
{%include("header", $)%}
{%card = include("card", { title: $.name })%}
{%include(dynName)%}
```

The child gets its own `$` unless you pass `$`. Captured include output is a string (safe if the child used HTML escape). Circular includes error.

## 4. Auto-escape

Default is off. For HTML templates:

```rust
let mut rof = Rof::new(RofOptions {
  auto_escape: AutoEscape::Html,
  ..Default::default()
});
```

Static text is never escaped. `{%safe($.html)%}` marks a value trusted. Per-template override: `add_template_with(..., TemplateOptions::new().auto_escape(AutoEscape::None))`.

## 5. Methods and builtins

```
{%"  Ada  ".trim().toUpperCase && "Ada"%}
{%"ab".padStart(5, ".")%}
{%[1,2,3].filter(x => x > 1).map(x => x * 10).join(",")%}
{%date("2024-01-01T00:00:00Z").format("%Y-%m")%}
{%re("a+").test("aaa")%}
{%json_stringify({ a: 1, b: [true, null] })%}
{%typeof($.items)%}
```

See [functions](functions.md) for the full table. String length is Unicode scalars, not UTF-16.

## 6. Custom functions

Closures on one engine, or `#[rof::function]` / `#[rof::method]` discovered at `Rof::new()`:

```rust
rof.register_fn("upper", |args, _| {
  Ok(RofValue::from(args.first().map(|v| v.to_string()).unwrap_or_default().to_uppercase()))
});
rof.register_method(FuncType::StringProto, "shout", |this, _, _| {
  Ok(RofValue::from(format!("{}!", this.as_str().unwrap_or_default())))
});
```

Details: [custom](custom.md).

## 7. Threads and web servers

Configure with `&mut self`, then share `Arc<Rof>` (`Send + Sync`). Each request owns a `RofContext` (`!Send`).

```bash
cargo run --example axum
cargo run --example actix
cargo run --example concurrent
```

[Integrations](integrations.md) covers Axum, Actix-web, Warp/Hyper, Rocket, and Tokio tasks.

## 8. Files, cache, watch

```rust
let mut rof = Rof::new(RofOptions {
  template_dir: PathBuf::from("views"),
  preload: false,
  ..Default::default()
});
rof.render("home.rof", ctx, &mut buf)?;
rof.preload()?;
rof.watch(&WatchOptions::builder().add_exclude("*.tmp").build())?;
```

`dev` (default) enables `notify` watching. File templates compile on first use unless `preload` is true.
