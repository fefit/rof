# ROF

[![CI](https://github.com/fefit/rof/actions/workflows/ci.yml/badge.svg)](https://github.com/fefit/rof/actions/workflows/ci.yml)
[![coverage](docs/coverage-badge.svg)](docs/en/coverage.md)

[English](README.md) · [简体中文](README.zh-CN.md) · [Full docs](docs/en/README.md)

ROF is a **JavaScript-like template engine for Rust**. Expressions, array/object methods, dates, and regex follow frontend habits. Compiled templates are frozen `Send + Sync` snapshots: configure with `&mut self`, then share `Arc<Rof>` across threads. Each render owns a `RofContext` (`!Send`); the hot path takes no lock.

**AI coding:** parts of this library’s source were written with AI coding.

## Goals

| Goal | Meaning |
|---|---|
| **Easy** | Expression syntax tracks JavaScript (no statement blocks). Frontend developers can write templates immediately. |
| **Capable** | Built-in `array` / `object` / `date` / regex / `range` and their methods cover HTML, mail, JSON, and reports. |
| **Concurrent** | Frozen compiled IR is shareable. Data trees stay per-request, so one engine serves many renders. |

Design principles, non-goals, and how ROF differs from MiniJinja / Tera / Askama: [Goals](docs/en/goals.md).

## What stands out

- **JS-shaped expressions**: root `$`, optional chaining `?.`, nullish `??`, strict equality, bitwise ops, `**`, template strings, arrow functions, pipeline `|>`.
- **Control flow**: `if` / `elseif` / `else`, `for-in` (1–3 bindings) plus `break` / `continue`.
- **Composition**: static or dynamic `include`, captured output, isolated `$`, cycle detection.
- **Methods, not Jinja filters**: `{%$.items.filter(x => x.ok).map(x => x.name).join(", ")%}`.
- **Optional HTML escape**: off by default (not every template is HTML); engine- or template-level; `{%safe(html)%}` for trusted markup.
- **Three data entry points**: `rof_ctx!`, serde `from_ser`, expression `from_str`.
- **Three render modes**: named string templates, files on disk, one-shot `render_code`.
- **Extensible**: `register_fn` / `register_method`, or `#[rof::function]` / `#[rof::method]`.

Full capability list: [Features](docs/en/features.md). Worked examples with expected output: [Examples](docs/en/examples.md).

## 30-second start

```bash
cargo add rof
```

```rust
use rof::{rof_ctx, Rof};

fn main() -> anyhow::Result<()> {
  let mut rof = Rof::html();
  rof.add_template("hello", "Hello {%$.name%}")?;
  let mut buf = Vec::new();
  rof.render("hello", rof_ctx!({ name: "Ada" }), &mut buf)?;
  assert_eq!(std::str::from_utf8(&buf)?, "Hello Ada");
  Ok(())
}
```

## Advanced usage

The hello-world above is the floor. Templates run JavaScript-shaped expressions; one `Rof` can grow **host functions**, **prototype methods**, and **native Rust types**.

### Custom functions and type methods

`register_fn` adds a global. `register_method` adds a method on `String` / `Array` / `Object` / `Date` (`FuncType::{String,Array,Object,Date}Proto`). Same name shadows the builtin. The cart below also uses `filter` / `map` / `reduce`, optional chaining, `include`, and `for-in`:

```rust
use rof::{func::FuncType, rof_ctx, value::RofValue, Rof};

fn main() -> anyhow::Result<()> {
  let mut rof = Rof::html();
  rof
    .register_fn("money", |args, _| {
      let n = args.first().and_then(|v| v.as_f64()).unwrap_or(0.0);
      Ok(RofValue::from(format!("${:.2}", n)))
    })
    .register_method(FuncType::StringProto, "slug", |this, _, _| {
      Ok(RofValue::from(
        this
          .as_str()
          .map(|s| s.trim().to_lowercase().replace(' ', "-"))
          .unwrap_or_default(),
      ))
    })
    .add_template("row", "{%$.name%} × {%$.qty%} = {%money($.qty * $.price)%}")?
    .add_template(
      "cart",
      r#"<h1>{%$.title.slug()%}</h1>
{%for((item, i) in $.items.filter(x => x.ok))%}{%i%}. {%include("row", item)%}
{%/for%}<p>{%$.items.filter(x => x.ok).map(x => x.name).join(" · ")%}</p>
<p>{%money($.items.filter(x => x.ok).map(x => x.qty * x.price).reduce((a, b) => a + b, 0))%}</p>
<p>{%$.user?.city ?? "n/a"%}</p>"#,
    )?;

  let mut buf = Vec::new();
  rof.render(
    "cart",
    rof_ctx!({
      title: "Ada Lovelace",
      user: { city: "Paris" },
      items: [
        { name: "pen", qty: 2, price: 3, ok: true },
        { name: "skip", qty: 9, price: 1, ok: false },
        { name: "ink", qty: 1, price: 4, ok: true },
      ],
    }),
    &mut buf,
  )?;
  print!("{}", std::str::from_utf8(&buf)?);
  Ok(())
}
```

Output:

```
<h1>ada-lovelace</h1>
0. pen × 2 = $6.00
1. ink × 1 = $4.00
<p>pen · ink</p>
<p>$10.00</p>
<p>Paris</p>
```

### Proc macros and `RofType`

`Rof::new()` / `Rof::html()` collect `#[rof::function]` / `#[rof::method]` from this binary. `#[derive(RofType)]` maps a Rust struct to a template object so it can be a function argument or return value:

```rust
use rof::value::RofValue;

#[rof::function]
fn concat_all(args: &[RofValue]) -> String {
  args.iter().map(|v| v.to_string()).collect()
}

#[rof::method(array, name = "sum")]
fn sum(this: Vec<i64>) -> i64 {
  this.iter().sum()
}

#[derive(rof::RofType)]
struct Point {
  x: i64,
  y: i64,
}

#[rof::function]
fn hypot(p: Point) -> i64 {
  p.x * p.x + p.y * p.y
}

#[rof::function]
fn origin() -> Point {
  Point { x: 0, y: 0 }
}
```

```
{%concat_all(1, "x")%} {%hypot({ x: 3, y: 4 })%} {%[2, 3].sum()%} {%origin().x%}
```

Output: `1x 25 5 0`

Signatures, `FromRofArg` / `IntoRofRet`, and copy-on-write `register_*`: [Custom functions](docs/en/custom.md). More snippets: [Examples §14](docs/en/examples.md#14-custom-functions-and-methods).

## Where to read what

The root README is the landing page only. Details live under `docs/en`:

| Document | Read it to… |
|---|---|
| [Docs home](docs/en/README.md) | Pick the next page |
| [Goals](docs/en/goals.md) | Why ROF exists, who it is for, what it will not do |
| [Features](docs/en/features.md) | Checklist of every supported capability |
| [Syntax](docs/en/syntax.md) | Delimiters, literals, operators, control flow |
| [Data and engine](docs/en/data.md) | `$`, types, escape, cache, watch, render APIs |
| [Built-in functions](docs/en/functions.md) | Signatures and one-liners for every method |
| [Examples](docs/en/examples.md) | Capability-by-capability cases with output |
| [Custom functions](docs/en/custom.md) | Closures, proc macros, `RofType` |
| [Web and concurrency](docs/en/integrations.md) | Axum / Actix / threads |
| [Coverage](docs/en/coverage.md) | llvm-cov gate, test map |
| [Benchmarks](docs/en/benchmarks.md) | `cargo bench --bench compare` |
| [Contributing](docs/en/contributing.md) | Tests and keeping docs in sync |

中文文档：[docs/zh](docs/zh/README.md)。

## Runnable examples

```bash
cargo run --example basic        # named templates, escape, include, custom fn
cargo run --example axum         # http://127.0.0.1:3000  (/, /shop, /article)
cargo run --example actix
cargo run --example concurrent   # share Arc<Rof> across threads
```

## Tests and benches

```bash
cargo test --all-features
cargo llvm-cov --all-features --fail-under-lines 90
cargo bench --bench compare
```

Line-coverage gate, test map, and GitHub Actions reports (Job Summary, HTML artifact, PR comment): [Coverage](docs/en/coverage.md). Groups and how to read the numbers: [Benchmarks](docs/en/benchmarks.md). `notify` 9 (default `dev` feature) needs **Rust 1.91+**.
