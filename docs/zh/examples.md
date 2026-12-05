# 详细用例

按**能力**拆开的对照例子：左边是模板（或 Rust），右边是输出。语法规则见 [语法](syntax.md)，方法签名见 [函数](functions.md)。

仓库里可直接跑的程序：

```bash
cargo run --example basic        # 命名模板、HTML 转义、include、自定义函数
cargo run --example main         # 渲染 examples/template/*.rof
cargo run --example axum         # http://127.0.0.1:3000  (/, /shop, /article)
cargo run --example actix
cargo run --example concurrent   # Arc<Rof> 跨线程
cargo test --test templates      # 锁定上述文件模板的输出
```

[`examples/template/`](../../examples/template/) 是文件模板总集。输出由 [`tests/templates.rs`](../../tests/templates.rs) 锁定。

| 文件 | 能力 |
|---|---|
| `literals.rof` | 字面量、进制、模板字符串、`json_stringify` |
| `operators.rof` | 算术 / 位运算 / 比较 / `??` `\|\|` 三元 / 逗号 |
| `assign.rof` | 赋值、`++` `--`、属性与下标写入 |
| `optional.rof` | 可选链与 `??` |
| `control.rof` | if/elseif/else、for-in（数组/对象/字符串/range）、break/continue、嵌套 |
| `strings.rof` / `arrays.rof` / `objects.rof` | 全部内置方法 |
| `dates.rof` / `regex.rof` | `date` `re` `range` |
| `typeof_pipe.rof` | `typeof`、管道、箭头函数 |
| `includes.rof` | 传 `$`、捕获、动态名、隔离 |
| `escape.rof` / `page.rof` | HTML 转义、`safe`、整页组合 |
| `comment.rof` `raw.rof` `constants.rof` `serialize.rof` | 注释、raw、定界符常量、serde 结构体 |

下面片段等价于：

```rust
let rof = Rof::new(Default::default());
let mut buf = Vec::new();
rof.render_code(TEMPLATE, rof_ctx!(DATA), &mut buf)?;
```

---

## 1. 三种渲染入口

```rust
let mut rof = Rof::new(Default::default());
rof.add_template("hello", "Hi {%$.name%}")?;
rof.render("hello", rof_ctx!({ name: "Ada" }), &mut buf)?;
rof.render_code("Hi {%$.name%}", rof_ctx!({ name: "Ada" }), &mut buf)?;
// 文件：RofOptions { template_dir: "views".into(), .. }
// rof.render("hello.rof", ctx, &mut buf)?;
```

输出：`Hi Ada`

复用已序列化的树：

```rust
let ctx = rof_ctx!({ name: "Ada" });
let data = ctx.data().clone();
rof.render_value("hello", data, &mut buf)?;
```

---

## 2. 字面量与 `$`

数据：`rof_ctx!({ title: "ROF", n: 2 })`

```
{%true%} {%false%} {%null%} {%undefined%}
{%0x2a%} {%0b111%} {%0o10%} {%1_000%}
{%"A\nB"%} {%`n=${$.n}`%}
{%[$.n, 3]%}
{%json_stringify({ a: 1, title: $.title, k: 9 })%}
```

输出（空白按模板保留）：

```
true false null undefined
42 7 8 1000
A
B n=2
2,3
{"a":1, "title":"ROF", "k":9}
```

直接输出对象会得到 `[object Object]`（和 JS 一样）；需要结构时用 `json_stringify`。

---

## 3. 算术、比较、逻辑、位运算

```
{%1 + 2 * 3%} | {%2 ** 3%} | {% 10 % 3 %} | {%8 >> 1%} | {%~0%}
{%1 === "1"%} | {%1 == "1"%} | {%0 ?? 5%} | {%null ?? 5%}
{%"" || "x"%} | {%0 || 5%} | {%default(null, undefined, 7)%}
```

输出：

```
7 | 8 | 1 | 4 | -1
false | true | 0 | 5
x | 5 | 7
```

`??` 只跳过 `null` / `undefined`；`||` 跳过所有假值。`default()` 与 `??` 同类，可多个候选。

---

## 4. 赋值、自增、可选链

```
{%n = 1%}{%n++%}|{%n%}|{%++n%}|{%n%}
{%obj = {x: 1}%}{%obj.x++%}|{%obj.x%}
{%$.gone?.email ?? "n/a"%}|{%$.user?.name ?? "-"%}
```

数据：`rof_ctx!({ user: { name: "Ada" } })`

输出：`1|2|3|3|1|2|n/a|Ada`

未声明的标识符（如单独写 `gone`）会运行时报错；可选链请走 `$.gone?.…`。

三元：`{%$.n > 10 ? "large" : "small"%}`

---

## 5. if / elseif / else

数据：`{ n: 100 }`

```
{%if($.n > 10)%}large{%elseif($.n > 0)%}small{%else%}empty{%/if%}
```

输出：`large`

条件可以是路径：`{%if($.user)%}…{%/if%}`。空对象 / 空数组为真，`0` / `""` / `null` / `undefined` 为假。

---

## 6. for-in：数组、对象、字符串、range

```
{%for(item in [1, 8, 3])%}{%if(item === 8)%}{%continue%}{%/if%}{%item%},{%/for%}
{%for((v, k, i) in {b: 2, a: 1})%}{%i%}:{%k%}={%v%} {%/for%}
{%for((ch, idx) in "ab")%}{%idx%}{%ch%}{%/for%}
{%for(n in range(1, 5, 2))%}{%n%}{%/for%}
```

输出：

```
1,3,
0:b=2 1:a=1
0a1b
13
```

对象按插入序（字面量里 `b` 在 `a` 前）。`range(1,5)` 不含 5。`{%break%}` 立刻离开循环。多绑定写法是 `{%for((v, k) in $)%}`，不是 `{%for(v, k in $)%}`。

---

## 7. include：隔离、传 `$`、捕获、动态名

```rust
let mut rof = Rof::new(Default::default());
rof.add_template("card", "<b>{%$.title%}</b>")?;
rof.add_template("header", "H:{%$.title%}")?;
rof.add_template(
  "page",
  r#"{%include("header", $)%}|{%c = include("card", { title: "X" })%}{%c%}"#,
)?;
rof.render("page", rof_ctx!({ title: "T" }), &mut buf)?;
```

输出：`H:T|<b>X</b>`

- `include("header", $)`：子模板看到父根（`title=T`）。
- `include("card", { title: "X" })`：子模板只有传入对象。
- 赋值捕获字符串，父模板再输出。
- 文件 include 不能逃出 `template_dir`。`{%include($.which)%}` 需要 `RofOptions { allow_dynamic_include: true, .. }`。

循环 `include("a")` → `include("a")` 会报错。

---

## 8. 字符串方法

```
{%s = "a|b|c|d|e"%}
{%s.length%}
{%s.includes("b|c")%} {%s.startsWith("a")%} {%s.endsWith("e")%}
{%s.indexOf("c")%} {%s.slice(2, -2)%}
{%s.split("|").join(",")%}
{%s.replace("|", "-")%} {%s.replaceAll("|", "-")%}
{%s.replaceAll(re("\\|"), "/")%}
{%"  z  ".trim()%} {%"ab".padStart(5, ".")%} {%"ab".repeat(2)%}
{%"你好".length%} {%"A".codePointAt(0)%}
{%"abc123".match(re("c(\\d+)"))[1]%}
```

输出要点：`length` 为 9；`slice(2, -2)` → `b|c|d`；`replace` 只换第一处 → `a-b|c|d|e`；`replaceAll` → `a-b-c-d-e`；`padStart` → `...ab`；`"你好".length` → `2`；捕获组 `123`。

---

## 9. 数组方法

```
{%a = [1, 2, 3, 5, 8, 13]%}
{%a.length%} {%a.join("-")%} {%a.includes(8)%}
{%a.concat([21]).join(",")%}
{%a.chunk(2).map(xs => xs.join(",")).join("|")%}
{%a.map((x, i) => x + i).join("|")%}
{%a.filter(x => x % 2 === 0).join("|")%}
{%a.reduce((s, x) => s + x, 0)%}
{%a.find(x => x > 4)%} {%a.findIndex(x => x > 4)%}
{%a.findLast(x => x > 4)%} {%a.every(x => x > 0)%} {%a.some(x => x > 10)%}
{%a.toReversed().join(",")%} {%a.slice(1, 4).join("|")%}
```

输出要点：

```
6  1-2-3-5-8-13  true
1,2,3,5,8,13,21
1,2|3,5|8,13
1|3|5|8|12|18
2|8
32
5  3
13  true  true
13,8,5,3,2,1  2|3|5
```

`find` 失败 → `undefined`；`findIndex` 失败 → `-1`。

---

## 10. 对象与 JSON

```
{%o = object_parse("{a:1, b:2}")%}
{%object_keys(o).join("|")%} {%object_values(o).join("|")%}
{%o.hasOwnProperty("a")%} {%o.hasOwnProperty("z")%}
{%json_stringify({ a: 1, b: undefined, c: null })%}
{%json_stringify([1, undefined, "a\"b"])%}
```

输出：

```
a|b  1|2
true false
{"a":1, "c":null}
[1, null, "a\"b"]
```

`object_parse(str, fallback)` 解析 ROF 数据字面量（不是 JSON，也不是 `1+1`）。解析失败时返回 fallback。

---

## 11. 日期、正则、range

```
{%date(1725467509603, "utc").format("%Y-%m-%d %H:%M:%S")%}
{%date("Thu, 05 Sep 2024 22:52:01 +0800").format("%Y-%m-%d %H:%M:%S")%}
{%re("a+").test("aaa")%} {%re("a+").test("bbb")%}
{%range(1, 4).toArray().join(",")%}
{%range(4, 1, -1).toArray().join(",")%}
```

输出：

```
2024-09-04 16:31:49
2024-09-05 22:52:01
true false
1,2,3
4,3,2
```

`date()` 无参是本地现在。时区参数：`"local"` / `"utc"` / `"+0800"`。

---

## 12. typeof 与管道

```
{%typeof(1)%} {%typeof("a")%} {%typeof([1])%} {%typeof({a:1})%}
{%typeof(date())%} {%typeof(re("x"))%} {%typeof(range(1,2))%}
{%typeof(null)%} {%typeof(undefined)%} {%typeof(x => x)%}
{%[1, 2, 3] |> ((xs) => xs.map(n => n * 2).join("-"))(%)%}
```

输出：`number string array object date regexp range null undefined function` 以及 `2-4-6`。

---

## 13. HTML 转义与 `safe`

```rust
let mut rof = Rof::html();
rof.add_template("t", "{%$.x%}|{%safe($.x)%}")?;
rof.render("t", rof_ctx!({ x: "<em>ok</em>" }), &mut buf)?;
```

输出：`&lt;em&gt;ok&lt;/em&gt;|<em>ok</em>`

静态 HTML 不会被转义。邮件 / CSV 用 `add_template_with(..., TemplateOptions::new().auto_escape(AutoEscape::None))`。

捕获 include：子模板若已按 HTML 转义渲染，捕获字符串带 safe 标记，父模板不会再转一次。

---

## 14. 自定义函数与方法

```rust
use rof::{func::FuncType, value::RofValue, Rof};

let mut rof = Rof::new(Default::default());
rof.register_fn("upper", |args, _| {
  Ok(RofValue::from(
    args.first().map(|v| v.to_string().to_uppercase()).unwrap_or_default(),
  ))
});
rof.register_method(FuncType::StringProto, "shout", |this, _, _| {
  Ok(RofValue::from(format!("{}!", this.as_str().unwrap_or_default())))
});
```

```
{%upper("ada")%} {%"ok".shout()%}
```

输出：`ADA ok!`

过程宏（`Rof::new` 时发现）：

```rust
#[rof::function]
fn concat_all(args: &[RofValue]) -> String {
  args.iter().map(|v| v.to_string()).collect()
}

#[rof::method(array, name = "sum")]
fn sum(this: Vec<i64>) -> i64 {
  this.iter().sum()
}
```

同名自定义函数优先于内置。细节：[自定义](custom.md)。

---

## 15. 自定义定界符、raw、注释

```rust
let rof = Rof::new(RofOptions {
  left_delimiter: "{{".into(),
  right_delimiter: "}}".into(),
  ..Default::default()
});
rof.render_code("{{$.n}} {{/* skip */}} {{{{raw}}}}{{ 1 }}{{{{/raw}}}}", ctx, &mut buf)?;
```

默认定界符下：

```
{%* 整段丢掉 *%}{%raw%}{% 1+2 %}{%/raw%}
```

输出：`{% 1+2 %}`

---

## 16. 文件、preload、watch

```rust
let mut rof = Rof::new(RofOptions {
  template_dir: PathBuf::from("views"),
  preload: false,
  ..Default::default()
});
rof.preload()?; // 可选：启动时编完
rof.watch(&WatchOptions::builder().add_exclude("*.tmp").build())?;
let rof = Arc::new(rof);
rof.render("home.rof", rof_ctx!({ title: "Hi" }), &mut buf)?;
```

相对路径相对 `template_dir`。改文件后，下一次 `render` 重编译该路径。

---

## 17. 多线程 / Web

```rust
let mut rof = Rof::new(Default::default());
rof.add_template("hello", "hi {%$.name%}")?;
let rof = Arc::new(rof);
let handle = thread::spawn({
  let rof = Arc::clone(&rof);
  move || {
    let mut buf = Vec::new();
    rof.render("hello", rof_ctx!({ name: "Ada" }), &mut buf).unwrap();
    buf
  }
});
```

Axum / Actix 把 `Arc<Rof>` 放进 State，**不要**放 `RofContext`。示例是一个小店面（`/`、`/shop`、`/shop/{sku}`、`/article`），模板在 [`examples/site/`](../../examples/site/)。完整 handler：[集成](integrations.md)。

---

## 18. 典型页面（把能力串起来）

```
<!doctype html>
{%include("header", $)%}
<h1>{%$.title%}</h1>
<ul>
{%for((item, _, i) in $.items)%}
  {%if(item.ok)%}
    <li>{%i%}. {%item.name.trim()%} — {%item.tags.join(", ")%}</li>
  {%/if%}
{%/for%}
</ul>
<p>{%$.gone?.email ?? "no email"%}</p>
<p>{%date($.ts, "utc").format("%Y-%m")%}</p>
<footer>{%safe($.footer)%}</footer>
```

数据：`{ title, items: [{ name, ok, tags }], ts, footer }`。引擎 `AutoEscape::Html`：`item.name` 转义，`footer` 因 `safe` 原样输出。

相关：[特性](features.md) · [语法](syntax.md) · [函数](functions.md) · [数据](data.md) · [自定义](custom.md) · [Web](integrations.md) · [覆盖率](coverage.md) · [基准](benchmarks.md)（`article` / `listing` / `page` / `filters` / `include` 组）
