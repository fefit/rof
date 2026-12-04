# ROF 文档

ROF 是面向 Rust 的类 JavaScript 模板引擎。这篇首页只做**导航**：每篇文档只讲一类问题，避免同一段语法在 README、特性、语法、示例里各写一遍。

中英两套目录结构相同，改能力时请两边同步。English: [docs/en](../en/README.md)。

## 怎么读

| 你想… | 去读 |
|---|---|
| 判断要不要用 ROF | [目标和定位](goals.md) |
| 看库到底支持什么 | [特性清单](features.md) |
| 查某个写法合不合法 | [语法参考](syntax.md) |
| 查 `$`、转义、缓存、API | [数据与引擎](data.md) |
| 查某个内置方法 | [内置函数](functions.md) |
| 对着输出抄一个完整片段 | [详细用例](examples.md) |
| 挂自己的函数 / 方法 | [自定义函数](custom.md) |
| 接到 Axum / Actix / 线程 | [Web 与并发](integrations.md) |
| 看行覆盖率怎么测、CI 门禁和报告 | [覆盖率](coverage.md) |
| 跑 / 解读 `cargo bench` | [基准](benchmarks.md) |
| 改测试、同步文档 | [贡献](contributing.md) |

仓库根目录的 [README.zh-CN.md](../../README.zh-CN.md) 是对外 landing page（定位 + 30 秒上手 + 指向这里），**不**再展开完整语法表。

## 一句话定位

用 JavaScript 习惯写模板，用 Rust 在服务端渲染；编译一次、跨线程共享引擎，每次请求自己的数据树。

```rust
use rof::{rof_ctx, AutoEscape, Rof, RofOptions};

let mut rof = Rof::new(RofOptions {
  auto_escape: AutoEscape::Html,
  ..Default::default()
});
rof.add_template("hello", "Hi {%$.name%}")?;
let mut buf = Vec::new();
rof.render("hello", rof_ctx!({ name: "Ada" }), &mut buf)?;
```

## 线程约定（所有接入文档共用）

1. `&mut self` 完成配置：`add_template`、`register_*`、`watch`。
2. 之后把 `Arc<Rof>` 放进 Web 状态或线程池（`Send + Sync`）。
3. **不要**把 `RofContext` / `RofValue` 放进共享状态（它们是 `!Send`）。
4. 每个请求 / 任务新建 `rof_ctx!(...)`，写入本地 `Vec<u8>`。

源码入口：[`src/lib.rs`](../../src/lib.rs) · 模板用例：[examples.md](examples.md) · 质量：[coverage.md](coverage.md)、[benchmarks.md](benchmarks.md)
