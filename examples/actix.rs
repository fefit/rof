//! Share one frozen `Arc<Rof>` across Actix-web workers. Configure the engine
//! on `&mut self`, then clone `Arc<Rof>` into `web::Data`.
//!
//! [docs/en/integrations.md](../docs/en/integrations.md) · [docs/zh/integrations.md](../docs/zh/integrations.md).

use actix_web::{web, App, HttpResponse, HttpServer};
use rof::{rof_ctx, AutoEscape, Rof, RofOptions};
use std::sync::Arc;

async fn home(engine: web::Data<Arc<Rof>>) -> HttpResponse {
  let mut buf = Vec::new();
  engine
    .render(
      "home",
      rof_ctx!({
        title: "ROF + Actix",
        items: ["alpha", "beta"]
      }),
      &mut buf,
    )
    .expect("render home");
  HttpResponse::Ok()
    .content_type("text/html; charset=utf-8")
    .body(buf)
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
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
  let rof = Arc::new(rof);

  println!("listening on http://127.0.0.1:3000");
  HttpServer::new(move || {
    App::new()
      .app_data(web::Data::new(rof.clone()))
      .route("/", web::get().to(home))
  })
  .bind(("127.0.0.1", 3000))?
  .run()
  .await
}
