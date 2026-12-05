# 基准

`benches/compare.rs` 把 **预编译后的渲染** 和 MiniJinja、Tera、Handlebars、Upon、Askama 放在同一组里比。Askama 在编译期生成 Rust，是下限参考，**不是**同一类运行时引擎。定位差异见 [目标](goals.md#和同类库差在哪)。本机数字见 [实测快照](#实测快照本机)。

源码：[`benches/compare.rs`](../../benches/compare.rs) · 工具：[Criterion](https://docs.rs/criterion/latest/criterion/) 0.8（`html_reports`）

## 怎么跑

```bash
cargo bench --bench compare
```

只跑一组：

```bash
cargo bench --bench compare -- simple
cargo bench --bench compare -- page
cargo bench --bench compare -- article
cargo bench --bench compare -- listing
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
| `page_bind` / `article_bind` / `listing_bind` | 含 serde / 构造上下文 + 渲染（看绑定成本） |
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

小混合页（layout include、转义、分支、字段链、算术、方法/过滤器）：

| 组 | 场景 | 量级 |
|---|---|---|
| `page` | header/nav/footer include + 文章列表 | 8 nav / 20 posts |
| `page_bind` | 同上，计时含绑数据 | 同上 |
| `catalog` | 库存分支、标签、转义描述 | 48 项 |
| `deep` | `user.profile.address.*` 深路径 | 无 1～2 字段特化 |
| `expr` | `qty * price`、`qty > 1` | 40 项 |
| `filters` | trim 再转义（ROF 方法 vs Jinja/Tera filter） | 40 项 |
| `compile_page` / `compile_expr` | 编译上述 page / expr 源码 | — |

服务端整页（输出几十 KiB、大量 partial）。源码 [`benches/realistic.rs`](../../benches/realistic.rs)。Askama 不参加（有 include）。

| 组 | 场景 | 量级 |
|---|---|---|
| `article` | 博客正文：header、嵌套导航（12×4）、面包屑、16 段长文、48 条评论（其中 16 条各 2 条回复）、相关阅读、分页、侧栏、页脚 | 输出 **28.1 KiB**；4 个 layout include + 48 个评论 include |
| `article_bind` | 同上，计时含绑数据 | 同上 |
| `listing` | 分类列表：页头页脚 + 16 个筛选 + 96 个商品卡片 include + 分页 | 输出 **38.3 KiB**；3 个 layout include + 96 个卡片 include |
| `listing_bind` | 同上，计时含绑数据 | 同上 |

对应 ROF 写法见 [用例](examples.md) 的 include、转义、循环、方法链。

## 实测快照（本机）

本机 Criterion **slope** 估计（CLI 里的 `time:`），不是 CI 平均。改热路径之后请先重跑上面的命令，再下结论。

| | |
|---|---|
| 日期 | 2026-12-05 |
| CPU | Apple M5 Pro（18 核） |
| 内存 | 24 GB |
| rustc / cargo | 1.98.1 |
| Criterion | 0.8.2 |
| 引擎 | ROF 0.1.0、MiniJinja 3.1、Tera 2.4、Handlebars 6.4、Upon 0.11、Askama 0.16 |

Askama 是编译期生成的 Rust，只作下限，不是同一类。`—` 表示该组没有这个引擎（`include` / `page` / `article` / `listing` 没有 Askama 用例；Upon 表达式没有 `*` / `>`，所以 `expr` / `compile_expr` 跳过；Askama 没有运行时 compile）。

### 预编译 render

| 组 | ROF | MiniJinja | Tera | Handlebars | Upon | Askama |
|---|---:|---:|---:|---:|---:|---:|
| `simple` | 116 ns | 135 ns | **68 ns** | 202 ns | 140 ns | 39 ns |
| `escape` | 169 ns | 270 ns | 190 ns | 318 ns | 259 ns | 137 ns |
| `teams` | **3.67 µs** | 9.12 µs | 5.30 µs | 28.90 µs | 10.00 µs | 1.07 µs |
| `big_table` | **9.80 µs** | 39.08 µs | 15.26 µs | 88.63 µs | 16.77 µs | 4.32 µs |
| `include` | **3.38 µs** | 9.90 µs | 5.21 µs | 24.52 µs | 7.65 µs | — |
| `page` | **3.97 µs** | 8.00 µs | 7.02 µs | 38.98 µs | 9.39 µs | — |
| `page_bind` | **7.11 µs** | 7.92 µs | 9.34 µs | 40.60 µs | 9.52 µs | — |
| `catalog` | **13.86 µs** | 31.62 µs | 22.78 µs | 112.03 µs | 35.15 µs | 4.83 µs |
| `deep` | 406 ns | 677 ns | 621 ns | 1.85 µs | 809 ns | 150 ns |
| `expr` | **3.24 µs** | 9.30 µs | 6.65 µs | 29.44 µs | — | 699 ns |
| `filters` | **2.69 µs** | 6.59 µs | 4.25 µs | 10.89 µs | 4.90 µs | 1.75 µs |
| `article`（28.1 KiB） | **33.40 µs** | 65.24 µs | 70.97 µs | 308.59 µs | 68.99 µs | — |
| `article_bind` | **51.42 µs** | 66.21 µs | 86.70 µs | 330.70 µs | 70.00 µs | — |
| `listing`（38.3 KiB） | **49.16 µs** | 105.72 µs | 107.64 µs | 449.39 µs | 116.51 µs | — |
| `listing_bind` | **79.88 µs** | 107.61 µs | 129.96 µs | 448.72 µs | 115.65 µs | — |

加粗 = 该行最快的 **运行时** 引擎（不含 Askama）。`simple` 是 Tera 最快；其余是 ROF。

相对 ROF 的耗时（越小越快）：

| 组 | ROF | MiniJinja | Tera | Handlebars | Upon | Askama |
|---|---:|---:|---:|---:|---:|---:|
| `simple` | 1.00× | 1.17× | 0.59× | 1.75× | 1.21× | 0.34× |
| `escape` | 1.00× | 1.60× | 1.13× | 1.88× | 1.54× | 0.81× |
| `teams` | 1.00× | 2.49× | 1.44× | 7.87× | 2.72× | 0.29× |
| `big_table` | 1.00× | 3.99× | 1.56× | 9.04× | 1.71× | 0.44× |
| `include` | 1.00× | 2.93× | 1.54× | 7.26× | 2.27× | — |
| `page` | 1.00× | 2.01× | 1.77× | 9.82× | 2.37× | — |
| `page_bind` | 1.00× | 1.11× | 1.31× | 5.71× | 1.34× | — |
| `catalog` | 1.00× | 2.28× | 1.64× | 8.08× | 2.54× | 0.35× |
| `deep` | 1.00× | 1.67× | 1.53× | 4.55× | 1.99× | 0.37× |
| `expr` | 1.00× | 2.87× | 2.05× | 9.08× | — | 0.22× |
| `filters` | 1.00× | 2.45× | 1.58× | 4.05× | 1.82× | 0.65× |
| `article` | 1.00× | 1.95× | 2.12× | 9.24× | 2.07× | — |
| `article_bind` | 1.00× | 1.29× | 1.69× | 6.43× | 1.36× | — |
| `listing` | 1.00× | 2.15× | 2.19× | 9.14× | 2.37× | — |
| `listing_bind` | 1.00× | 1.35× | 1.63× | 5.62× | 1.45× | — |

`page_bind` 相对 `page` 多出来的是 serde / `rof_ctx!`（ROF 3.97 µs → 7.11 µs）。大页面上绑定更贵：`article` 33.40 µs → 51.42 µs，`listing` 49.16 µs → 79.88 µs。MiniJinja / Handlebars / Upon 本来就在 `render` 里做序列化，它们的 bind 行几乎不动。

### Compile（仅运行时引擎）

| 组 | ROF | MiniJinja | Tera | Handlebars | Upon |
|---|---:|---:|---:|---:|---:|
| `compile` | 865 ns | 736 ns | 1.86 µs | 5.49 µs | **710 ns** |
| `compile_page` | 2.22 µs | 2.20 µs | 5.02 µs | 22.98 µs | **2.00 µs** |
| `compile_expr` | 1.36 µs | **1.21 µs** | 2.69 µs | 10.61 µs | — |

相对 ROF：

| 组 | ROF | MiniJinja | Tera | Handlebars | Upon |
|---|---:|---:|---:|---:|---:|
| `compile` | 1.00× | 0.85× | 2.15× | 6.34× | 0.82× |
| `compile_page` | 1.00× | 0.99× | 2.26× | 10.35× | 0.90× |
| `compile_expr` | 1.00× | 0.89× | 1.97× | 7.79× | — |

ROF 的 compile 和 MiniJinja / Upon 同一档。Tera 大约 2 倍；Handlebars 慢几倍。

## 怎么读结果

- 比 **预编译 render**，不要拿 Askama 的 ns 当「ROF 应该一样快」：Askama 没有运行时 IR。
- MiniJinja / Handlebars / Upon 在 `render` 内做 serde，ROF/Tera 的 `page` / `article` / `listing` 把绑定放在 setup，数字更接近「热路径只写 buffer」。一次真实请求更接近 `*_bind` 那一行。
- `article` / `listing` 才是服务端整页的数字（28～38 KiB、几十次 include）。`page` / `catalog` 仍是小场景隔离。
- 对象 `for-in` 用插入序是刻意的（稳定、接近 JS），见 [目标](goals.md#设计约束实现时也不破)，不要为了榜单换成 `HashMap`。
- 默认 `auto_escape` 关闭；`escape` / `page` / `catalog` / `filters` 组会显式打开 HTML 转义，见 [数据](data.md#自动转义)。

覆盖率门禁与测试地图见 [覆盖率](coverage.md)，不在本页。
