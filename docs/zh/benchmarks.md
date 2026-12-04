# 基准

`benches/compare.rs` 把 **预编译后的渲染** 和 MiniJinja、Tera、Handlebars、Upon、Askama 放在同一组里比。Askama 在编译期生成 Rust，是下限参考，**不是**同一类运行时引擎。定位差异见 [目标](goals.md#和同类库差在哪)。

源码：[`benches/compare.rs`](../../benches/compare.rs) · 工具：[Criterion](https://docs.rs/criterion/latest/criterion/) 0.8（`html_reports`）

## 怎么跑

```bash
cargo bench --bench compare
```

只跑一组：

```bash
cargo bench --bench compare -- simple
cargo bench --bench compare -- page
cargo bench --bench compare -- compile
```

HTML 报告在 `target/criterion/<group>/report/index.html`。比较两次：

```bash
cargo bench --bench compare -- --save-baseline before
# …改代码…
cargo bench --bench compare -- --baseline before
```

开发依赖版本钉在根 [`Cargo.toml`](../../Cargo.toml)：Askama 0.16、MiniJinja 3.1（`serde`）、Tera 2.4、Handlebars 6.4、Upon 0.11、Criterion 0.8。

## 测的是什么

默认计时区是 **render**。ROF 和 Tera 在 Criterion `iter_batched` 的 setup 里绑定数据（`rof_ctx!` / `TeraContext::from_serialize`），迭代里只 `render`。

例外：

| 组 | 计时区 |
|---|---|
| `page_bind` | 含 serde / 构造上下文 + 渲染（看绑定成本） |
| `compile` / `compile_page` / `compile_expr` | 把源码编进引擎（Askama 不参加：它没有运行时 compile） |

每组 setup 会断言各引擎输出字节一致，避免「更快但结果不同」。

MiniJinja 3 需要 `minijinja::value::Serde` 包一层 serde 数据；Upon 0.11 用 `add_function` 而不是已弃用的 `add_filter`。

## 组别

微基准（盯一个特性）：

| 组 | 场景 | 量级 |
|---|---|---|
| `simple` | `Hello {%$.name%}`，无转义 | 单字段 |
| `escape` | HTML 转义一段文本 | `AutoEscape::Html` |
| `teams` | 循环队伍列表 | 50 队 |
| `big_table` | 嵌套表格 | 50×10 |
| `include` | 列表 + include 片段 | 50 项 |
| `compile` | 编译 include 列表示例 | 单次 `add_template` |

接近真实页面（layout include、转义、分支、字段链、算术、方法/过滤器）：

| 组 | 场景 | 量级 |
|---|---|---|
| `page` | header/nav/footer include + 文章列表 | 8 nav / 20 posts |
| `page_bind` | 同上，计时含绑数据 | 同上 |
| `catalog` | 库存分支、标签、转义描述 | 48 项 |
| `deep` | `user.profile.address.*` 深路径 | 无 1～2 字段特化 |
| `expr` | `qty * price`、`qty > 1` | 40 项 |
| `filters` | trim 再转义（ROF 方法 vs Jinja/Tera filter） | 40 项 |
| `compile_page` / `compile_expr` | 编译上述 page / expr 源码 | — |

对应 ROF 写法见 [用例](examples.md) 的 include、转义、循环、方法链。

## 怎么读结果

- 比 **预编译 render**，不要拿 Askama 的 ns 当「ROF 应该一样快」：Askama 没有运行时 IR。
- MiniJinja / Handlebars / Upon 在 `render` 内做 serde，ROF/Tera 的 `page` 组把绑定放在 setup，数字更接近「热路径只写 buffer」。
- 对象 `for-in` 用 `BTreeMap` 是刻意的稳定键序，见 [目标](goals.md#设计约束实现时也不破)，不要为了榜单换成 `HashMap`。
- 默认 `auto_escape` 关闭；`escape` / `page` / `catalog` / `filters` 组会显式打开 HTML 转义，见 [数据](data.md#自动转义)。

覆盖率门禁与测试地图见 [覆盖率](coverage.md)，不在本页。
