# 示例

仓库内可直接运行：

```bash
cargo run --example basic       # 命名模板、HTML 转义、include、自定义函数
cargo run --example axum        # http://127.0.0.1:3000
cargo run --example actix
cargo run --example concurrent  # 多线程共享 Arc<Rof>
```

## 命名模板 + serde 数据

```rust
use rof::{rof_ctx, AutoEscape, Rof, RofOptions};
use serde::Serialize;

#[derive(Serialize)]
struct Page<'a> {
  title: &'a str,
  items: Vec<&'a str>,
}

let mut rof = Rof::new(RofOptions {
  auto_escape: AutoEscape::Html,
  ..Default::default()
});
rof.add_template(
  "page",
  "<h1>{%$.title%}</h1><ul>{%for(item in $.items)%}<li>{%item%}</li>{%/for%}</ul>",
)?;
let mut html = Vec::new();
rof.render(
  "page",
  rof_ctx!(Page { title: "ROF", items: vec!["a", "b"] }),
  &mut html,
)?;
```

## 文件模板

```rust
use rof::{rof_ctx, Rof, RofOptions};
use std::path::PathBuf;

let rof = Rof::new(RofOptions {
  template_dir: PathBuf::from("views"),
  ..Default::default()
});
let mut buf = Vec::new();
rof.render("home.rof", rof_ctx!({ title: "Hi" }), &mut buf)?;
```

根对象字段用 `$.title`。缺失字段为 `undefined`。

## include、捕获与 `safe`

```
{%include("header", $)%}
{%card = include("card", { title: $.name })%}
<div>{%card%}</div>
<p>trusted: {%safe($.html)%}</p>
```

`h = include(...)` 会把子模板输出捕获成字符串。若子模板开启了 HTML 转义，捕获结果会标成 safe，父模板不会再转义一次。

## 不是 Jinja 过滤器

请写 `{%safe($.html)%}`、`{%$.items.join(',')%}`，不要写 `{% $.html | safe %}`。管道是 JS 风格：

```
{%[1, 2, 3] |> ((xs) => xs.join("-"))(%)%}
```

右侧的 `%` 代表管道传入的值。

## 自定义函数（闭包）

```rust
use rof::{func::FuncType, value::RofValue, Rof};

let mut rof = Rof::new(Default::default());
rof.register_fn("upper", |args, _| {
  Ok(RofValue::from(
    args.first().map(|v| v.to_string().to_uppercase()).unwrap_or_default(),
  ))
});
rof.register_method(FuncType::StringProto, "shout", |this, _, _| {
  Ok(RofValue::from(format!(
    "{}!",
    this.as_str().unwrap_or_default()
  )))
});
```

过程宏见 [custom.md](custom.md)。Web 接入见 [integrations.md](integrations.md)。

## 多线程共享

```rust
use rof::{rof_ctx, Rof};
use std::sync::Arc;
use std::thread;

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
handle.join().unwrap();
```
