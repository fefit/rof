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
| `contributing.md` | This page |

Repo-root `README.md` / `README.zh-CN.md` are landing pages. Do not copy the full syntax tables back there.

## Tests

```bash
cargo test --all-features
cargo test --no-default-features
cargo build --examples --all-features
```

Integration tests live in `tests/`. `tests/web.rs` drives Axum and Actix handlers without binding a port.

## Coverage

CI runs [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) and fails if line coverage is below **90%**.

```bash
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --locked
cargo llvm-cov --all-features --fail-under-lines 90
cargo llvm-cov --all-features --html   # report: target/llvm-cov/html/index.html
```

Doctests compile (`//!` examples in `src/lib.rs`). Prefer a failing case in `tests/` over widening ignore regexes.

The default `dev` feature pulls in `notify` 9, which needs **Rust 1.91+**.
