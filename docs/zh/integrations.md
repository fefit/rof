# Web 与并发

所有框架同一模式（完整约定见 [文档首页](README.md#线程约定所有接入文档共用) 和 [目标](goals.md#3-能并发冻结-ir--请求级数据)）：

1. 主线程 `Rof::new` → `add_template` / `register_*` / `watch`
2. `Arc<Rof>` 放进应用状态
3. **不要**把 `RofContext` 放进共享状态
4. 每个请求 `rof_ctx!(…)`，写入本地 `Vec<u8>`

```bash
cargo run --example basic
cargo run --example axum
cargo run --example actix
cargo run --example concurrent
```

页面级模板写法见 [用例](examples.md)。

## Axum

源码 [`examples/axum.rs`](../../examples/axum.rs)：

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

源码 [`examples/actix.rs`](../../examples/actix.rs)：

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

## 其它 tower / Hyper（Warp、Hyper）

能持有 `Arc<Rof>` 即可：渲染到 `Vec<u8>`，再当 `text/html` 返回。

```rust
let rof = warp::any().map(move || Arc::clone(&engine));
let routes = warp::path::end().and(rof).map(|rof: Arc<Rof>| {
  let mut buf = Vec::new();
  rof.render("home", rof_ctx!({ title: "ROF" }), &mut buf).unwrap();
  warp::reply::html(String::from_utf8(buf).unwrap())
});
```

## Rocket

`Arc<Rof>` 放进 managed state（`rocket::State<Arc<Rof>>`），渲染后返回 `content::RawHtml`。

## 线程 / Tokio 任务

[`examples/concurrent.rs`](../../examples/concurrent.rs)。`Arc<Rof>` 是 `Send + Sync`。每个线程或任务自己建 `rof_ctx!(...)`，写到本地 buffer。

## 测试

`tests/web.rs` 用 Axum `oneshot` 和 Actix `init_service` 跑同一套模板，不绑定端口。测试地图见 [覆盖率](coverage.md#测试地图)。

相关：[目标](goals.md#3-能并发冻结-ir--请求级数据) · [用例](examples.md) · [`examples/axum.rs`](../../examples/axum.rs) · [`examples/actix.rs`](../../examples/actix.rs) · [`examples/concurrent.rs`](../../examples/concurrent.rs)
