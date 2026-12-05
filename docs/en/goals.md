# Goals and positioning

This page answers “who ROF is for, why it looks like this, and what it will not do”. Capability checklist: [Features](features.md). Language rules: [Syntax](syntax.md).

## Who it is for

- Template authors who already think in JavaScript and do not want a second Jinja dialect.
- Rust servers (Axum, Actix, a thread pool) that need **one engine and many concurrent renders**.
- Mixed outputs: HTML, mail, CSV, JSON. Escaping must be optional, and overridable per template.

Not a fit if you need compile-time Rust codegen (Askama), a full JS runtime, or a `Send` template-value tree that hops between threads.

## Three goals

### 1. Easy: expressions are a JS subset

Inside delimiters you write expressions, not another templating language. `$` is the root, methods chain, arrow functions feed `map` / `filter`.

**No statement blocks** (nothing like `{ let x = 1; if (x) { ... } }`). Control flow uses `{%if%}` / `{%for%}` tags; side effects use assignment and `++` / `--`.

### 2. Capable: types and methods cover real templates

Built-ins: `undefined` / `null` / bool / int / float / string / array / object / date / regexp / range / function. String length is Unicode scalars (`.chars().count()`), not JS UTF-16. Object `for-in` follows insertion order (JS string keys). Integer-index keys are not sorted ahead of other keys the way ES2015 does.

### 3. Concurrent: frozen IR + per-request data

The configuration phase is mutable: register functions, add templates, start `watch`. Once shared, compiled templates and the function table are a frozen snapshot (`Send + Sync`). `RofContext` / `RofValue` use `Rc` / `RefCell` and are **not** `Send` — each render owns its tree, and the hot path has no lock.

```text
main:   Rof::new → add_template / register_* / watch
            ↓ Arc<Rof>
req A:  rof_ctx!(…) → render → local Vec<u8>
req B:  rof_ctx!(…) → render → local Vec<u8>
```

## Non-goals

| Will not | Why |
|---|---|
| Full JavaScript | No `class`, `try/catch`, modules, or `this` binding. Arrow functions exist for callbacks. |
| Compound assignment (`+=`, `*=`) | Write `{%n = n + 1%}` or `{%n++%}`. |
| `switch` / `while` / `do` | Use `if` / `elseif` and `for-in`. |
| Jinja filter pipes `\| safe` | The pipe is JS `\|>`. Trusted HTML is `safe()`. |
| HTML escape on by default | Many templates are not HTML. Set `AutoEscape::Html` when you need it. |
| Scanning the working directory by default | `preload` defaults to `false`. |
| Making `RofValue` `Send` | Data stays per-request. Cross-thread sharing is `Arc<Rof>` only. |
| Compile-time codegen | Runtime compile + cache. Askama is a different class of engine. |

## Compared with similar crates

| | ROF | MiniJinja / Tera | Askama |
|---|---|---|---|
| Dialect | JavaScript-like | Jinja2 | Jinja2 → Rust |
| Array transforms | `.map` / `.filter` / arrows | filters / tests | compile-time Rust |
| Concurrency | frozen IR + per-request `!Send` data | shareable env | generated types |
| Escape default | off | usually on | usually on |
| Custom functions | per-engine + proc macros | environment / globals | Rust functions |

Benchmarks: `cargo bench --bench compare` (precompiled render; Askama is a compile-time lower bound, not the same class). Groups, timed regions, and how to read them: **[Benchmarks](benchmarks.md)** ([`benches/compare.rs`](../../benches/compare.rs)). Line-coverage gate: **[Coverage](coverage.md)**.

## Standing constraints (do not break these)

- Object iteration is insertion order (stable, JS-like string keys); do not swap in `HashMap` (order is not stable).
- Default `auto_escape = Off`, default `preload = false`.
- Configuration is `&mut self`, then share.
- Extra crates stay lean: file watching is the optional `dev` feature (`notify` + `glob`).

See also: [Docs home](README.md) · [Features](features.md) · [Benchmarks](benchmarks.md) · [Coverage](coverage.md)
