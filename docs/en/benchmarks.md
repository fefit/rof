# Benchmarks

[`benches/compare.rs`](../../benches/compare.rs) compares **precompiled render** against MiniJinja, Tera, Handlebars, Upon, and Askama. Askama generates Rust at compile time: it is a lower-bound reference, **not** the same class of runtime engine. Positioning: [Goals](goals.md#compared-with-similar-crates). Numbers from this machine are in [Snapshot](#snapshot-this-machine).

Source: [`benches/compare.rs`](../../benches/compare.rs) · tool: [Criterion](https://docs.rs/criterion/latest/criterion/) 0.8 (`html_reports`)

## How to run

```bash
cargo bench --bench compare
```

One group:

```bash
cargo bench --bench compare -- simple
cargo bench --bench compare -- page
cargo bench --bench compare -- article
cargo bench --bench compare -- listing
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
| `page_bind` / `article_bind` / `listing_bind` | serde / context build **plus** render |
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

Small mixed pages (layout includes, escape, branches, field chains, arithmetic, methods/filters):

| Group | Scene | Size |
|---|---|---|
| `page` | header/nav/footer includes + posts | 8 nav / 20 posts |
| `page_bind` | same, timing includes bind | same |
| `catalog` | stock branches, tags, escaped copy | 48 items |
| `deep` | `user.profile.address.*` | no 1–2 field specialize |
| `expr` | `qty * price`, `qty > 1` | 40 items |
| `filters` | trim then escape (ROF method vs Jinja/Tera filter) | 40 items |
| `compile_page` / `compile_expr` | compile the page / expr sources | — |

Server-rendered pages (tens of KiB HTML, many partials). Source: [`benches/realistic.rs`](../../benches/realistic.rs). Askama omitted (includes).

| Group | Scene | Size |
|---|---|---|
| `article` | blog article: header, nested nav (12×4), breadcrumbs, 16 long paragraphs, 48 comments (16 with 2 replies), related, pagination, sidebar, footer | **28.1 KiB** out; 4 layout includes + 48 comment includes |
| `article_bind` | same, timing includes bind | same |
| `listing` | category page: chrome + 16 filters + 96 product-card includes + pagination | **38.3 KiB** out; 3 layout includes + 96 card includes |
| `listing_bind` | same, timing includes bind | same |

ROF template shapes: [Examples](examples.md) (include, escape, loops, method chains).

## Snapshot (this machine)

Local Criterion **slope** estimates (`time:` in the CLI), not a CI average. Re-run the commands above before treating a change as real.

| | |
|---|---|
| Date | 2026-12-05 |
| CPU | Apple M5 Pro (18 cores) |
| RAM | 24 GB |
| rustc / cargo | 1.98.1 |
| Criterion | 0.8.2 |
| Engines | ROF 0.1.0, MiniJinja 3.1, Tera 2.4, Handlebars 6.4, Upon 0.11, Askama 0.16 |

Askama is generated Rust: a lower bound, not the same class. `—` means that engine is not in the group (`include` / `page` / `article` / `listing` have no Askama harness; Upon has no `*` / `>` in expressions so `expr` / `compile_expr` skip it; Askama has no runtime compile).

### Precompiled render

| Group | ROF | MiniJinja | Tera | Handlebars | Upon | Askama |
|---|---:|---:|---:|---:|---:|---:|
| `simple` | 116 ns | 135 ns | **68 ns** | 202 ns | 140 ns | 39 ns |
| `escape` | 169 ns | 270 ns | 190 ns | 318 ns | 259 ns | 137 ns |
| `teams` | **3.67 µs** | 9.12 µs | 5.30 µs | 28.90 µs | 10.00 µs | 1.07 µs |
| `big_table` | **9.80 µs** | 39.08 µs | 15.26 µs | 88.63 µs | 16.77 µs | 4.32 µs |
| `include` | **3.38 µs** | 9.90 µs | 5.21 µs | 24.52 µs | 7.65 µs | — |
| `page` | **3.97 µs** | 8.00 µs | 7.02 µs | 38.98 µs | 9.39 µs | — |
| `page_bind` | **7.11 µs** | 7.92 µs | 9.34 µs | 40.60 µs | 9.52 µs | — |
| `catalog` | **13.86 µs** | 31.62 µs | 22.78 µs | 112.03 µs | 35.15 µs | 4.83 µs |
| `deep` | 406 ns | 677 ns | 621 ns | 1.85 µs | 809 ns | 150 ns |
| `expr` | **3.24 µs** | 9.30 µs | 6.65 µs | 29.44 µs | — | 699 ns |
| `filters` | **2.69 µs** | 6.59 µs | 4.25 µs | 10.89 µs | 4.90 µs | 1.75 µs |
| `article` (28.1 KiB) | **33.40 µs** | 65.24 µs | 70.97 µs | 308.59 µs | 68.99 µs | — |
| `article_bind` | **51.42 µs** | 66.21 µs | 86.70 µs | 330.70 µs | 70.00 µs | — |
| `listing` (38.3 KiB) | **49.16 µs** | 105.72 µs | 107.64 µs | 449.39 µs | 116.51 µs | — |
| `listing_bind` | **79.88 µs** | 107.61 µs | 129.96 µs | 448.72 µs | 115.65 µs | — |

Bold = fastest **runtime** engine in that row (Askama excluded). Tera wins `simple`; ROF wins the rest.

Time relative to ROF (lower is faster):

| Group | ROF | MiniJinja | Tera | Handlebars | Upon | Askama |
|---|---:|---:|---:|---:|---:|---:|
| `simple` | 1.00× | 1.17× | 0.59× | 1.75× | 1.21× | 0.34× |
| `escape` | 1.00× | 1.60× | 1.13× | 1.88× | 1.54× | 0.81× |
| `teams` | 1.00× | 2.49× | 1.44× | 7.87× | 2.72× | 0.29× |
| `big_table` | 1.00× | 3.99× | 1.56× | 9.04× | 1.71× | 0.44× |
| `include` | 1.00× | 2.93× | 1.54× | 7.26× | 2.27× | — |
| `page` | 1.00× | 2.01× | 1.77× | 9.82× | 2.37× | — |
| `page_bind` | 1.00× | 1.11× | 1.31× | 5.71× | 1.34× | — |
| `catalog` | 1.00× | 2.28× | 1.64× | 8.08× | 2.54× | 0.35× |
| `deep` | 1.00× | 1.67× | 1.53× | 4.55× | 1.99× | 0.37× |
| `expr` | 1.00× | 2.87× | 2.05× | 9.08× | — | 0.22× |
| `filters` | 1.00× | 2.45× | 1.58× | 4.05× | 1.82× | 0.65× |
| `article` | 1.00× | 1.95× | 2.12× | 9.24× | 2.07× | — |
| `article_bind` | 1.00× | 1.29× | 1.69× | 6.43× | 1.36× | — |
| `listing` | 1.00× | 2.15× | 2.19× | 9.14× | 2.37× | — |
| `listing_bind` | 1.00× | 1.35× | 1.63× | 5.62× | 1.45× | — |

`page_bind` vs `page` is the extra cost of serde / `rof_ctx!` (ROF 3.97 µs → 7.11 µs). On the fat pages the bind tax is larger: `article` 33.40 µs → 51.42 µs, `listing` 49.16 µs → 79.88 µs. MiniJinja / Handlebars / Upon already serialize inside `render`, so their bind rows barely move.

### Compile (runtime engines only)

| Group | ROF | MiniJinja | Tera | Handlebars | Upon |
|---|---:|---:|---:|---:|---:|
| `compile` | 865 ns | 736 ns | 1.86 µs | 5.49 µs | **710 ns** |
| `compile_page` | 2.22 µs | 2.20 µs | 5.02 µs | 22.98 µs | **2.00 µs** |
| `compile_expr` | 1.36 µs | **1.21 µs** | 2.69 µs | 10.61 µs | — |

Relative to ROF:

| Group | ROF | MiniJinja | Tera | Handlebars | Upon |
|---|---:|---:|---:|---:|---:|
| `compile` | 1.00× | 0.85× | 2.15× | 6.34× | 0.82× |
| `compile_page` | 1.00× | 0.99× | 2.26× | 10.35× | 0.90× |
| `compile_expr` | 1.00× | 0.89× | 1.97× | 7.79× | — |

ROF compile sits next to MiniJinja / Upon. Tera is about 2× that; Handlebars is several times slower.

## How to read the numbers

- Compare **precompiled render**. Do not treat Askama nanoseconds as a target ROF must match: Askama has no runtime IR.
- MiniJinja / Handlebars / Upon serialize inside `render`. ROF/Tera `page` / `article` / `listing` keep bind in setup, so the number is closer to “hot path writes a buffer”. A real request is closer to the `*_bind` row.
- `article` / `listing` are the server-page numbers (28–38 KiB, dozens of includes). `page` / `catalog` stay as smaller isolations.
- Object `for-in` is insertion order on purpose (stable, JS-like); see [Goals](goals.md#standing-constraints-do-not-break-these). Do not swap `HashMap` to win a chart.
- Default `auto_escape` is off; `escape` / `page` / `catalog` / `filters` turn HTML escape on explicitly ([Data](data.md#auto-escape)).

Coverage gates and the test map: [Coverage](coverage.md), not this page.
