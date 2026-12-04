# Web 框架示例

运行：

```bash
cargo run --example basic
cargo run --example axum
cargo run --example actix
cargo run --example concurrent
```

所有框架同一模式：在主线程构造 `Rof`，包进 `Arc`，再把这个句柄放进应用状态。**不要**把 `RofContext` 放进共享状态。

## Axum

见 [`examples/axum.rs`](../../examples/axum.rs)：

```rust
use axum::{extract::State, response::Html, routing::get, Router};
use rof::{rof_ctx, AutoEscape, Rof, RofOptions};
use std::sync::Arc;

#[derive(Clone)]
struct AppState { rof: Arc<Rof> }

async fn home(State(state): State<AppState>) -> Html<String> {
  let mut buf = Vec::new();
  state.rof.render("home", rof_ctx!({ title: "ROF" }), &mut buf).unwrap();
  Html(String::from_utf8(buf).unwrap())
}
```

## Actix-web

见 [`examples/actix.rs`](../../examples/actix.rs)：

```rust
use actix_web::{web, HttpResponse};
use rof::{rof_ctx, Rof};
use std::sync::Arc;

async fn home(engine: web::Data<Arc<Rof>>) -> HttpResponse {
  let mut buf = Vec::new();
  engine.render("home", rof_ctx!({ title: "ROF" }), &mut buf).unwrap();
  HttpResponse::Ok().content_type("text/html; charset=utf-8").body(buf)
}
```

## 其它 tower / Hyper 栈（Warp、Hyper）

能持有 `Arc<Rof>` 的服务与 Axum 相同：写入 `Vec<u8>`（实现了 `std::io::Write`），再作为 `text/html` 返回。

```rust
let rof = warp::any().map(move || Arc::clone(&engine));
let routes = warp::path::end().and(rof).map(|rof: Arc<Rof>| {
  let mut buf = Vec::new();
  rof.render("home", rof_ctx!({ title: "ROF" }), &mut buf).unwrap();
  warp::reply::html(String::from_utf8(buf).unwrap())
});
```

## Rocket

把 `Arc<Rof>` 放进 Rocket managed state（`rocket::State<Arc<Rof>>`），渲染到 `Vec<u8>` 后返回 `content::RawHtml`。

## 线程 / Tokio 任务

见 [`examples/concurrent.rs`](../../examples/concurrent.rs)。`Arc<Rof>` 是 `Send + Sync`。每个线程或任务自己建 `rof_ctx!(...)`，写到本地 buffer。

## 测试

`tests/web.rs` 用 Axum `oneshot` 和 Actix `init_service` 跑同一套模板，不绑定端口。
