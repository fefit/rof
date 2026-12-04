//! Share one frozen `Arc<Rof>` across Axum handlers. Each request keeps its own
//! `RofContext` / `RofValue` tree (`!Send`), so the render path needs no lock.
//!
//! [docs/en/integrations.md](../docs/en/integrations.md) · [docs/zh/integrations.md](../docs/zh/integrations.md).

use axum::{extract::State, response::Html, routing::get, Router};
use rof::{rof_ctx, AutoEscape, Rof, RofOptions};
use std::sync::Arc;

#[derive(Clone)]
struct AppState {
  rof: Arc<Rof>,
}

async fn home(State(state): State<AppState>) -> Html<String> {
  let mut buf = Vec::new();
  state
    .rof
    .render(
      "home",
      rof_ctx!({
        title: "ROF + Axum",
        items: ["alpha", "beta"]
      }),
      &mut buf,
    )
    .expect("render home");
  Html(String::from_utf8(buf).expect("utf-8 template output"))
}

#[tokio::main]
async fn main() {
  let mut rof = Rof::new(RofOptions {
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  rof
    .add_template(
      "home",
      "<h1>{%$.title%}</h1><ul>{%for(item in $.items)%}<li>{%item%}</li>{%/for%}</ul>",
    )
    .unwrap();

  let app = Router::new()
    .route("/", get(home))
    .with_state(AppState {
      rof: Arc::new(rof),
    });

  let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
    .await
    .expect("bind");
  println!("listening on http://127.0.0.1:3000");
  axum::serve(listener, app).await.expect("server");
}
