# Contributing

- English: [docs/en/contributing.md](docs/en/contributing.md)
- 中文：[docs/zh/contributing.md](docs/zh/contributing.md)

Quick checks:

```bash
cargo test --all-features
cargo test --no-default-features
cargo build --examples --all-features
cargo llvm-cov --all-features --fail-under-lines 90
```

CI is `.github/workflows/ci.yml` (test matrix, examples, coverage gate). Keep `docs/en` and `docs/zh` in sync.
