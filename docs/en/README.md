# ROF documentation

ROF is a JavaScript-like template engine for Rust. This page is **navigation only**: each guide answers one class of questions, so the same syntax is not copied across README, features, syntax, and examples.

Chinese mirrors this tree: [docs/zh](../zh/README.md). Keep both sides in sync when a capability changes.

## What to read

| You want to… | Open |
|---|---|
| Decide whether ROF fits | [Goals](goals.md) |
| See everything the crate supports | [Features](features.md) |
| Check if a construct is legal | [Syntax](syntax.md) |
| Look up `$`, escape, cache, APIs | [Data and engine](data.md) |
| Look up a builtin method | [Functions](functions.md) |
| Copy a complete snippet with output | [Examples](examples.md) |
| Add your own functions | [Custom functions](custom.md) |
| Plug into Axum / Actix / threads | [Web and concurrency](integrations.md) |
| Measure line coverage, the CI gate, and reports | [Coverage](coverage.md) |
| Run / read `cargo bench` | [Benchmarks](benchmarks.md) |
| Change tests, keep docs in sync | [Contributing](contributing.md) |

The repo-root [README.md](../../README.md) is the public landing page (positioning, 30-second start, pointers here). It does **not** duplicate the full syntax tables.

## One-line pitch

Write templates in a JavaScript dialect; render them from Rust. Compile once, share the engine across threads, give each request its own data tree.

```rust
use rof::{rof_ctx, AutoEscape, Rof, RofOptions};

let mut rof = Rof::new(RofOptions {
  auto_escape: AutoEscape::Html,
  ..Default::default()
});
rof.add_template("hello", "Hi {%$.name%}")?;
let mut buf = Vec::new();
rof.render("hello", rof_ctx!({ name: "Ada" }), &mut buf)?;
```

## Threading contract (shared by every integration)

1. Configure with `&mut self`: `add_template`, `register_*`, `watch`.
2. Then put `Arc<Rof>` in web state or a thread pool (`Send + Sync`).
3. Do **not** share `RofContext` / `RofValue` (`!Send`).
4. Each request or task builds a fresh `rof_ctx!(...)` and writes to a local `Vec<u8>`.

Source: [`src/lib.rs`](../../src/lib.rs) · templates: [examples.md](examples.md) · quality: [coverage.md](coverage.md), [benchmarks.md](benchmarks.md)
