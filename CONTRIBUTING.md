# Contributing

- English: [docs/en/contributing.md](docs/en/contributing.md)
- 中文：[docs/zh/contributing.md](docs/zh/contributing.md)

Document map (keep `docs/en` and `docs/zh` in sync):

| File | Role |
|---|---|
| `docs/*/README.md` | Navigation |
| `docs/*/goals.md` | Why ROF, non-goals |
| `docs/*/features.md` | Capability checklist |
| `docs/*/syntax.md` | Language |
| `docs/*/data.md` | Data, escape, cache, APIs |
| `docs/*/functions.md` | Builtins |
| `docs/*/examples.md` | Worked examples with output |
| `docs/*/custom.md` | Extensions |
| `docs/*/integrations.md` | Web / threads |

Root README files are landing pages only.

```bash
cargo test --all-features
cargo test --no-default-features
cargo build --examples --all-features
cargo llvm-cov --all-features --fail-under-lines 90
```

CI: `.github/workflows/ci.yml`.
