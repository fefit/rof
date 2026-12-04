# 特性一览

ROF 能做什么的短地图。细则见 [语法](syntax.md)、[函数](functions.md)、[数据](data.md)。

## 1. 类 JavaScript 表达式

```
Hello {%$.user.name%}
{%n = 0x2a%}{%n++%}{%++n%}
{%$.gone?.email ?? "n/a"%}
{%flag ? "yes" : "no"%}
{%[1,2,3] |> ((xs) => xs.map(x => x * 2).join("-"))(%)%}
```

根数据是 `$`。可选链 `?.`、空值合并 `??`、严格相等 `===` / `!==`、位运算、`**`、模板字符串、对象/数组字面量都按 JS 习惯（不支持语句块）。

`%}` 会结束标签，取余请加空格或括号：`{% n % 3 %}`，不要写 `{%n%3%}`。

## 2. 控制流

```
{%if($.n > 10)%}large{%elseif($.n > 0)%}small{%else%}empty{%/if%}
{%for(item in $.items)%}{%item%}{%/for%}
{%for((value, key, index) in $.map)%}{%index%}:{%key%}={%value%}{%/for%}
{%for(n in range(1, 5))%}{%if(n === 3)%}{%break%}{%/if%}{%n%}{%/for%}
```

对象 `for-in` 按 `BTreeMap` 键序。

## 3. include 与捕获

```
{%include("header", $)%}
{%card = include("card", { title: $.name })%}
{%include(dynName)%}
```

子模板有自己的 `$`，除非传入 `$`。捕获 include 得到字符串（子模板若开了 HTML 转义则标为 safe）。循环 include 会报错。

## 4. 自动转义

默认关闭。HTML 模板：

```rust
let mut rof = Rof::new(RofOptions {
  auto_escape: AutoEscape::Html,
  ..Default::default()
});
```

静态文本永不转义。`{%safe($.html)%}` 标记可信 HTML。单模板覆盖：`add_template_with(..., TemplateOptions::new().auto_escape(AutoEscape::None))`。

## 5. 方法与内置函数

```
{%"  Ada  ".trim()%}
{%"ab".padStart(5, ".")%}
{%[1,2,3].filter(x => x > 1).map(x => x * 10).join(",")%}
{%date("2024-01-01T00:00:00Z").format("%Y-%m")%}
{%re("a+").test("aaa")%}
{%json_stringify({ a: 1, b: [true, null] })%}
{%typeof($.items)%}
```

完整表见 [functions](functions.md)。字符串 `length` 按 Unicode 标量，不是 UTF-16。

## 6. 自定义函数

闭包挂在单个引擎上，或用 `#[rof::function]` / `#[rof::method]`，在 `Rof::new()` 时发现：

```rust
rof.register_fn("upper", |args, _| {
  Ok(RofValue::from(args.first().map(|v| v.to_string()).unwrap_or_default().to_uppercase()))
});
rof.register_method(FuncType::StringProto, "shout", |this, _, _| {
  Ok(RofValue::from(format!("{}!", this.as_str().unwrap_or_default())))
});
```

细节见 [custom](custom.md)。

## 7. 线程与 Web

`&mut self` 配置完成后共享 `Arc<Rof>`（`Send + Sync`）。每次请求自己的 `RofContext`（`!Send`）。

```bash
cargo run --example axum
cargo run --example actix
cargo run --example concurrent
```

[Integrations](integrations.md) 覆盖 Axum、Actix-web、Warp/Hyper、Rocket、Tokio 任务。

## 8. 文件、缓存、watch

```rust
let mut rof = Rof::new(RofOptions {
  template_dir: PathBuf::from("views"),
  preload: false,
  ..Default::default()
});
rof.render("home.rof", ctx, &mut buf)?;
rof.preload()?;
rof.watch(&WatchOptions::builder().add_exclude("*.tmp").build())?;
```

默认 `dev` 特性打开 `notify` 监听。文件模板首次渲染时编译，除非 `preload: true`。
