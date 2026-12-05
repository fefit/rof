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
| `simple` | 83 ns | 135 ns | **70 ns** | 198 ns | 134 ns | 38 ns |
| `escape` | **140 ns** | 279 ns | 184 ns | 305 ns | 261 ns | 141 ns |
| `teams` | **3.78 µs** | 9.28 µs | 5.54 µs | 29.00 µs | 10.49 µs | 1.09 µs |
| `big_table` | **10.12 µs** | 39.40 µs | 15.78 µs | 91.09 µs | 17.42 µs | 4.55 µs |
| `include` | **3.50 µs** | 10.03 µs | 5.45 µs | 27.18 µs | 9.46 µs | — |
| `page` | **4.07 µs** | 8.18 µs | 7.87 µs | 39.71 µs | 10.14 µs | — |
| `page_bind` | **7.05 µs** | 8.19 µs | 9.62 µs | 38.93 µs | 9.75 µs | — |
| `catalog` | **13.96 µs** | 31.92 µs | 23.19 µs | 109.77 µs | 35.42 µs | 4.90 µs |
| `deep` | **371 ns** | 663 ns | 590 ns | 1.85 µs | 802 ns | 146 ns |
| `expr` | **3.03 µs** | 9.02 µs | 6.48 µs | 29.03 µs | — | 699 ns |
| `filters` | **2.64 µs** | 6.44 µs | 4.31 µs | 10.57 µs | 4.80 µs | 1.76 µs |
| `article`（28.1 KiB） | **35.13 µs** | 68.43 µs | 72.95 µs | 328.99 µs | 74.14 µs | — |
| `article_bind` | **52.66 µs** | 68.75 µs | 87.59 µs | 334.78 µs | 73.68 µs | — |
| `listing`（38.3 KiB） | **51.27 µs** | 105.32 µs | 108.75 µs | 465.38 µs | 122.03 µs | — |
| `listing_bind` | **80.31 µs** | 109.93 µs | 130.72 µs | 460.90 µs | 121.75 µs | — |

加粗 = 该行最快的 **运行时** 引擎（不含 Askama）。`simple` 是 Tera 最快；其余是 ROF。

相对 ROF 的耗时（越小越快）：

| 组 | ROF | MiniJinja | Tera | Handlebars | Upon | Askama |
|---|---:|---:|---:|---:|---:|---:|
| `simple` | 1.00× | 1.63× | 0.84× | 2.39× | 1.62× | 0.46× |
| `escape` | 1.00× | 1.99× | 1.31× | 2.18× | 1.86× | 1.01× |
| `teams` | 1.00× | 2.46× | 1.47× | 7.68× | 2.78× | 0.29× |
| `big_table` | 1.00× | 3.89× | 1.56× | 9.00× | 1.72× | 0.45× |
| `include` | 1.00× | 2.87× | 1.56× | 7.77× | 2.70× | — |
| `page` | 1.00× | 2.01× | 1.94× | 9.77× | 2.49× | — |
| `page_bind` | 1.00× | 1.16× | 1.37× | 5.53× | 1.38× | — |
| `catalog` | 1.00× | 2.29× | 1.66× | 7.86× | 2.54× | 0.35× |
| `deep` | 1.00× | 1.79× | 1.59× | 4.98× | 2.16× | 0.39× |
| `expr` | 1.00× | 2.98× | 2.14× | 9.58× | — | 0.23× |
| `filters` | 1.00× | 2.44× | 1.63× | 4.01× | 1.82× | 0.67× |
| `article` | 1.00× | 1.95× | 2.08× | 9.37× | 2.11× | — |
| `article_bind` | 1.00× | 1.31× | 1.66× | 6.36× | 1.40× | — |
| `listing` | 1.00× | 2.05× | 2.12× | 9.08× | 2.38× | — |
| `listing_bind` | 1.00× | 1.37× | 1.63× | 5.74× | 1.52× | — |

`page_bind` 相对 `page` 多出来的是 serde / `rof_ctx!`（ROF 4.07 µs → 7.05 µs）。大页面上绑定更贵：`article` 35.13 µs → 52.66 µs，`listing` 51.27 µs → 80.31 µs。MiniJinja / Handlebars / Upon 本来就在 `render` 里做序列化，它们的 bind 行几乎不动。

### Compile（仅运行时引擎）

| 组 | ROF | MiniJinja | Tera | Handlebars | Upon |
|---|---:|---:|---:|---:|---:|
| `compile` | 868 ns | 760 ns | 1.92 µs | 5.96 µs | **721 ns** |
| `compile_page` | 2.44 µs | 2.22 µs | 5.12 µs | 25.36 µs | **2.04 µs** |
| `compile_expr` | 1.40 µs | **1.22 µs** | 2.76 µs | 11.16 µs | — |

相对 ROF：

| 组 | ROF | MiniJinja | Tera | Handlebars | Upon |
|---|---:|---:|---:|---:|---:|
| `compile` | 1.00× | 0.88× | 2.21× | 6.86× | 0.83× |
| `compile_page` | 1.00× | 0.91× | 2.10× | 10.39× | 0.84× |
| `compile_expr` | 1.00× | 0.87× | 1.97× | 7.97× | — |

ROF 的 compile 和 MiniJinja / Upon 同一档。Tera 大约 2 倍；Handlebars 慢几倍。

## 怎么读结果

- 比 **预编译 render**，不要拿 Askama 的 ns 当「ROF 应该一样快」：Askama 没有运行时 IR。
- MiniJinja / Handlebars / Upon 在 `render` 内做 serde，ROF/Tera 的 `page` / `article` / `listing` 把绑定放在 setup，数字更接近「热路径只写 buffer」。一次真实请求更接近 `*_bind` 那一行。
- `article` / `listing` 才是服务端整页的数字（28～38 KiB、几十次 include）。`page` / `catalog` 仍是小场景隔离。
- 对象 `for-in` 用插入序是刻意的（稳定、接近 JS），见 [目标](goals.md#设计约束实现时也不破)，不要为了榜单换成 `HashMap`。
- 默认 `auto_escape` 关闭；`escape` / `page` / `catalog` / `filters` 组会显式打开 HTML 转义，见 [数据](data.md#自动转义)。

覆盖率门禁与测试地图见 [覆盖率](coverage.md)，不在本页。
