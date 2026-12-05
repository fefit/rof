# 目标和定位

这篇只回答「ROF 是给谁的、为什么这样设计、明确不做什么」。能力对照表见 [特性](features.md)，写法见 [语法](syntax.md)。

## 给谁用

- 模板作者习惯 JavaScript / 前端，不想再学一套 Jinja 方言。
- 服务端用 Rust（Axum、Actix、普通线程池），需要**一份引擎、多次并发渲染**。
- 页面、邮件、CSV、JSON 都可能当模板：转义必须能关，也能按模板打开。

不适合：需要编译期把模板变成 Rust 代码（那是 Askama）、需要完整 JS 运行时、或要把模板数据树在线程间传来传去。

## 三个目标

### 1. 易用：表达式就是 JS 子集

定界符里是表达式，不是另一种模板语言。`$` 是根数据，方法链式调用，箭头函数用在 `map` / `filter` 上。

**不支持语句块**（没有 `{ let x = 1; if (x) { ... } }` 这种）。流程用 `{%if%}` / `{%for%}` 标签，副作用用赋值和 `++` / `--`。

### 2. 够用：类型和方法覆盖常见模板

内置 `undefined` / `null` / bool / int / float / string / array / object / date / regexp / range / function。字符串按 Unicode 标量计长（`.chars().count()`），和 JS 的 UTF-16 不同。对象 `for-in` 按插入序（与 JS 字符串键一致）。不会像 ES2015 那样把数组下标键提前按数值排序。

### 3. 能并发：冻结 IR + 请求级数据

配置阶段可变：注册函数、加入模板、打开 `watch`。一旦共享，`Rof` 里的编译结果和函数表是冻结快照（`Send + Sync`）。`RofContext` / `RofValue` 用 `Rc` / `RefCell`，**不是** `Send`——每个渲染自己的树，热路径没有锁。

```text
主线程:  Rof::new → add_template / register_* / watch
            ↓ Arc<Rof>
请求 A:  rof_ctx!(…) → render → 本地 Vec<u8>
请求 B:  rof_ctx!(…) → render → 本地 Vec<u8>
```

## 明确不做

| 不做 | 原因 |
|---|---|
| 完整 JavaScript | 没有 `class`、`try/catch`、模块、`this` 绑定语义；箭头函数只为回调。 |
| `+=` / `*=` 等复合赋值 | 写 `{%n = n + 1%}` 或 `{%n++%}`。 |
| `switch` / `while` / `do` | 用 `if` / `elseif` 和 `for-in`。 |
| Jinja 过滤器管道 `\| safe` | 管道是 JS 的 `\|>`；可信 HTML 用 `safe()`。 |
| 默认 HTML 转义 | 很多模板不是 HTML；需要时设 `AutoEscape::Html`。 |
| 默认扫描工作目录 | `preload` 默认 `false`，避免把 cwd 当模板树。 |
| 把 `RofValue` 变成 `Send` | 数据树按请求隔离；跨线程只共享 `Arc<Rof>`。 |
| 编译期代码生成 | 运行时编译 + 缓存。Askama 是另一类引擎。 |

## 和同类库差在哪

| | ROF | MiniJinja / Tera | Askama |
|---|---|---|---|
| 模板方言 | 类 JavaScript | Jinja2 | Jinja2 → Rust 代码 |
| 数组变换 | `.map` / `.filter` / 箭头函数 | 过滤器 / 测试 | 编译期 Rust |
| 并发模型 | 冻结 IR + 每请求 `!Send` 数据 | 引擎可共享 | 生成的类型可共享 |
| 转义默认 | 关 | 通常开 | 通常开 |
| 自定义函数 | 每引擎实例 + 过程宏 | 环境 / 全局 | Rust 函数 |

基准：`cargo bench --bench compare`（预编译后的渲染；Askama 是编译期下限，不是同一类）。组别、计时区和读法见 **[基准](benchmarks.md)**，源码 [`benches/compare.rs`](../../benches/compare.rs)。行覆盖率门禁见 **[覆盖率](coverage.md)**。

## 设计约束（实现时也不破）

- 对象迭代按插入序（稳定、接近 JS 字符串键），不为速度换成无序的 `HashMap`。
- 默认 `auto_escape = Off`，默认 `preload = false`。
- 配置 API 是 `&mut self`，配完再共享。
- 额外依赖克制：运行时核心以外，文件监听走可选 `dev` 特性（`notify` + `glob`）。

相关：[文档首页](README.md) · [特性](features.md) · [基准](benchmarks.md) · [覆盖率](coverage.md)
