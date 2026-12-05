# ROF

[![CI](https://github.com/fefit/rof/actions/workflows/ci.yml/badge.svg)](https://github.com/fefit/rof/actions/workflows/ci.yml)
[![coverage](docs/coverage-badge.svg)](docs/zh/coverage.md)

[English](README.md) · [简体中文](README.zh-CN.md) · [完整文档](docs/zh/README.md)

ROF 是面向 Rust 的**类 JavaScript 模板引擎**：表达式、数组 / 对象方法、日期和正则都按前端习惯来写。编译后的模板是冻结的 `Send + Sync` 快照——用 `&mut self` 配好引擎，再把 `Arc<Rof>` 跨线程共享；每次渲染使用独立的 `RofContext`（`!Send`），热路径不加锁。

**AI coding：** 本库部分源码来自 AI coding。

## 目标

| 目标 | 含义 |
|---|---|
| **易用** | 表达式贴近 JavaScript（不支持语句块），前端同学几乎零学习成本。 |
| **够用** | 内置 `array` / `object` / `date` / 正则 / `range` 及对应方法，覆盖页面、邮件、JSON、报表等模板场景。 |
| **能并发** | 编译结果冻结后可安全共享；数据树按请求隔离，Web 服务里一份引擎、多次渲染。 |

详细设计原则、非目标、以及和 MiniJinja / Tera / Askama 的差异见 [目标和定位](docs/zh/goals.md)。

## 特征一览

- **类 JS 表达式**：`$` 根数据、可选链 `?.`、空值合并 `??`、严格相等、位运算、`**`、模板字符串、箭头函数、管道 `|>`。
- **控制流**：`if` / `elseif` / `else`，`for-in`（1～3 个绑定）+ `break` / `continue`。
- **组合模板**：静态 / 动态 `include`、捕获输出、独立 `$` 作用域、循环引用检测。
- **方法而不是过滤器**：`{%$.items.filter(x => x.ok).map(x => x.name).join(", ")%}`，不是 Jinja 的 `| filter`。
- **HTML 转义可选**：默认关闭（模板不一定是 HTML）；引擎级或单模板打开，`{%safe(html)%}` 标记可信内容。
- **三种数据入口**：`rof_ctx!`、serde `from_ser`、表达式 `from_str`。
- **三种渲染方式**：命名字符串模板、磁盘文件模板、一次性 `render_code`。
- **可扩展**：`register_fn` / `register_method`，或 `#[rof::function]` / `#[rof::method]`。

完整能力清单：[特性](docs/zh/features.md)。带输出的用例：[用例](docs/zh/examples.md)。

## 30 秒上手

```bash
cargo add rof
```

```rust
use rof::{rof_ctx, Rof};

fn main() -> anyhow::Result<()> {
  let mut rof = Rof::html();
  rof.add_template("hello", "Hello {%$.name%}")?;
  let mut buf = Vec::new();
  rof.render("hello", rof_ctx!({ name: "Ada" }), &mut buf)?;
  assert_eq!(std::str::from_utf8(&buf)?, "Hello Ada");
  Ok(())
}
```

## 高级用法

上面的 Hello World 只是下限。模板里可以直接写类 JS 表达式；一个 `Rof` 还可以挂 **宿主函数**、**类型方法** 和 **Rust 原生类型**。

### 自定义函数与类型方法

`register_fn` 加全局函数；`register_method` 给 `String` / `Array` / `Object` / `Date` 加方法（`FuncType::{String,Array,Object,Date}Proto`）。同名覆盖内置。下面这个购物车还用了 `filter` / `map` / `reduce`、可选链、`include` 和 `for-in`：

```rust
use rof::{func::FuncType, rof_ctx, value::RofValue, Rof};

fn main() -> anyhow::Result<()> {
  let mut rof = Rof::html();
  rof
    .register_fn("money", |args, _| {
      let n = args.first().and_then(|v| v.as_f64()).unwrap_or(0.0);
      Ok(RofValue::from(format!("${:.2}", n)))
    })
    .register_method(FuncType::StringProto, "slug", |this, _, _| {
      Ok(RofValue::from(
        this
          .as_str()
          .map(|s| s.trim().to_lowercase().replace(' ', "-"))
          .unwrap_or_default(),
      ))
    })
    .add_template("row", "{%$.name%} × {%$.qty%} = {%money($.qty * $.price)%}")?
    .add_template(
      "cart",
      r#"<h1>{%$.title.slug()%}</h1>
{%for((item, i) in $.items.filter(x => x.ok))%}{%i%}. {%include("row", item)%}
{%/for%}<p>{%$.items.filter(x => x.ok).map(x => x.name).join(" · ")%}</p>
<p>{%money($.items.filter(x => x.ok).map(x => x.qty * x.price).reduce((a, b) => a + b, 0))%}</p>
<p>{%$.user?.city ?? "n/a"%}</p>"#,
    )?;

  let mut buf = Vec::new();
  rof.render(
    "cart",
    rof_ctx!({
      title: "Ada Lovelace",
      user: { city: "Paris" },
      items: [
        { name: "pen", qty: 2, price: 3, ok: true },
        { name: "skip", qty: 9, price: 1, ok: false },
        { name: "ink", qty: 1, price: 4, ok: true },
      ],
    }),
    &mut buf,
  )?;
  print!("{}", std::str::from_utf8(&buf)?);
  Ok(())
}
```

输出：

```
<h1>ada-lovelace</h1>
0. pen × 2 = $6.00
1. ink × 1 = $4.00
<p>pen · ink</p>
<p>$10.00</p>
<p>Paris</p>
```

### 过程宏与 `RofType`

`Rof::new()` / `Rof::html()` 会收集当前二进制里的 `#[rof::function]` / `#[rof::method]`。`#[derive(RofType)]` 把 Rust 结构体映射成模板对象，可作函数参数或返回值：

```rust
use rof::value::RofValue;

#[rof::function]
fn concat_all(args: &[RofValue]) -> String {
  args.iter().map(|v| v.to_string()).collect()
}

#[rof::method(array, name = "sum")]
fn sum(this: Vec<i64>) -> i64 {
  this.iter().sum()
}

#[derive(rof::RofType)]
struct Point {
  x: i64,
  y: i64,
}

#[rof::function]
fn hypot(p: Point) -> i64 {
  p.x * p.x + p.y * p.y
}

#[rof::function]
fn origin() -> Point {
  Point { x: 0, y: 0 }
}
```

```
{%concat_all(1, "x")%} {%hypot({ x: 3, y: 4 })%} {%[2, 3].sum()%} {%origin().x%}
```

输出：`1x 25 5 0`

签名、`FromRofArg` / `IntoRofRet`、以及 clone 后再 `register_*` 的写时复制：[自定义函数](docs/zh/custom.md)。更多片段：[用例 §14](docs/zh/examples.md#14-自定义函数与方法)。

## 文档分工

根目录 README 只负责定位和入口。细则全部在 `docs/zh`：

| 文档 | 读它为了什么 |
|---|---|
| [文档首页](docs/zh/README.md) | 导航：先读哪一篇 |
| [目标和定位](docs/zh/goals.md) | 为什么做 ROF、适用场景、明确不做的事 |
| [特性清单](docs/zh/features.md) | 库支持哪些能力（对照表） |
| [语法](docs/zh/syntax.md) | 定界符、字面量、运算符、控制流 |
| [数据与引擎](docs/zh/data.md) | `$`、类型、转义、缓存、watch、渲染 API |
| [内置函数](docs/zh/functions.md) | 每个方法的签名和例子 |
| [详细用例](docs/zh/examples.md) | 按能力拆开的可对照输出 |
| [自定义函数](docs/zh/custom.md) | 闭包、过程宏、`RofType` |
| [Web 与并发](docs/zh/integrations.md) | Axum / Actix / 线程 |
| [覆盖率](docs/zh/coverage.md) | llvm-cov 门禁、测试地图 |
| [基准](docs/zh/benchmarks.md) | `cargo bench --bench compare` |
| [贡献](docs/zh/contributing.md) | 改测试、同步中英文档 |

English docs: [docs/en](docs/en/README.md).

## 可运行示例

```bash
cargo run --example basic        # 命名模板、转义、include、自定义函数
cargo run --example axum         # http://127.0.0.1:3000  (/, /shop, /article)
cargo run --example actix
cargo run --example concurrent   # 多线程共享 Arc<Rof>
```

## 测试与基准

```bash
cargo test --all-features
cargo llvm-cov --all-features --fail-under-lines 90
cargo bench --bench compare
```

行覆盖率门禁、测试文件分工，以及 GitHub Actions 报告（Job Summary、HTML artifact、PR 评论）：[覆盖率](docs/zh/coverage.md)。各组含义和怎么读数字：[基准](docs/zh/benchmarks.md)。`notify` 9（默认 `dev` 特性）需要 **Rust 1.91+**。
