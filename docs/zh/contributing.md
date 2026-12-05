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
| `coverage.md` | 行覆盖率、CI、`tests/` 地图 |
| `benchmarks.md` | Criterion 组别、读法、本机对比快照 |
| `contributing.md` | 本页 |

仓库根 `README.md` / `README.zh-CN.md` 只做 landing page（定位、30 秒上手、高级用法），不要把完整语法表搬回去。

## 测试

```bash
cargo test --all-features
cargo test --no-default-features
cargo build --examples --all-features
```

集成测试在 `tests/`。`tests/web.rs` 用 Axum / Actix 测 handler，不绑定端口。

## 覆盖率

细则（命令、CI job、测试文件分工）见 **[覆盖率](coverage.md)**。合并门槛：**行覆盖率 ≥ 90%**（[cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov)）。CI 的 Job Summary、HTML artifact、同源 PR 评论由 Actions 直接生成；根 README 的覆盖率徽章是 CI 写回当前分支的 [`docs/coverage-badge.svg`](../coverage-badge.svg)，不要手改。

```bash
cargo llvm-cov --all-features --fail-under-lines 90
```

`src/lib.rs` 里的 `//!` 示例是 doctest。优先在 `tests/` 补失败用例，不要扩大 ignore。

## 基准

组别、计时区、和 Askama 的差异见 **[基准](benchmarks.md)**。源码 [`benches/compare.rs`](../../benches/compare.rs)，整页场景 [`benches/realistic.rs`](../../benches/realistic.rs)。热路径改完后，请用 Criterion 的 slope / `time:` 刷新该页的快照表。

```bash
cargo bench --bench compare
```

默认 `dev` 特性依赖 `notify` 9，需要 **Rust 1.91+**。

相关：[文档首页](README.md) · [特性](features.md) · [用例](examples.md)
