# 贡献说明

## 测试

```bash
cargo test --all-features
cargo test --no-default-features
cargo build --examples --all-features
```

集成测试在 `tests/`。`tests/web.rs` 用 Axum / Actix 测 handler，不绑定端口。

## 覆盖率

CI 使用 [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov)，**行覆盖率低于 90% 会失败**。

```bash
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --locked
cargo llvm-cov --all-features --fail-under-lines 90
cargo llvm-cov --all-features --html   # 报告：target/llvm-cov/html/index.html
```

`src/lib.rs` 里的 `//!` 示例会作为 doctest 编译。优先在 `tests/` 补失败用例，而不是扩大 `--ignore-filename-regex`。

## 文档

英文、中文指南分别在 `docs/en` 与 `docs/zh`。改语法、API 或示例时请两边同步。
