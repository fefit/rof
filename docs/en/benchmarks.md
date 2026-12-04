# Benchmarks

[`benches/compare.rs`](../../benches/compare.rs) compares **precompiled render** against MiniJinja, Tera, Handlebars, Upon, and Askama. Askama generates Rust at compile time: it is a lower-bound reference, **not** the same class of runtime engine. Positioning: [Goals](goals.md#compared-with-similar-crates).

Source: [`benches/compare.rs`](../../benches/compare.rs) · tool: [Criterion](https://docs.rs/criterion/latest/criterion/) 0.8 (`html_reports`)

## How to run

```bash
cargo bench --bench compare
```

One group:

```bash
cargo bench --bench compare -- simple
cargo bench --bench compare -- page
cargo bench --bench compare -- compile
```

HTML reports land in `target/criterion/<group>/report/index.html`. Compare two trees:

```bash
cargo bench --bench compare -- --save-baseline before
# …edit…
cargo bench --bench compare -- --baseline before
```

Dev-dependency pins live in the root [`Cargo.toml`](../../Cargo.toml): Askama 0.16, MiniJinja 3.1 (`serde`), Tera 2.4, Handlebars 6.4, Upon 0.11, Criterion 0.8.

## What is timed

The default timed region is **render**. ROF and Tera bind data in Criterion `iter_batched` setup (`rof_ctx!` / `TeraContext::from_serialize`); the iteration only calls `render`.

Exceptions:

| Group | Timed region |
|---|---|
| `page_bind` | serde / context build **plus** render |
| `compile` / `compile_page` / `compile_expr` | compiling source into the engine (Askama omitted: no runtime compile) |

Each group asserts equal output bytes during setup so a faster engine cannot silently disagree.

MiniJinja 3 wraps serde data in `minijinja::value::Serde`. Upon 0.11 uses `add_function` instead of the deprecated `add_filter`.

## Groups

Micro (one feature):

| Group | Scene | Size |
|---|---|---|
| `simple` | `Hello {%$.name%}`, no escape | one field |
| `escape` | HTML-escape a string | `AutoEscape::Html` |
| `teams` | loop a team list | 50 teams |
| `big_table` | nested table | 50×10 |
| `include` | list + include partial | 50 items |
| `compile` | compile that include list | one `add_template` |

Closer to a real page (layout includes, escape, branches, field chains, arithmetic, methods/filters):

| Group | Scene | Size |
|---|---|---|
| `page` | header/nav/footer includes + posts | 8 nav / 20 posts |
| `page_bind` | same, timing includes bind | same |
| `catalog` | stock branches, tags, escaped copy | 48 items |
| `deep` | `user.profile.address.*` | no 1–2 field specialize |
| `expr` | `qty * price`, `qty > 1` | 40 items |
| `filters` | trim then escape (ROF method vs Jinja/Tera filter) | 40 items |
| `compile_page` / `compile_expr` | compile the page / expr sources | — |

ROF template shapes: [Examples](examples.md) (include, escape, loops, method chains).

## How to read the numbers

- Compare **precompiled render**. Do not treat Askama nanoseconds as a target ROF must match: Askama has no runtime IR.
- MiniJinja / Handlebars / Upon serialize inside `render`. ROF/Tera `page` keeps bind in setup, so the number is closer to “hot path writes a buffer”.
- Object `for-in` uses `BTreeMap` on purpose (stable keys); see [Goals](goals.md#standing-constraints-do-not-break-these). Do not swap `HashMap` to win a chart.
- Default `auto_escape` is off; `escape` / `page` / `catalog` / `filters` turn HTML escape on explicitly ([Data](data.md#auto-escape)).

Coverage gates and the test map: [Coverage](coverage.md), not this page.
