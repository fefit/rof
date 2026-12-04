# 贡献说明

## 文档怎么改

`docs/zh` 与 `docs/en` 一一对应，改能力必须两边一起改。每篇只承担一类问题：

| 文件 | 职责 |
|---|---|
| `README.md` | 导航 |
| `goals.md` | 定位、非目标、和同类库的差异 |
| `features.md` | 能力对照表 |
| `syntax.md` | 语言规则 |
| `data.md` | `$`、类型、转义、缓存、引擎 API |
| `functions.md` | 内置方法签名 |
| `examples.md` | 带输出的用例（改能力时同步补例子） |
| `custom.md` | 扩展 API |
| `integrations.md` | Web / 线程 |
| `contributing.md` | 本页 |

仓库根 `README.md` / `README.zh-CN.md` 只做 landing page，不要把完整语法表搬回去。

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

`src/lib.rs` 里的 `//!` 示例会作为 doctest 编译。优先在 `tests/` 补失败用例。

默认 `dev` 特性依赖 `notify` 9，需要 **Rust 1.91+**。
