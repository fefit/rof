# 数据与引擎

`$` 怎么来、值长什么样、转义 / 缓存 / 渲染 API。语法标签见 [语法](syntax.md)，接入 Web 见 [集成](integrations.md)。

## 构造 `$`

三种等价方式：

```rust
use rof::{rof_ctx, RofContext};
use serde::Serialize;

#[derive(Serialize)]
struct Page { title: String }

let page = Page { title: "ROF".into() };
let ctx = RofContext::from_ser(&page)?;
let ctx = RofContext::from_str("{ title: 'ROF' }", None)?;
let ctx = rof_ctx!(page);
let ctx = rof_ctx!({ title: "ROF", n: 1 + 2, ok: true, items: ["a", "b"] });
```

`rof_ctx!` 接受数字、字符串、布尔、`null`、数组、对象，以及实现了 `Serialize` 的标识符。多数情况用宏即可，不必手写 `from_ser`。`rof_ctx!()` 是空对象（`typeof($)` → `"object"`），不是 `undefined`。

`RofContext` / `RofValue` 是 `!Send`（每请求一棵 `Rc` 树）。`RofContext` 可 `Clone`（根 `$` 只加 `Rc` 计数）。后续渲染若要跳过 serde：

```rust
let ctx = rof_ctx!(page);
let data = ctx.data().clone();
rof.render("page", ctx.clone(), &mut buf)?;
rof.render_value("page", data, &mut buf)?;
```

## 运行时类型

| `typeof(x)` | 值 |
|---|---|
| `undefined` | 缺字段、未赋值、`find` 失败 |
| `null` | JSON / 字面量 `null` |
| `boolean` | `true` / `false` |
| `number` | `i64` 或 `f64`（含 `Infinity`） |
| `string` | Unicode 字符串；`.length` = `.chars().count()` |
| `array` | 有序列表 |
| `object` | 插入序 |
| `date` | chrono 日期时间 |
| `regexp` | `re(...)` |
| `range` | `range(...)` |
| `function` | 箭头函数或绑定后的方法 |

输出一个值时走 `Display`：数组用逗号连接，对象是 `[object Object]`，range 是 `[object Range]`，函数是 `function(){ [native code] }`。循环或过深的数组在 8 层后打印 `...`。需要结构文本时用 `json_stringify`（对象里的 `undefined` 字段会被丢掉；循环引用或嵌套超过 32 层报错）。对象 `for-in` / `object_keys` 按插入序：模板字面量和 serde 结构体保持书写顺序；从 `BTreeMap` 转换时用其排序作为插入序；`HashMap` 没有确定顺序。不会像 ES2015 那样把数组下标键提前。

## 自动转义

静态模板文本永不转义。`{% expr %}` 跟随该模板的 `AutoEscape`。

默认 `AutoEscape::None`。HTML 应用请用 `Rof::html()`（或 `RofOptions::html()`）。仍可覆盖单个模板：

```rust
use rof::{AutoEscape, Rof, TemplateOptions, rof_ctx};

let mut rof = Rof::html();
rof.add_template_with(
  "mail.txt",
  "Hello {%$.name%}",
  TemplateOptions::new().auto_escape(AutoEscape::None),
)?;
// 模板里：{%safe($.html)%}
```

`Html` 转义 `& < > " '`。`safe(value)` / `RofValue::into_safe` 是信任边界：只给自己生成或已消毒的标记用。之后可用 `set_template_options` 改已登记模板（文件模板会从缓存剔除，下次重编译）。

## 命名模板 vs 文件模板 vs 临时代码

```rust
// 命名（挂在引擎上，随 Arc<Rof> 一起冻结）
rof.add_template("home", "<h1>{%$.title%}</h1>")?;
rof.render("home", ctx, &mut buf)?;

// 文件（相对 template_dir；默认首次 render 时编译）
let rof = Rof::new(RofOptions {
  template_dir: "views".into(),
  preload: false,
  ..Default::default()
});
rof.render("home.rof", ctx, &mut buf)?;
rof.add_file_template("home.rof")?;
rof.clear_file_cache();
rof.preload()?;

// 临时代码（按源码哈希缓存）
rof.render_code("Hi {%$.name%}", ctx, &mut buf)?;
rof.render_code_with(code, ctx, &mut buf, TemplateOptions::new().auto_escape(AutoEscape::Html))?;
```

文件模板里的 `include` 相对**当前文件所在目录**。命名模板的 `include` 先找其它命名模板，再当文件路径。解析后的文件路径必须仍在 `template_dir` 下。

## watch（`dev` 特性，默认开启）

`watch` 把匹配路径标为过期，**下次渲染**才从磁盘重编译，其它缓存不受影响。必须在共享 `Arc<Rof>` **之前**对 `&mut self` 调用。

```rust
rof.watch(&WatchOptions::builder().add_exclude("*.tmp").add_exclude("*.swp").build())?;
```

排除规则是相对 `template_dir` 的 glob。

## 渲染 API 一览

| 方法 | 作用 |
|---|---|
| `render(key, ctx, &mut W)` | 命名或文件 |
| `render_value(key, RofValue, &mut W)` | 已有 `$` |
| `render_code(src, ctx, &mut W)` | 字符串源码 |
| `render_code_with(..., TemplateOptions)` | 带本次转义 |
| `render_code_value(src, RofValue, &mut W)` | 源码 + 已有 `$` |

`W: std::io::Write`。`Vec<u8>` 最常见；也可以写文件或自定义 writer。

## `RofOptions`

| 字段 | 默认 | 含义 |
|---|---|---|
| `template_dir` | 进程 cwd | 文件模板根；文件 `include` 不能逃出该目录 |
| `left_delimiter` | `"{%"` | 左定界符 |
| `right_delimiter` | `"%}"` | 右定界符 |
| `auto_escape` | `None` | 未覆盖时的输出转义；HTML 用 `Rof::html()` |
| `preload` | `false` | 构造时扫描并编译目录 |
| `allow_dynamic_include` | `false` | 允许名字不是字符串字面量的 `{%include(expr)%}` |
| `report_errors` | `false` | 编译/渲染失败时把 codespan 诊断打到 stderr |

`TemplateError` / `RuntimeError` 的 `Display` 是一行人话（`the variable 'x' is undefined`、`map() expects a function, got number`）。字节偏移在错误值上。服务端日志请保持 `report_errors` 关闭；本地调试再打开，stderr 会打出高亮片段（TTY 才上色）。编译失败标题是 “compiling the template failed”，渲染失败是 “rendering the template failed”。

## Cargo 特性

| 特性 | 默认 | 内容 |
|---|---|---|
| `dev` | 开 | `notify` 监听 + `glob` 排除 |

关掉：`rof = { version = "0.1", default-features = false }`。无 `watch`。

相关：[语法](syntax.md) · [用例](examples.md)（转义、文件、watch） · [Web](integrations.md) · [覆盖率](coverage.md) · [基准](benchmarks.md)（`escape` / `page` 组打开 HTML 转义）
