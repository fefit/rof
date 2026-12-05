# 覆盖率

ROF 用 **行覆盖率 ≥ 90%** 作为合并门槛。本页说明怎么测、CI 怎么卡、测试文件怎么分工。改语法或运行时请同时补 [用例](examples.md) 和 `tests/`。

相关：[贡献](contributing.md) · [CI 工作流](../../.github/workflows/ci.yml) · [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov)

## 本地怎么跑

```bash
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --locked

# 与 CI 相同的门禁（行覆盖率 < 90% 退出码非 0）
cargo llvm-cov --all-features --fail-under-lines 90

# HTML 报告
cargo llvm-cov --all-features --html
# 打开 target/llvm-cov/html/index.html

# lcov（给编辑器 / Codecov）
cargo llvm-cov --all-features --lcov --output-path lcov.info
```

`--all-features` 会带上默认 `dev`（`notify` + `glob`），文件监听和排除规则也算进覆盖率。对照无默认特性：

```bash
cargo test --no-default-features
```

Rustdoc 用例（crate 顶部的 `//!`，以及 [`Rof`](../../src/lib.rs)、`register_fn` / `register_method`、[`rof_ctx!`](../../src/context/mod.rs)、`RofType` 上的 `///`）是 doctest，`cargo test --doc` 会编过；llvm-cov 默认也会带上它们。

## CI

GitHub **没有** Codecov 那种内置文件级覆盖率 UI。同一套 `cargo llvm-cov` 数据可以由 Actions **直接**出报告，不依赖第三方账号：

| 产出 | 在哪看 | 怎么实现 |
|---|---|---|
| 门禁 | job 红/绿 | `cargo llvm-cov report --fail-under-lines 90` |
| README 徽章 | 根 README 上的 **coverage** 图 | CI 把本次行覆盖率写成 [`docs/coverage-badge.svg`](../coverage-badge.svg) 并提交回**当前分支**；相对路径图片跟着你正在看的分支走 |
| 摘要表 | 该次 run 的 **Job Summary** | `$GITHUB_STEP_SUMMARY`（[`.github/scripts/coverage_summary.py`](../../.github/scripts/coverage_summary.py)） |
| HTML | Actions **Artifacts** → `coverage-report` | `cargo llvm-cov report --html`，`actions/upload-artifact` |
| PR 数字 | 同源 PR 评论（会更新同一条） | `GITHUB_TOKEN` + `pull-requests: write`；fork PR 跳过 |
| lcov | 同一 artifact 里的 `lcov.info` | 给编辑器 / 可选 Codecov |

[`.github/workflows/ci.yml`](../../.github/workflows/ci.yml) 的 `coverage` job：

1. `dtolnay/rust-toolchain@stable` + `llvm-tools-preview`
2. `taiki-e/install-action` 安装 `cargo-llvm-cov`
3. `cargo llvm-cov --all-features --no-report` 跑测试
4. 写出 HTML / lcov / JSON，写入 Job Summary，生成 README 徽章
5. 同源 push / PR 把 `docs/coverage-badge.svg` 提交回该分支（fork PR 跳过；`[skip ci]`）
6. 同源 PR 评论覆盖率表
7. 若配置了 `CODECOV_TOKEN`，再尝试 Codecov（`continue-on-error`，失败不阻断）
8. 最后 `report --fail-under-lines 90`（先上传报告，门禁失败也能下载 HTML）

同一 workflow 里还有：

| Job | 命令 |
|---|---|
| `test` | Ubuntu / macOS / Windows，`--all-features`；Ubuntu 额外 `--no-default-features` |
| `examples` | `cargo build --examples --all-features` |
| `clippy` | `cargo clippy --workspace --all-targets --all-features -- -D warnings` |

## 测试地图

集成测试在 `tests/`。优先在这里加失败用例，不要扩大 `--ignore-filename-regex`。

| 文件 | 覆盖什么 |
|---|---|
| [`tests/expr.rs`](../../tests/expr.rs) | 表达式词法 / 运算 |
| [`tests/design_edges.rs`](../../tests/design_edges.rs) | 真实 / 异常表达式数据对照文档设计（不是覆盖率探测） |
| [`tests/tmpl.rs`](../../tests/tmpl.rs) | 标签、if/for、字符串/数组/对象/日期方法 |
| [`tests/templates.rs`](../../tests/templates.rs) | [`examples/template/*.rof`](../../examples/template/) 文件模板，锁定全部能力输出 |
| [`tests/runtime.rs`](../../tests/runtime.rs) | 运行时赋值、切片、作用域 |
| [`tests/custom_fn.rs`](../../tests/custom_fn.rs) | `register_fn` / `register_method` / 过程宏 |
| [`tests/web.rs`](../../tests/web.rs) | Axum `oneshot`、Actix `init_service`（不绑端口） |
| [`tests/escape_cache.rs`](../../tests/escape_cache.rs) | HTML 转义、代码缓存 |
| [`tests/value_ops.rs`](../../tests/value_ops.rs) | `RofValue` 运算与槽位 |
| [`tests/api_extra.rs`](../../tests/api_extra.rs) | 公开 API 边角 |
| [`tests/pub_surface.rs`](../../tests/pub_surface.rs) | 对外类型 / 选项 |
| [`tests/coverage.rs`](../../tests/coverage.rs) / [`gap.rs`](../../tests/gap.rs) / [`more_cover.rs`](../../tests/more_cover.rs) / [`deep_cover.rs`](../../tests/deep_cover.rs) / [`cov_gaps.rs`](../../tests/cov_gaps.rs) | 补行覆盖的路径（错误分支、watch、serde、builtin / `RofStr`） |

可运行示例（不算进 llvm-cov 的 lib 行，但 CI `examples` job 会编过）：[`examples/main.rs`](../../examples/main.rs)（文件模板）、[`basic.rs`](../../examples/basic.rs)、[`axum.rs`](../../examples/axum.rs) / [`actix.rs`](../../examples/actix.rs)（店面模板在 [`examples/site/`](../../examples/site/)）、[`concurrent.rs`](../../examples/concurrent.rs)。写法对照 [用例](examples.md)、[Web 接入](integrations.md)。

## 补覆盖率时注意

- 先看 HTML 报告里红色的 `src/` 行，再写最小 `tests/` 用例。
- 模板能力变更：更新 [特性](features.md) + [用例](examples.md) + 对应测试。
- 不要为了数字去测生成代码或 `target/`。
- `rof-macros` 是过程宏，行覆盖主要体现在调用方测试（`custom_fn.rs`）。

性能数字不在本页，见 [基准](benchmarks.md)。
