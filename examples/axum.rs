//! Share one frozen `Arc<Rof>` across Axum handlers. Each request keeps its own
//! `RofContext` / `RofValue` tree (`!Send`), so the render path needs no lock.
//!
//! Pages: `/` home, `/shop` catalog, `/shop/{sku}` product, `/article` long read.
//! Templates live in `examples/site/*.rof`.
//!
//! [docs/en/integrations.md](../docs/en/integrations.md) · [docs/zh/integrations.md](../docs/zh/integrations.md).

use axum::{
  extract::{Path, State},
  http::StatusCode,
  response::{Html, IntoResponse},
  routing::get,
  Router,
};

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/site/engine.rs"));

async fn home(State(site): State<Site>) -> Html<String> {
  Html(site.render_home())
}

async fn shop(State(site): State<Site>) -> Html<String> {
  Html(site.render_shop())
}

async fn article(State(site): State<Site>) -> Html<String> {
  Html(site.render_article())
}

async fn product(State(site): State<Site>, Path(sku): Path<String>) -> impl IntoResponse {
  match site.render_product(&sku) {
    Some(html) => (StatusCode::OK, Html(html)).into_response(),
    None => (StatusCode::NOT_FOUND, Html(site.render_missing())).into_response(),
  }
}

#[tokio::main]
async fn main() {
  let app = Router::new()
    .route("/", get(home))
    .route("/shop", get(shop))
    .route("/shop/{sku}", get(product))
    .route("/article", get(article))
    .with_state(Site::load());

  let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
    .await
    .expect("bind");
  println!("listening on http://127.0.0.1:3000");
  println!("  /          home");
  println!("  /shop      catalog (24 cards, includes)");
  println!("  /shop/SKU-0000  product");
  println!("  /article   long article + comments");
  axum::serve(listener, app).await.expect("server");
}
