# 特性清单

对照表：库**已经支持**的能力。写法细则 → [语法](syntax.md)；每个方法 → [函数](functions.md)；带输出的片段 → [用例](examples.md)。

## 引擎与渲染

| 能力 | 入口 |
|---|---|
| 命名字符串模板 | `add_template` / `add_template_with` → `render` |
| 文件模板（首次渲染编译） | `RofOptions.template_dir` + `render("home.rof", …)` |
| 立即编译文件 | `add_file_template` / `add_file_template_with` |
| 一次性代码 | `render_code` / `render_code_with` |
| 复用已有 `RofValue`（跳过 serde） | `render_value` / `render_code_value` |
| 自定义定界符 | `left_delimiter` / `right_delimiter` |
| 单模板转义覆盖 | `TemplateOptions` / `set_template_options` |
| 预编译目录 | `preload()` 或 `RofOptions.preload` |
| 清文件缓存 | `clear_file_cache()` |
| 文件监听（`dev` 特性，默认开） | `watch(&WatchOptions::builder()…)` |
| 过程宏函数发现 | `Rof::new` 自动收集；也可 `discover()` |

## 数据

| 能力 | 说明 |
|---|---|
| `rof_ctx!(…)` | 字面量、数组、对象、标识符（`Serialize`） |
| `RofContext::from_ser` | 任意 `Serialize` |
| `RofContext::from_str` | 模板同款表达式；可带外层 ctx |
| `$` | 根对象；缺字段是 `undefined` |
| 赋值变量 | 模板内 `{%name = …%}`，与 `$` 分开 |
| `Clone` 上下文 | 根 `$` 是廉价 `Rc` 计数 |
| 类型 | `undefined` `null` bool int float string array object date regexp range function |

## 语法

| 能力 | 例子 |
|---|---|
| 输出 | `{%$.title%}` |
| 注释 | `{%* … *%}` |
| raw（不解析） | `{%raw%}{% 1+2 %}{%/raw%}` |
| 赋值 / 属性写 | `{%n = 1%}` `{%obj.x = 2%}` `{%arr[0] = 3%}` |
| 自增自减 | `{%n++%}` `{%++n%}` `{%n--%}` `{%--n%}` |
| if / elseif / else | `{%if(a)%}…{%elseif(b)%}…{%else%}…{%/if%}`（必须闭合） |
| for-in 1～3 绑定 | `item` / `(value, key)` / `(value, key, index)` — 元组要加内层 `()` |
| break / continue | 循环体内 |
| 遍历数组、对象、字符串、range | 对象按插入序 |
| include 语句 | `{%include("card", { title })%}` |
| include 捕获 | `{%html = include("card")%}` |
| 动态 include 名 | `{%include(name)%}`（需 `allow_dynamic_include`） |
| include 路径沙箱 | 文件 include 不能逃出 `template_dir` |
| 传 `$` 共享父数据 | `{%include("header", $)%}` |
| 循环 include 报错 | 检测环 |
| 人话错误信息 | `err.to_string()` 是一行（如 `the variable 'x' is undefined`）；`RofOptions.report_errors` 把 codespan 片段打到 stderr |

## 表达式（类 JS）

| 能力 | 记号 |
|---|---|
| 数字 | `1_000` `0x2a` `0b11` `0o7` `1.25e2` `Infinity` |
| 字符串 | `"…"` `'…'` `` `hi ${x}` `` `\n` `\t` `\x63` `\u0041` `\u{1F600}` |
| 数组 / 对象字面量 | `[1, x]` `{ a: 1, [k]: v, x }`（简写属性） |
| 成员 / 计算成员 | `obj.a` `arr[0]` `obj['a']` |
| 可选链 | `$.user?.email`、`$.items?.[0]`、`fn?.()` |
| 调用 | `fn(1, 2)` `str.trim()` |
| 算术 | `+ - * / % **`（一元 `+` `-`） |
| 位运算 | `<< >> >>> & \| ^ ~` |
| 比较 | `< <= > >= == != === !==` |
| 逻辑 | `! && \|\|` |
| 空值合并 | `??`（只跳过 `null` / `undefined`） |
| 三元 | `cond ? a : b` |
| 箭头函数 | `x => x + 1` `(a, b) => a + b` |
| 管道 | `[1,2] \|> ((xs) => xs.join("-"))(%)` |
| 逗号序列 | `(a = 1, a + 2)` |

`%}` 结束标签。`{% n % 3 %}` 和 `{%n%3%}` 都是取余；`{%n%}` 只输出 `n`。

## 字符串方法

`length`（属性）、`includes` `startsWith` `endsWith` `trim` `trimStart` `trimEnd` `indexOf` `codePointAt` `split` `slice` `padStart` `padEnd` `repeat` `replace` `replaceAll` `match`。

长度按 Unicode 标量。`split` / `replace` / `replaceAll` / `match` 可吃正则；正则替换的第二参数可以是函数。

## 数组方法

`length`、`slice` `concat` `join` `includes` `indexOf` `lastIndexOf` `map` `filter` `reduce` `some` `every` `find` `findLast` `findIndex` `findLastIndex` `toReversed` `chunk`。

回调参数是 `(item, index, array)`。`find` 找不到返回 `undefined`，`*Index` 找不到返回 `-1`。

## 对象 / 日期 / 正则 / range

| 类型 | 能力 |
|---|---|
| object | `hasOwnProperty(key)`；`object_keys` / `object_values` / `object_parse` |
| date | `date()` 现在；时间戳 + `"local"`/`"utc"`/`"+0800"`；RFC2822 / RFC3339 字符串；`.format(chrono)` `.now()` |
| regexp | `re(pattern).test(str)`；字符串 `.match` / `.split` / `.replace` |
| range | `range(start, end[, step])` 可 `for-in`，`.toArray()` |

## 全局函数

`typeof` `re` `date` `range` `object_keys` `object_values` `object_parse` `json_stringify` `default` `safe` `include`。

`typeof` 结果：`string` `number` `boolean` `array` `object` `date` `regexp` `range` `function` `null` `undefined`。

## 转义

- 静态文本永不转义。
- `{% expr %}` 跟随该模板的 `AutoEscape`（默认 `None`）。
- `AutoEscape::Html` 转 `< > & " '`。
- `{%safe(x)%}` 跳过转义。捕获的 HTML include 会标成 safe，避免二次转义。

## 扩展与并发

- 每引擎 `register_fn` / `register_method`（同名覆盖内置）。
- `#[rof::function]` / `#[rof::method(string\|array\|object\|date)]` / `#[derive(RofType)]`。
- `FuncType`：`Global` `StringProto` `ArrayProto` `ObjectProto` `DateProto`。
- clone 后再注册是写时复制。
- `Arc<Rof>` 可跨线程；见 [Web 与并发](integrations.md)。

## 质量门槛

- 行覆盖率 ≥ 90%：[覆盖率](coverage.md)、CI [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml)
- 预编译渲染对比：[基准](benchmarks.md)、[`benches/compare.rs`](../../benches/compare.rs)，整页场景在 [`benches/realistic.rs`](../../benches/realistic.rs)

相关：[目标](goals.md) · [语法](syntax.md) · [用例](examples.md)
