// Shared demo catalog / article data and templates for the Axum and Actix examples.

use rof::{Rof, RofContext};
use serde::Serialize;
use std::sync::Arc;

const PRODUCT_COUNT: usize = 24;
const COMMENT_COUNT: usize = 16;
const PARAGRAPH_COUNT: usize = 8;

#[derive(Serialize, Clone)]
struct User {
  name: String,
  email: String,
  is_admin: bool,
}

#[derive(Serialize, Clone)]
struct NavChild {
  href: String,
  label: String,
}

#[derive(Serialize, Clone)]
struct NavNode {
  href: String,
  label: String,
  active: bool,
  children: Vec<NavChild>,
}

#[derive(Serialize, Clone)]
struct FooterCol {
  heading: String,
  links: Vec<NavChild>,
}

#[derive(Serialize, Clone)]
struct PageLink {
  n: i32,
  current: bool,
}

#[derive(Serialize, Clone)]
struct Product {
  name: String,
  sku: String,
  desc: String,
  price: i32,
  stock: i32,
  plenty: bool,
  in_stock: bool,
  featured: bool,
  tags: Vec<String>,
}

#[derive(Serialize, Clone)]
struct FilterChip {
  label: String,
  on: bool,
}

#[derive(Serialize, Clone)]
struct Reply {
  author: String,
  body: String,
}

#[derive(Serialize, Clone)]
struct Comment {
  author: String,
  body: String,
  staff: bool,
  replies: Vec<Reply>,
}

#[derive(Serialize, Clone)]
struct RelatedItem {
  href: String,
  title: String,
  summary: String,
}

#[derive(Serialize, Clone)]
struct Author {
  name: String,
}

#[derive(Serialize, Clone)]
struct HomeData {
  site: String,
  title: String,
  query: String,
  user: User,
  nav: Vec<NavNode>,
  columns: Vec<FooterCol>,
  blurb: String,
  article_title: String,
  featured: Vec<Product>,
}

#[derive(Serialize, Clone)]
struct ListingData {
  site: String,
  title: String,
  query: String,
  user: User,
  nav: Vec<NavNode>,
  columns: Vec<FooterCol>,
  filters: Vec<FilterChip>,
  products: Vec<Product>,
  pages: Vec<PageLink>,
}

#[derive(Serialize, Clone)]
struct ArticleData {
  site: String,
  title: String,
  description: String,
  category: String,
  date: String,
  query: String,
  user: User,
  author: Author,
  nav: Vec<NavNode>,
  columns: Vec<FooterCol>,
  crumbs: Vec<String>,
  paragraphs: Vec<String>,
  tags: Vec<String>,
  comments: Vec<Comment>,
  related: Vec<RelatedItem>,
  popular: Vec<RelatedItem>,
  cloud: Vec<String>,
  links: Vec<NavChild>,
  pages: Vec<PageLink>,
}

#[derive(Serialize, Clone)]
struct ProductPage {
  site: String,
  title: String,
  query: String,
  user: User,
  nav: Vec<NavNode>,
  columns: Vec<FooterCol>,
  product: Product,
}

#[derive(Serialize, Clone)]
struct MissingPage {
  site: String,
  title: String,
  query: String,
  user: User,
  nav: Vec<NavNode>,
  columns: Vec<FooterCol>,
}

#[derive(Clone)]
struct Site {
  rof: Arc<Rof>,
  home: Arc<HomeData>,
  listing: Arc<ListingData>,
  article: Arc<ArticleData>,
  missing: Arc<MissingPage>,
}

impl Site {
  fn load() -> Self {
    let mut rof = Rof::html();
    rof
      .add_template("head", tmpl("head.rof"))
      .unwrap()
      .add_template("header", tmpl("header.rof"))
      .unwrap()
      .add_template("nav", tmpl("nav.rof"))
      .unwrap()
      .add_template("footer", tmpl("footer.rof"))
      .unwrap()
      .add_template("sidebar", tmpl("sidebar.rof"))
      .unwrap()
      .add_template("comment", tmpl("comment.rof"))
      .unwrap()
      .add_template("card", tmpl("card.rof"))
      .unwrap()
      .add_template("home", tmpl("home.rof"))
      .unwrap()
      .add_template("listing", tmpl("listing.rof"))
      .unwrap()
      .add_template("article", tmpl("article.rof"))
      .unwrap()
      .add_template("product", tmpl("product.rof"))
      .unwrap()
      .add_template("missing", tmpl("missing.rof"))
      .unwrap();

    let listing = listing_data();
    let article = article_data();
    let home = HomeData {
      site: listing.site.clone(),
      title: String::from("Northwind shop"),
      query: listing.query.clone(),
      user: listing.user.clone(),
      nav: nav("home"),
      columns: listing.columns.clone(),
      blurb: String::from(
        "A sample storefront: nested includes, HTML escape, stock branches, and a long article with comments.",
      ),
      article_title: article.title.clone(),
      featured: listing.products.iter().filter(|p| p.featured).cloned().collect(),
    };
    let missing = MissingPage {
      site: listing.site.clone(),
      title: String::from("Not found"),
      query: listing.query.clone(),
      user: listing.user.clone(),
      nav: nav("shop"),
      columns: listing.columns.clone(),
    };
    Site {
      rof: Arc::new(rof),
      home: Arc::new(home),
      listing: Arc::new(listing),
      article: Arc::new(article),
      missing: Arc::new(missing),
    }
  }

  fn render_home(&self) -> String {
    render_named(&self.rof, "home", self.home.as_ref())
  }

  fn render_shop(&self) -> String {
    render_named(&self.rof, "listing", self.listing.as_ref())
  }

  fn render_article(&self) -> String {
    render_named(&self.rof, "article", self.article.as_ref())
  }

  fn render_product(&self, sku: &str) -> Option<String> {
    let product = self
      .listing
      .products
      .iter()
      .find(|p| p.sku == sku)
      .cloned()?;
    let page = ProductPage {
      site: self.listing.site.clone(),
      title: product.name.clone(),
      query: self.listing.query.clone(),
      user: self.listing.user.clone(),
      nav: nav("shop"),
      columns: self.listing.columns.clone(),
      product,
    };
    Some(render_named(&self.rof, "product", &page))
  }

  fn render_missing(&self) -> String {
    render_named(&self.rof, "missing", self.missing.as_ref())
  }
}

fn tmpl(name: &str) -> &'static str {
  match name {
    "head.rof" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/site/head.rof")),
    "header.rof" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/site/header.rof")),
    "nav.rof" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/site/nav.rof")),
    "footer.rof" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/site/footer.rof")),
    "sidebar.rof" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/site/sidebar.rof")),
    "comment.rof" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/site/comment.rof")),
    "card.rof" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/site/card.rof")),
    "home.rof" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/site/home.rof")),
    "listing.rof" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/site/listing.rof")),
    "article.rof" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/site/article.rof")),
    "product.rof" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/site/product.rof")),
    "missing.rof" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/site/missing.rof")),
    _ => panic!("unknown demo template {}", name),
  }
}

fn render_named<T: Serialize>(rof: &Rof, name: &str, data: &T) -> String {
  let mut buf = Vec::new();
  rof
    .render(name, RofContext::from_ser(data).expect("bind demo data"), &mut buf)
    .expect("render demo page");
  String::from_utf8(buf).expect("utf-8 template output")
}

fn user() -> User {
  User {
    name: String::from("Ada & Co"),
    email: String::from("ada@example.com"),
    is_admin: true,
  }
}

fn nav(active: &str) -> Vec<NavNode> {
  [
    ("home", "/", "Home"),
    ("shop", "/shop", "Shop"),
    ("article", "/article", "Journal"),
  ]
  .iter()
  .map(|(id, href, label)| NavNode {
    href: String::from(*href),
    label: String::from(*label),
    active: *id == active,
    children: (0..3)
      .map(|j| NavChild {
        href: String::from(*href),
        label: format!("{} {} & more", label, j),
      })
      .collect(),
  })
  .collect()
}

fn columns() -> Vec<FooterCol> {
  (0..4)
    .map(|i| FooterCol {
      heading: format!("Col {} & legal", i),
      links: (0..4)
        .map(|j| NavChild {
          href: String::from("/article"),
          label: format!("Link {}-{} <n>", i, j),
        })
        .collect(),
    })
    .collect()
}

fn pages(current: i32) -> Vec<PageLink> {
  (1..=6)
    .map(|n| PageLink {
      n,
      current: n == current,
    })
    .collect()
}

fn products() -> Vec<Product> {
  (0..PRODUCT_COUNT)
    .map(|i| Product {
      name: format!("Widget {}", i),
      sku: format!("SKU-{:04}", i),
      desc: format!("Desc <b> of this product & more for shoppers. ({})", i),
      price: 199 + (i as i32) * 3,
      stock: match i % 5 {
        0 => 0,
        1 => 4,
        _ => 20 + i as i32,
      },
      plenty: i % 5 != 0 && i % 5 != 1,
      in_stock: i % 5 != 0,
      featured: i % 7 == 0,
      tags: vec![
        format!("tag-{}", i % 3),
        String::from("sale"),
        format!("c{}", i % 4),
      ],
    })
    .collect()
}

fn listing_data() -> ListingData {
  ListingData {
    site: String::from("Northwind & Co"),
    title: String::from("Catalog <beta>"),
    query: String::from("red & blue"),
    user: user(),
    nav: nav("shop"),
    columns: columns(),
    filters: (0..8)
      .map(|i| FilterChip {
        label: format!("Filter {} & size", i),
        on: i == 1,
      })
      .collect(),
    products: products(),
    pages: pages(2),
  }
}

fn related_item(prefix: &str, i: usize) -> RelatedItem {
  RelatedItem {
    href: String::from("/article"),
    title: format!("{} {} & notes", prefix, i),
    summary: format!("Summary <note {}> for {} {}", i, prefix, i),
  }
}

fn article_data() -> ArticleData {
  let chunk = "This section covers apples & oranges <more> for readers of the long-form story. ";
  ArticleData {
    site: String::from("Northwind & Co"),
    title: String::from("Why templates & escape <matter>"),
    description: String::from("A long read about apples & oranges <draft>"),
    category: String::from("Engineering & tooling"),
    date: String::from("2026-12-05"),
    query: String::from("red & blue"),
    user: user(),
    author: Author {
      name: String::from("Ada & Lovelace"),
    },
    nav: nav("article"),
    columns: columns(),
    crumbs: vec![
      String::from("Home"),
      String::from("Blog & News"),
      String::from("Rust <notes>"),
      String::from("This post"),
    ],
    paragraphs: (0..PARAGRAPH_COUNT)
      .map(|i| format!("{}{}", chunk.repeat(3), i))
      .collect(),
    tags: (0..8).map(|i| format!("tag-{} & x", i)).collect(),
    comments: (0..COMMENT_COUNT)
      .map(|i| Comment {
        author: format!("User {} & Co", i % 9),
        body: format!("Comment {} says hello & thanks <ok> on this thread.", i),
        staff: i % 7 == 0,
        replies: if i % 3 == 0 {
          (0..2)
            .map(|j| Reply {
              author: format!("Reply {}-{}", i, j),
              body: format!("Nested {}-{} with apples & oranges <ok>.", i, j),
            })
            .collect()
        } else {
          Vec::new()
        },
      })
      .collect(),
    related: (0..6).map(|i| related_item("rel", i)).collect(),
    popular: (0..8).map(|i| related_item("pop", i)).collect(),
    cloud: (0..8).map(|i| format!("cloud-{} <t>", i)).collect(),
    links: (0..6)
      .map(|i| NavChild {
        href: String::from("/shop"),
        label: format!("Widget {} & more", i),
      })
      .collect(),
    pages: pages(3),
  }
}
