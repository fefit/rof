# Web and concurrency

Same pattern on every stack (full contract: [docs home](README.md#threading-contract-shared-by-every-integration) and [Goals](goals.md#3-concurrent-frozen-ir--per-request-data)):

1. On the main thread: `Rof::new` → `add_template` / `register_*` / `watch`
2. Put `Arc<Rof>` in app state
3. Do **not** put `RofContext` in shared state
4. Each request builds `rof_ctx!(…)` and writes a local `Vec<u8>`

```bash
cargo run --example basic
cargo run --example axum
cargo run --example actix
cargo run --example concurrent
```

Page-level template text: [Examples](examples.md).

## Axum

Source: [`examples/axum.rs`](../../examples/axum.rs).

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

Source: [`examples/actix.rs`](../../examples/actix.rs).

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

## Other tower / Hyper stacks (Warp, Hyper)

Anything that can hold `Arc<Rof>` works: render into `Vec<u8>` and return `text/html`.

```rust
let rof = warp::any().map(move || Arc::clone(&engine));
let routes = warp::path::end().and(rof).map(|rof: Arc<Rof>| {
  let mut buf = Vec::new();
  rof.render("home", rof_ctx!({ title: "ROF" }), &mut buf).unwrap();
  warp::reply::html(String::from_utf8(buf).unwrap())
});
```

## Rocket

Store `Arc<Rof>` as managed state (`rocket::State<Arc<Rof>>`), render into `Vec<u8>`, return `content::RawHtml`.

## Threads / Tokio tasks

See [`examples/concurrent.rs`](../../examples/concurrent.rs). `Arc<Rof>` is `Send + Sync`. Each thread or task builds its own `rof_ctx!(...)` and writes a local buffer.

## Tests

`tests/web.rs` drives Axum `oneshot` and Actix `init_service` on the same templates without binding a port. Test map: [Coverage](coverage.md#test-map).

See also: [Goals](goals.md#3-concurrent-frozen-ir--per-request-data) · [Examples](examples.md) · [`examples/axum.rs`](../../examples/axum.rs) · [`examples/actix.rs`](../../examples/actix.rs) · [`examples/concurrent.rs`](../../examples/concurrent.rs)
