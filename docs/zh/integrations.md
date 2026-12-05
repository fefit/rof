# Web 与并发

所有框架同一模式（完整约定见 [文档首页](README.md#线程约定所有接入文档共用) 和 [目标](goals.md#3-能并发冻结-ir--请求级数据)）：

1. 主线程 `Rof::html()`（或 `Rof::new`）→ `add_template` / `register_*` / `watch`
2. `Arc<Rof>` 放进应用状态
3. **不要**把 `RofContext` 放进共享状态
4. 每个请求 `rof_ctx!(…)` 或 `RofContext::from_ser`，写入本地 `Vec<u8>`

```bash
cargo run --example basic
cargo run --example axum         # http://127.0.0.1:3000
cargo run --example actix
cargo run --example concurrent
```

Axum / Actix 示例共用 [`examples/site/`](../../examples/site/)：命名模板、嵌套 `include`、HTML 转义、24 个商品的目录、带评论的长文。

| 路径 | 页面 |
|---|---|
| `/` | 首页 + 精选卡片 |
| `/shop` | 目录网格 + 筛选 |
| `/shop/SKU-0007` | 商品详情 |
| `/article` | 文章、评论、侧栏 |

页面级模板写法见 [用例](examples.md)。

## Axum

源码 [`examples/axum.rs`](../../examples/axum.rs)：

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

`Site` 里是 `Arc<Rof>` 和演示目录。每个 handler 渲染到新的 `String`。

## Actix-web

源码 [`examples/actix.rs`](../../examples/actix.rs)：

```rust
use actix_web::{web, HttpResponse};

async fn shop(site: web::Data<Site>) -> HttpResponse {
  HttpResponse::Ok()
    .content_type("text/html; charset=utf-8")
    .body(site.render_shop())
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

`tests/web.rs` 用 Axum `oneshot` 和 Actix `init_service` 跑店面路由，不绑定端口。测试地图见 [覆盖率](coverage.md#测试地图)。

相关：[目标](goals.md#3-能并发冻结-ir--请求级数据) · [用例](examples.md) · [`examples/axum.rs`](../../examples/axum.rs) · [`examples/actix.rs`](../../examples/actix.rs) · [`examples/concurrent.rs`](../../examples/concurrent.rs)
