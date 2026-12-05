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
| `simple` | 83 ns | 135 ns | **70 ns** | 198 ns | 134 ns | 38 ns |
| `escape` | **140 ns** | 279 ns | 184 ns | 305 ns | 261 ns | 141 ns |
| `teams` | **3.78 µs** | 9.28 µs | 5.54 µs | 29.00 µs | 10.49 µs | 1.09 µs |
| `big_table` | **10.12 µs** | 39.40 µs | 15.78 µs | 91.09 µs | 17.42 µs | 4.55 µs |
| `include` | **3.50 µs** | 10.03 µs | 5.45 µs | 27.18 µs | 9.46 µs | — |
| `page` | **4.07 µs** | 8.18 µs | 7.87 µs | 39.71 µs | 10.14 µs | — |
| `page_bind` | **7.05 µs** | 8.19 µs | 9.62 µs | 38.93 µs | 9.75 µs | — |
| `catalog` | **13.96 µs** | 31.92 µs | 23.19 µs | 109.77 µs | 35.42 µs | 4.90 µs |
| `deep` | **371 ns** | 663 ns | 590 ns | 1.85 µs | 802 ns | 146 ns |
| `expr` | **3.03 µs** | 9.02 µs | 6.48 µs | 29.03 µs | — | 699 ns |
| `filters` | **2.64 µs** | 6.44 µs | 4.31 µs | 10.57 µs | 4.80 µs | 1.76 µs |
| `article` (28.1 KiB) | **35.13 µs** | 68.43 µs | 72.95 µs | 328.99 µs | 74.14 µs | — |
| `article_bind` | **52.66 µs** | 68.75 µs | 87.59 µs | 334.78 µs | 73.68 µs | — |
| `listing` (38.3 KiB) | **51.27 µs** | 105.32 µs | 108.75 µs | 465.38 µs | 122.03 µs | — |
| `listing_bind` | **80.31 µs** | 109.93 µs | 130.72 µs | 460.90 µs | 121.75 µs | — |

Bold = fastest **runtime** engine in that row (Askama excluded). Tera wins `simple`; ROF wins the rest.

Time relative to ROF (lower is faster):

| Group | ROF | MiniJinja | Tera | Handlebars | Upon | Askama |
|---|---:|---:|---:|---:|---:|---:|
| `simple` | 1.00× | 1.63× | 0.84× | 2.39× | 1.62× | 0.46× |
| `escape` | 1.00× | 1.99× | 1.31× | 2.18× | 1.86× | 1.01× |
| `teams` | 1.00× | 2.46× | 1.47× | 7.68× | 2.78× | 0.29× |
| `big_table` | 1.00× | 3.89× | 1.56× | 9.00× | 1.72× | 0.45× |
| `include` | 1.00× | 2.87× | 1.56× | 7.77× | 2.70× | — |
| `page` | 1.00× | 2.01× | 1.94× | 9.77× | 2.49× | — |
| `page_bind` | 1.00× | 1.16× | 1.37× | 5.53× | 1.38× | — |
| `catalog` | 1.00× | 2.29× | 1.66× | 7.86× | 2.54× | 0.35× |
| `deep` | 1.00× | 1.79× | 1.59× | 4.98× | 2.16× | 0.39× |
| `expr` | 1.00× | 2.98× | 2.14× | 9.58× | — | 0.23× |
| `filters` | 1.00× | 2.44× | 1.63× | 4.01× | 1.82× | 0.67× |
| `article` | 1.00× | 1.95× | 2.08× | 9.37× | 2.11× | — |
| `article_bind` | 1.00× | 1.31× | 1.66× | 6.36× | 1.40× | — |
| `listing` | 1.00× | 2.05× | 2.12× | 9.08× | 2.38× | — |
| `listing_bind` | 1.00× | 1.37× | 1.63× | 5.74× | 1.52× | — |

`page_bind` vs `page` is the extra cost of serde / `rof_ctx!` (ROF 4.07 µs → 7.05 µs). On the fat pages the bind tax is larger: `article` 35.13 µs → 52.66 µs, `listing` 51.27 µs → 80.31 µs. MiniJinja / Handlebars / Upon already serialize inside `render`, so their bind rows barely move.

### Compile (runtime engines only)

| Group | ROF | MiniJinja | Tera | Handlebars | Upon |
|---|---:|---:|---:|---:|---:|
| `compile` | 868 ns | 760 ns | 1.92 µs | 5.96 µs | **721 ns** |
| `compile_page` | 2.44 µs | 2.22 µs | 5.12 µs | 25.36 µs | **2.04 µs** |
| `compile_expr` | 1.40 µs | **1.22 µs** | 2.76 µs | 11.16 µs | — |

Relative to ROF:

| Group | ROF | MiniJinja | Tera | Handlebars | Upon |
|---|---:|---:|---:|---:|---:|
| `compile` | 1.00× | 0.88× | 2.21× | 6.86× | 0.83× |
| `compile_page` | 1.00× | 0.91× | 2.10× | 10.39× | 0.84× |
| `compile_expr` | 1.00× | 0.87× | 1.97× | 7.97× | — |

ROF compile sits next to MiniJinja / Upon. Tera is about 2× that; Handlebars is several times slower.

## How to read the numbers

- Compare **precompiled render**. Do not treat Askama nanoseconds as a target ROF must match: Askama has no runtime IR.
- MiniJinja / Handlebars / Upon serialize inside `render`. ROF/Tera `page` / `article` / `listing` keep bind in setup, so the number is closer to “hot path writes a buffer”. A real request is closer to the `*_bind` row.
- `article` / `listing` are the server-page numbers (28–38 KiB, dozens of includes). `page` / `catalog` stay as smaller isolations.
- Object `for-in` is insertion order on purpose (stable, JS-like); see [Goals](goals.md#standing-constraints-do-not-break-these). Do not swap `HashMap` to win a chart.
- Default `auto_escape` is off; `escape` / `page` / `catalog` / `filters` turn HTML escape on explicitly ([Data](data.md#auto-escape)).

Coverage gates and the test map: [Coverage](coverage.md), not this page.
