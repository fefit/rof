# Web and concurrency

Same pattern on every stack (full contract: [docs home](README.md#threading-contract-shared-by-every-integration) and [Goals](goals.md#3-concurrent-frozen-ir--per-request-data)):

1. On the main thread: `Rof::html()` (or `Rof::new`) → `add_template` / `register_*` / `watch`
2. Put `Arc<Rof>` in app state
3. Do **not** put `RofContext` in shared state
4. Each request builds `rof_ctx!(…)` or `RofContext::from_ser` and writes a local `Vec<u8>`

```bash
cargo run --example basic
cargo run --example axum         # http://127.0.0.1:3000
cargo run --example actix
cargo run --example concurrent
```

The Axum / Actix examples share [`examples/site/`](../../examples/site/): named templates, nested `include`, HTML escape, a 24-product catalog, and a long article with comments.

| Path | Page |
|---|---|
| `/` | Home + featured cards |
| `/shop` | Catalog grid + filters |
| `/shop/SKU-0007` | Product detail |
| `/article` | Article, comments, sidebar |

Page-level template text: [Examples](examples.md).

## Axum

Source: [`examples/axum.rs`](../../examples/axum.rs).

```rust
use axum::{extract::State, response::Html, routing::get, Router};

async fn shop(State(site): State<Site>) -> Html<String> {
  Html(site.render_shop())
}

Router::new()
  .route("/", get(home))
  .route("/shop", get(shop))
  .route("/shop/{sku}", get(product))
  .route("/article", get(article))
  .with_state(Site::load());
```

`Site` holds `Arc<Rof>` plus the demo catalog. Each handler renders into a fresh `String`.

## Actix-web

Source: [`examples/actix.rs`](../../examples/actix.rs).

```rust
use actix_web::{web, HttpResponse};

async fn shop(site: web::Data<Site>) -> HttpResponse {
  HttpResponse::Ok()
    .content_type("text/html; charset=utf-8")
    .body(site.render_shop())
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

`tests/web.rs` drives Axum `oneshot` and Actix `init_service` on the storefront routes without binding a port. Test map: [Coverage](coverage.md#test-map).

See also: [Goals](goals.md#3-concurrent-frozen-ir--per-request-data) · [Examples](examples.md) · [`examples/axum.rs`](../../examples/axum.rs) · [`examples/actix.rs`](../../examples/actix.rs) · [`examples/concurrent.rs`](../../examples/concurrent.rs)
