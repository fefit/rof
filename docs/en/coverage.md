# Coverage

ROF gates merges on **line coverage ≥ 90%**. This page covers how to measure it, how CI enforces it, and how tests are split. Syntax or runtime changes should update [Examples](examples.md) and `tests/` together.

See also: [Contributing](contributing.md) · [CI workflow](../../.github/workflows/ci.yml) · [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov)

## Run locally

```bash
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --locked

# Same gate as CI (non-zero exit if lines < 90%)
cargo llvm-cov --all-features --fail-under-lines 90

# HTML report
cargo llvm-cov --all-features --html
# open target/llvm-cov/html/index.html

# lcov (editors / Codecov)
cargo llvm-cov --all-features --lcov --output-path lcov.info
```

`--all-features` includes default `dev` (`notify` + `glob`), so file watching and exclude globs count. Contrast with:

```bash
cargo test --no-default-features
```

Rustdoc examples (`//!` on the crate, `///` on [`Rof`](../../src/lib.rs), `register_fn` / `register_method`, [`rof_ctx!`](../../src/context/mod.rs), `RofType`) are doctests (`cargo test --doc`). llvm-cov includes them by default.

## CI

GitHub has **no** first-party Codecov-style file viewer. The same `cargo llvm-cov` data can still be published **inside Actions**, without a third-party account:

| Output | Where | How |
|---|---|---|
| Gate | job red/green | `cargo llvm-cov report --fail-under-lines 90` |
| README badge | **coverage** image on the root README | CI writes [`docs/coverage-badge.svg`](../coverage-badge.svg) and commits it to **this branch**; the relative image follows the branch you are viewing |
| Totals table | that run's **Job Summary** | `$GITHUB_STEP_SUMMARY` ([`.github/scripts/coverage_summary.py`](../../.github/scripts/coverage_summary.py)) |
| HTML | Actions **Artifacts** → `coverage-report` | `cargo llvm-cov report --html` + `actions/upload-artifact` |
| PR numbers | same-repo PR comment (updated in place) | `GITHUB_TOKEN` + `pull-requests: write`; skipped on fork PRs |
| lcov | `lcov.info` in the same artifact | editors / optional Codecov |

The `coverage` job in [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml):

1. `dtolnay/rust-toolchain@stable` + `llvm-tools-preview`
2. `taiki-e/install-action` installs `cargo-llvm-cov`
3. `cargo llvm-cov --all-features --no-report` runs tests
4. Writes HTML / lcov / JSON, appends the Job Summary, writes the README badge
5. Same-repo push / PR commits `docs/coverage-badge.svg` to that branch (skipped on fork PRs; `[skip ci]`)
6. Comments the table on same-repo PRs
7. If `CODECOV_TOKEN` is set, Codecov is attempted (`continue-on-error`)
8. `report --fail-under-lines 90` last so a failed gate still has a downloadable HTML report

The same workflow also runs:

| Job | Command |
|---|---|
| `test` | Ubuntu / macOS / Windows with `--all-features`; Ubuntu also `--no-default-features` |
| `examples` | `cargo build --examples --all-features` |
| `clippy` | `cargo clippy --workspace --all-targets --all-features -- -D warnings` |

## Test map

Integration tests live in `tests/`. Add a failing case there; do not widen `--ignore-filename-regex`.

| File | What it covers |
|---|---|
| [`tests/expr.rs`](../../tests/expr.rs) | Expression lexer / operators |
| [`tests/design_edges.rs`](../../tests/design_edges.rs) | Real / abnormal expression data vs documented design (not coverage probes) |
| [`tests/tmpl.rs`](../../tests/tmpl.rs) | Tags, if/for, string/array/object/date methods |
| [`tests/templates.rs`](../../tests/templates.rs) | [`examples/template/*.rof`](../../examples/template/) file templates; locks every capability’s output |
| [`tests/runtime.rs`](../../tests/runtime.rs) | Assignment, slice, scope |
| [`tests/custom_fn.rs`](../../tests/custom_fn.rs) | `register_fn` / `register_method` / proc macros |
| [`tests/web.rs`](../../tests/web.rs) | Axum `oneshot`, Actix `init_service` (no bound port) |
| [`tests/escape_cache.rs`](../../tests/escape_cache.rs) | HTML escape, code cache |
| [`tests/value_ops.rs`](../../tests/value_ops.rs) | `RofValue` ops and slots |
| [`tests/api_extra.rs`](../../tests/api_extra.rs) | Public API edges |
| [`tests/pub_surface.rs`](../../tests/pub_surface.rs) | Public types / options |
| [`tests/coverage.rs`](../../tests/coverage.rs) / [`gap.rs`](../../tests/gap.rs) / [`more_cover.rs`](../../tests/more_cover.rs) / [`deep_cover.rs`](../../tests/deep_cover.rs) / [`cov_gaps.rs`](../../tests/cov_gaps.rs) | Extra line paths (errors, watch, serde, builtins / `RofStr`) |

Runnable examples are not lib-line coverage, but the CI `examples` job builds them: [`examples/main.rs`](../../examples/main.rs) (file templates), [`basic.rs`](../../examples/basic.rs), [`axum.rs`](../../examples/axum.rs) / [`actix.rs`](../../examples/actix.rs) (storefront in [`examples/site/`](../../examples/site/)), [`concurrent.rs`](../../examples/concurrent.rs). Template text: [Examples](examples.md), [Web](integrations.md).

## When filling gaps

- Start from red lines under `src/` in the HTML report, then add a minimal `tests/` case.
- Capability changes: update [Features](features.md) + [Examples](examples.md) + tests.
- Do not chase generated code or `target/` for the number.
- `rof-macros` is a proc-macro crate; its lines show up via callers (`custom_fn.rs`).

Numbers about speed belong in [Benchmarks](benchmarks.md).
