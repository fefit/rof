//! Share one frozen `Arc<Rof>` across Actix-web workers. Configure the engine
//! on `&mut self`, then clone the demo `Site` into `web::Data`.
//!
//! Pages: `/` home, `/shop` catalog, `/shop/{sku}` product, `/article` long read.
//! Templates live in `examples/site/*.rof`.
//!
//! [docs/en/integrations.md](../docs/en/integrations.md) · [docs/zh/integrations.md](../docs/zh/integrations.md).

use actix_web::{web, App, HttpResponse, HttpServer};

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/site/engine.rs"));

fn html_ok(body: String) -> HttpResponse {
  HttpResponse::Ok()
    .content_type("text/html; charset=utf-8")
    .body(body)
}

async fn home(site: web::Data<Site>) -> HttpResponse {
  html_ok(site.render_home())
}

async fn shop(site: web::Data<Site>) -> HttpResponse {
  html_ok(site.render_shop())
}

async fn article(site: web::Data<Site>) -> HttpResponse {
  html_ok(site.render_article())
}

async fn product(site: web::Data<Site>, sku: web::Path<String>) -> HttpResponse {
  match site.render_product(&sku) {
    Some(html) => html_ok(html),
    None => HttpResponse::NotFound()
      .content_type("text/html; charset=utf-8")
      .body(site.render_missing()),
  }
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
  let site = Site::load();
  println!("listening on http://127.0.0.1:3000");
  println!("  /          home");
  println!("  /shop      catalog (24 cards, includes)");
  println!("  /shop/SKU-0000  product");
  println!("  /article   long article + comments");
  HttpServer::new(move || {
    App::new()
      .app_data(web::Data::new(site.clone()))
      .route("/", web::get().to(home))
      .route("/shop", web::get().to(shop))
      .route("/shop/{sku}", web::get().to(product))
      .route("/article", web::get().to(article))
  })
  .bind(("127.0.0.1", 3000))?
  .run()
  .await
}
