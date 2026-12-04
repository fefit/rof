# Contributing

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

Doctests are compiled (`//!` examples in `src/lib.rs`). Prefer adding a failing case in `tests/` over widening `--ignore-filename-regex`.

## Docs

English and Chinese guides are under `docs/en` and `docs/zh`. Keep them in sync when you change syntax, APIs, or examples.
