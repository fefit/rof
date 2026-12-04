# Web framework examples

Run:

```bash
cargo run --example basic
cargo run --example axum
cargo run --example actix
cargo run --example concurrent
```

The pattern is the same everywhere: build `Rof` on the main thread, wrap it in `Arc`, clone that handle into the app state. Do **not** put `RofContext` in shared state.

## Axum

See [`examples/axum.rs`](../../examples/axum.rs). Handler sketch:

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

See [`examples/actix.rs`](../../examples/actix.rs):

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

## Other `tower` / Hyper stacks (Warp, Hyper)

Any service that can hold `Arc<Rof>` works the same way as Axum. Render into a `Vec<u8>` (it implements `std::io::Write`) and wrap the bytes as `text/html`.

```rust
// Warp: clone Arc<Rof> into a Filter, render in the handler.
let rof = warp::any().map(move || Arc::clone(&engine));
let routes = warp::path::end().and(rof).map(|rof: Arc<Rof>| {
  let mut buf = Vec::new();
  rof.render("home", rof_ctx!({ title: "ROF" }), &mut buf).unwrap();
  warp::reply::html(String::from_utf8(buf).unwrap())
});
```

## Rocket

Store `Arc<Rof>` as Rocket managed state (`rocket::State<Arc<Rof>>`), then `render` into a `Vec<u8>` and return `content::RawHtml`.

## Threads / Tokio tasks

See [`examples/concurrent.rs`](../../examples/concurrent.rs). `Arc<Rof>` is `Send + Sync`. Spawn threads or tasks that each create a fresh `rof_ctx!(...)` and write to a local buffer.

## Tests

`tests/web.rs` uses Axum `oneshot` and Actix `init_service` so the same templates are exercised without binding a port.
