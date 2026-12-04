use axum::{
  body::Body,
  extract::State,
  http::{Request, StatusCode},
  response::Html,
  routing::get,
  Router,
};
use rof::{rof_ctx, AutoEscape, Rof, RofOptions};
use std::sync::Arc;
use tower::ServiceExt;

#[derive(Clone)]
struct AxumState {
  rof: Arc<Rof>,
}

async fn axum_home(State(state): State<AxumState>) -> Html<String> {
  let mut buf = Vec::new();
  state
    .rof
    .render("home", rof_ctx!({ title: "ROF", user: "Ada" }), &mut buf)
    .expect("render");
  Html(String::from_utf8(buf).expect("utf8"))
}

fn html_engine() -> Rof {
  let mut rof = Rof::new(RofOptions {
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  rof
    .add_template(
      "home",
      "<h1>{%$.title%}</h1><p>hello {%$.user%}</p>",
    )
    .unwrap();
  rof
}

#[tokio::test]
async fn axum_renders_html_page() {
  let app = Router::new()
    .route("/", get(axum_home))
    .with_state(AxumState {
      rof: Arc::new(html_engine()),
    });
  let response = app
    .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
    .await
    .unwrap();
  assert_eq!(response.status(), StatusCode::OK);
  let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
    .await
    .unwrap();
  let html = std::str::from_utf8(&bytes).unwrap();
  assert!(html.contains("<h1>ROF</h1>"));
  assert!(html.contains("hello Ada"));
}

use actix_web::{http::header, test, web, App, HttpResponse};

async fn actix_home(engine: web::Data<Arc<Rof>>) -> HttpResponse {
  let mut buf = Vec::new();
  engine
    .render("home", rof_ctx!({ title: "ROF", user: "Ada" }), &mut buf)
    .expect("render");
  HttpResponse::Ok()
    .content_type("text/html; charset=utf-8")
    .body(buf)
}

#[actix_web::test]
async fn actix_renders_html_page() {
  let app = test::init_service(
    App::new()
      .app_data(web::Data::new(Arc::new(html_engine())))
      .route("/", web::get().to(actix_home)),
  )
  .await;
  let req = test::TestRequest::get()
    .uri("/")
    .insert_header((header::ACCEPT, "text/html"))
    .to_request();
  let body = test::call_and_read_body(&app, req).await;
  let html = std::str::from_utf8(&body).unwrap();
  assert!(html.contains("<h1>ROF</h1>"));
  assert!(html.contains("hello Ada"));
}
