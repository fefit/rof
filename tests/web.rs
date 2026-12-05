use axum::{
  body::Body,
  extract::{Path, State},
  http::{Request, StatusCode},
  response::{Html, IntoResponse},
  routing::get,
  Router,
};
use tower::ServiceExt;

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/site/engine.rs"));

async fn axum_home(State(site): State<Site>) -> Html<String> {
  Html(site.render_home())
}

async fn axum_shop(State(site): State<Site>) -> Html<String> {
  Html(site.render_shop())
}

async fn axum_article(State(site): State<Site>) -> Html<String> {
  Html(site.render_article())
}

async fn axum_product(State(site): State<Site>, Path(sku): Path<String>) -> impl IntoResponse {
  match site.render_product(&sku) {
    Some(html) => (StatusCode::OK, Html(html)).into_response(),
    None => (StatusCode::NOT_FOUND, Html(site.render_missing())).into_response(),
  }
}

fn axum_app() -> Router {
  Router::new()
    .route("/", get(axum_home))
    .route("/shop", get(axum_shop))
    .route("/shop/{sku}", get(axum_product))
    .route("/article", get(axum_article))
    .with_state(Site::load())
}

async fn get_html(app: Router, uri: &str) -> (StatusCode, String) {
  let response = app
    .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
    .await
    .unwrap();
  let status = response.status();
  let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
    .await
    .unwrap();
  (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn axum_renders_html_page() {
  let (status, html) = get_html(axum_app(), "/").await;
  assert_eq!(status, StatusCode::OK);
  assert!(html.contains("Northwind shop"), "{}", html);
  assert!(html.contains("Ada &amp; Co"), "{}", html);
  assert!(html.contains("href=\"/shop\""), "{}", html);
}

#[tokio::test]
async fn axum_renders_shop_article_and_product() {
  let (status, shop) = get_html(axum_app(), "/shop").await;
  assert_eq!(status, StatusCode::OK);
  assert!(shop.contains("Catalog &lt;beta&gt;"), "{}", shop);
  assert!(shop.contains("SKU-0007"), "{}", shop);
  assert!(shop.contains("sold out") || shop.contains("in stock"), "{}", shop);

  let (status, article) = get_html(axum_app(), "/article").await;
  assert_eq!(status, StatusCode::OK);
  assert!(article.contains("Why templates &amp; escape &lt;matter&gt;"), "{}", article);
  assert!(article.contains("Comments"), "{}", article);
  assert!(article.contains("class=\"cmt staff\""), "{}", article);

  let (status, product) = get_html(axum_app(), "/shop/SKU-0007").await;
  assert_eq!(status, StatusCode::OK);
  assert!(product.contains("Widget 7"), "{}", product);
  assert!(product.contains("← Catalog") || product.contains("&larr;"), "{}", product);

  let (status, missing) = get_html(axum_app(), "/shop/NOPE").await;
  assert_eq!(status, StatusCode::NOT_FOUND);
  assert!(missing.contains("Not found"), "{}", missing);
}

use actix_web::{http::header, test, web, App, HttpResponse};

fn html_ok(body: String) -> HttpResponse {
  HttpResponse::Ok()
    .content_type("text/html; charset=utf-8")
    .body(body)
}

async fn actix_home(site: web::Data<Site>) -> HttpResponse {
  html_ok(site.render_home())
}

async fn actix_shop(site: web::Data<Site>) -> HttpResponse {
  html_ok(site.render_shop())
}

async fn actix_article(site: web::Data<Site>) -> HttpResponse {
  html_ok(site.render_article())
}

async fn actix_product(site: web::Data<Site>, sku: web::Path<String>) -> HttpResponse {
  match site.render_product(&sku) {
    Some(html) => html_ok(html),
    None => HttpResponse::NotFound()
      .content_type("text/html; charset=utf-8")
      .body(site.render_missing()),
  }
}

#[actix_web::test]
async fn actix_renders_html_page() {
  let app = test::init_service(
    App::new()
      .app_data(web::Data::new(Site::load()))
      .route("/", web::get().to(actix_home))
      .route("/shop", web::get().to(actix_shop))
      .route("/shop/{sku}", web::get().to(actix_product))
      .route("/article", web::get().to(actix_article)),
  )
  .await;
  let req = test::TestRequest::get()
    .uri("/")
    .insert_header((header::ACCEPT, "text/html"))
    .to_request();
  let body = test::call_and_read_body(&app, req).await;
  let html = std::str::from_utf8(&body).unwrap();
  assert!(html.contains("Northwind shop"), "{}", html);
  assert!(html.contains("Ada &amp; Co"), "{}", html);
}

#[actix_web::test]
async fn actix_renders_shop_and_missing_product() {
  let app = test::init_service(
    App::new()
      .app_data(web::Data::new(Site::load()))
      .route("/shop", web::get().to(actix_shop))
      .route("/shop/{sku}", web::get().to(actix_product)),
  )
  .await;
  let req = test::TestRequest::get().uri("/shop").to_request();
  let body = test::call_and_read_body(&app, req).await;
  let html = std::str::from_utf8(&body).unwrap();
  assert!(html.contains("SKU-0010"), "{}", html);

  let req = test::TestRequest::get().uri("/shop/NOPE").to_request();
  let resp = test::call_service(&app, req).await;
  assert_eq!(resp.status(), 404);
}
