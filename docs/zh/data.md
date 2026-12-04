# 数据、自动转义与缓存

## 构造 `$`

三种方式构造 `RofContext`：

```rust
use rof::{rof_ctx, RofContext};
use serde::Serialize;

#[derive(Serialize)]
struct Page { title: String }

let page = Page { title: "ROF".into() };
let ctx = RofContext::from_ser(&page)?;
let ctx = RofContext::from_str("{ title: 'ROF' }", None)?;
let ctx = rof_ctx!(page);
let ctx = rof_ctx!({ title: "ROF", n: 1 + 2 });
```

`rof_ctx!` 接受字面量、数组、对象、`null` / `true` / `false`，以及实现了 `Serialize` 的标识符。

`RofContext` 可 `Clone`（根 `$` 只是 `Rc` 计数）。后续渲染若要跳过 serde：

```rust
let ctx = rof_ctx!(page);
let data = ctx.data().clone();
rof.render("page", ctx.clone(), &mut buf)?;
rof.render_value("page", data, &mut buf)?;
```

## 自动转义

静态文本永不转义。`{% expr %}` 跟随该模板的 `AutoEscape`。

默认 `AutoEscape::None`。可在引擎或单模板上打开 HTML 转义：

```rust
let mut rof = Rof::new(RofOptions {
  auto_escape: AutoEscape::Html,
  ..Default::default()
});
rof.add_template_with(
  "mail.txt",
  "Hello {%$.name%}",
  TemplateOptions::new().auto_escape(AutoEscape::None),
)?;
// 可信 HTML：{%safe($.html)%}
```

## 命名模板与文件模板

```rust
rof.add_template("home", "<h1>{%$.title%}</h1>")?;
rof.render("home", ctx, &mut buf)?;

let rof = Rof::new(RofOptions {
  template_dir: "views".into(),
  preload: false, // 默认关闭，避免扫描工作目录
  ..Default::default()
});
rof.render("home.rof", ctx, &mut buf)?; // 首次渲染时编译
rof.add_file_template("home.rof")?;
rof.clear_file_cache();
rof.preload()?;
```

相对路径相对 `template_dir`。文件模板里的 include 相对该文件所在目录。

默认开启的 `dev` 特性下，`watch` 会把匹配的文件缓存标为过期，下次渲染从磁盘重编译：

```rust
rof.watch(&WatchOptions::builder().add_exclude("*.tmp").build())?;
```

在共享 `Arc<Rof>` 之前对 `&mut self` 调用 `watch`。
