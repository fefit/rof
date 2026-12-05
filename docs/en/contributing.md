# Contributing

## Editing docs

`docs/en` and `docs/zh` are 1:1. Change a capability on both sides. Each file owns one job:

| File | Job |
|---|---|
| `README.md` | Navigation |
| `goals.md` | Positioning, non-goals, comparison |
| `features.md` | Capability checklist |
| `syntax.md` | Language rules |
| `data.md` | `$`, types, escape, cache, engine APIs |
| `functions.md` | Builtin signatures |
| `examples.md` | Cases with output (add one when you add a capability) |
| `custom.md` | Extension API |
| `integrations.md` | Web / threads |
| `coverage.md` | Line coverage, CI, `tests/` map |
| `benchmarks.md` | Criterion groups, how to read them, and the local comparison snapshot |
| `contributing.md` | This page |

Repo-root `README.md` / `README.zh-CN.md` are landing pages (positioning, 30-second start, advanced usage). Do not copy the full syntax tables back there.

## Tests

```bash
cargo test --all-features
cargo test --no-default-features
cargo build --examples --all-features
```

Integration tests live in `tests/`. `tests/web.rs` drives Axum and Actix handlers without binding a port.

## Coverage

Commands, the CI job, and the test-file map: **[Coverage](coverage.md)**. Merge gate: **line coverage ≥ 90%** ([cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov)). Job Summary, the HTML artifact, and same-repo PR comments are produced by Actions itself. The root README badge is [`docs/coverage-badge.svg`](../coverage-badge.svg), written back to the current branch by CI — do not edit it by hand.

```bash
cargo llvm-cov --all-features --fail-under-lines 90
```

Doctests compile (`//!` examples in `src/lib.rs`). Prefer a failing case in `tests/` over widening ignore regexes.

## Benchmarks

Groups, timed regions, and why Askama is a different class: **[Benchmarks](benchmarks.md)**. Source: [`benches/compare.rs`](../../benches/compare.rs), realistic pages in [`benches/realistic.rs`](../../benches/realistic.rs). After a hot-path change, refresh the snapshot tables in that page (Criterion slope / `time:`).

```bash
cargo bench --bench compare
```

The default `dev` feature pulls in `notify` 9, which needs **Rust 1.91+**.

See also: [Docs home](README.md) · [Features](features.md) · [Examples](examples.md)
