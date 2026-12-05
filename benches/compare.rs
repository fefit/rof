//! Runtime render comparison against common Rust template engines.
//!
//! Askama compiles templates with the crate and is a compile-time baseline.
//! The others compile at runtime, like ROF. Templates in each group produce
//! the same bytes (checked once during setup).
//!
//! Micro groups (`simple`, `escape`, `teams`, `big_table`, `include`, `compile`)
//! isolate one feature. Realistic groups mix layout includes, HTML escape,
//! nested fields, if/else, arithmetic, and method/filter calls:
//!
//! - `page` / `page_bind`: HTML layout + header/nav/footer includes + posts
//! - `article` / `article_bind`: blog article (~16 paragraphs, 48 comments,
//!   nested replies, related/sidebar/footer includes)
//! - `listing` / `listing_bind`: category page (96 product-card includes)
//! - `catalog`: listing with stock branches, tags, escaped descriptions
//! - `deep`: `user.profile.address.*` chains (no 1–2 field specialize)
//! - `expr`: `qty * price` and `qty > 1`
//! - `filters`: trim then escape (ROF method vs Jinja/Tera filter)
//!
//! ROF / Tera bind data in Criterion setup (`iter_batched`) so the timed
//! region is render, except `page_bind` which includes serde/context build.
//! MiniJinja, Handlebars and Upon serialize inside `render`.
//!
//! ```text
//! cargo bench --bench compare
//! ```
//!
//! How to read the groups: [docs/en/benchmarks.md](../docs/en/benchmarks.md)
//! · [docs/zh/benchmarks.md](../docs/zh/benchmarks.md).
//! Coverage gate: [docs/en/coverage.md](../docs/en/coverage.md).

use std::hint::black_box;

use askama::Template;
use criterion::{criterion_group, criterion_main, BatchSize, Criterion, Throughput};
use handlebars::{
  handlebars_helper, html_escape, no_escape, Context, Handlebars, Helper, HelperResult, Output,
  RenderContext,
};
use minijinja::{value::Serde as MiniSerde, AutoEscape as MiniEscape, Environment};
use rof::{rof_ctx, AutoEscape, Rof, RofOptions};
use serde::Serialize;
use tera::{Context as TeraContext, Tera};
use upon::Engine as UponEngine;

mod realistic;

const TEAM_COUNT: usize = 50;
const TABLE_ROWS: usize = 50;
const TABLE_COLS: usize = 10;
const INCLUDE_ITEMS: usize = 50;
const PAGE_NAV: usize = 8;
const PAGE_POSTS: usize = 20;
const CATALOG_ITEMS: usize = 48;
const EXPR_ITEMS: usize = 40;
const FILTER_ITEMS: usize = 40;

#[derive(Serialize, Clone)]
struct SimpleData<'a> {
  name: &'a str,
}

#[derive(Serialize, Clone)]
struct EscapeData<'a> {
  text: &'a str,
}

#[derive(Serialize, Clone)]
struct Team {
  name: String,
  score: i32,
  city: String,
}

#[derive(Serialize, Clone)]
struct TeamsData {
  year: i32,
  name: String,
  teams: Vec<Team>,
}

#[derive(Serialize, Clone)]
struct TableData {
  table: Vec<Vec<i32>>,
}

#[derive(Serialize, Clone)]
struct IncludeItem {
  name: String,
  value: i32,
}

#[derive(Serialize, Clone)]
struct IncludeData {
  title: String,
  items: Vec<IncludeItem>,
}

#[derive(Serialize, Clone)]
struct NavItem {
  href: String,
  label: String,
  active: bool,
}

#[derive(Serialize, Clone)]
struct PageUser {
  name: String,
  email: String,
  is_admin: bool,
}

#[derive(Serialize, Clone)]
struct Post {
  title: String,
  author: String,
  summary: String,
  featured: bool,
}

#[derive(Serialize, Clone)]
struct PageData {
  site: String,
  title: String,
  user: PageUser,
  nav: Vec<NavItem>,
  notices: Vec<String>,
  posts: Vec<Post>,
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
struct CatalogData {
  title: String,
  query: String,
  products: Vec<Product>,
}

#[derive(Serialize, Clone)]
struct DeepAddr {
  city: String,
  street: String,
  zip: String,
}

#[derive(Serialize, Clone)]
struct DeepProfile {
  display: String,
  bio: String,
  address: DeepAddr,
}

#[derive(Serialize, Clone)]
struct DeepUser {
  id: i32,
  profile: DeepProfile,
  plan: String,
  credits: i32,
}

#[derive(Serialize, Clone)]
struct DeepData {
  user: DeepUser,
}

#[derive(Serialize, Clone)]
struct LineItem {
  name: String,
  qty: i32,
  price: i32,
}

#[derive(Serialize, Clone)]
struct ExprData {
  items: Vec<LineItem>,
}

#[derive(Serialize, Clone)]
struct FilterItem {
  name: String,
}

#[derive(Serialize, Clone)]
struct FilterData {
  items: Vec<FilterItem>,
}

#[derive(Template)]
#[template(source = "Hello {{ name }}!", ext = "txt")]
struct AskamaSimple<'a> {
  name: &'a str,
}

#[derive(Template)]
#[template(source = "Hello {{ text }}!", ext = "html")]
struct AskamaEscape<'a> {
  text: &'a str,
}

#[derive(Template)]
#[template(
  source = "Year {{ year }} {{ name }}{% for team in teams %}<h2>{{ team.name }}</h2><p>{{ team.city }}: {{ team.score }}</p>{% endfor %}",
  ext = "txt"
)]
struct AskamaTeams<'a> {
  year: i32,
  name: &'a str,
  teams: &'a [Team],
}

#[derive(Template)]
#[template(
  source = "<table>{% for row in table %}<tr>{% for col in row %}<td>{{ col }}</td>{% endfor %}</tr>{% endfor %}</table>",
  ext = "txt"
)]
struct AskamaTable<'a> {
  table: &'a [Vec<i32>],
}

#[derive(Template)]
#[template(
  source = "<h1>{{ title }}</h1><p>{{ query }}</p>{% for p in products %}<article{% if p.featured %} class=\"feat\"{% endif %}><h2>{{ p.name }}</h2><p>{{ p.desc }}</p><span>{{ p.sku }} {{ p.price }}</span>{% if p.plenty %}plenty{% else if p.in_stock %}low{% else %}out{% endif %}{% for t in p.tags %}<i>{{ t }}</i>{% endfor %}</article>{% endfor %}",
  ext = "html"
)]
struct AskamaCatalog<'a> {
  title: &'a str,
  query: &'a str,
  products: &'a [Product],
}

#[derive(Template)]
#[template(
  source = "<p>{{ user.id }} {{ user.plan }} {{ user.credits }} {{ user.profile.display }} {{ user.profile.bio }} {{ user.profile.address.city }} {{ user.profile.address.street }} {{ user.profile.address.zip }}</p>",
  ext = "html"
)]
struct AskamaDeep<'a> {
  user: &'a DeepUser,
}

#[derive(Template)]
#[template(
  source = "{% for item in items %}{{ item.name }}:{{ item.qty * item.price }}:{% if item.qty > 1 %}multi{% else %}single{% endif %};{% endfor %}",
  ext = "txt"
)]
struct AskamaExpr<'a> {
  items: &'a [LineItem],
}

#[derive(Template)]
#[template(
  source = "{% for item in items %}[{{ item.name|trim }}]{% endfor %}",
  ext = "html"
)]
struct AskamaFilters<'a> {
  items: &'a [FilterItem],
}

fn teams_data() -> TeamsData {
  TeamsData {
    year: 2024,
    name: String::from("Premier"),
    teams: (0..TEAM_COUNT)
      .map(|i| Team {
        name: format!("Team {}", i),
        score: (i as i32) * 3,
        city: format!("City {}", i),
      })
      .collect(),
  }
}

fn table_data() -> TableData {
  TableData {
    table: (0..TABLE_ROWS)
      .map(|r| (0..TABLE_COLS).map(|c| (r * TABLE_COLS + c) as i32).collect())
      .collect(),
  }
}

fn include_data() -> IncludeData {
  IncludeData {
    title: String::from("Catalog"),
    items: (0..INCLUDE_ITEMS)
      .map(|i| IncludeItem {
        name: format!("item-{}", i),
        value: i as i32,
      })
      .collect(),
  }
}

fn page_data() -> PageData {
  PageData {
    site: String::from("Northwind & Co"),
    title: String::from("Dashboard <preview>"),
    user: PageUser {
      name: String::from("Ada & Co"),
      email: String::from("ada@example.com"),
      is_admin: true,
    },
    nav: (0..PAGE_NAV)
      .map(|i| NavItem {
        href: format!("n{}", i),
        label: format!("Nav {}", i),
        active: i == 0,
      })
      .collect(),
    notices: vec![
      String::from("Saved <ok>"),
      String::from("Quota & limits"),
      String::from("Hello world"),
    ],
    posts: (0..PAGE_POSTS)
      .map(|i| Post {
        title: format!("Post {} & notes", i),
        author: format!("User {}", i % 5),
        summary: format!("Summary <note {}> for item {}", i, i),
        featured: i % 4 == 0,
      })
      .collect(),
  }
}

fn catalog_data() -> CatalogData {
  CatalogData {
    title: String::from("Store <beta>"),
    query: String::from("red & blue"),
    products: (0..CATALOG_ITEMS)
      .map(|i| Product {
        name: format!("Widget {}", i),
        sku: format!("SKU-{:04}", i),
        desc: format!("Desc <b>{} & more", i),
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
      .collect(),
  }
}

fn deep_data() -> DeepData {
  DeepData {
    user: DeepUser {
      id: 42,
      profile: DeepProfile {
        display: String::from("Ada & Lovelace"),
        bio: String::from("Writes <code>"),
        address: DeepAddr {
          city: String::from("London"),
          street: String::from("St. James & Co"),
          zip: String::from("SW1A"),
        },
      },
      plan: String::from("pro"),
      credits: 1200,
    },
  }
}

fn expr_data() -> ExprData {
  ExprData {
    items: (0..EXPR_ITEMS)
      .map(|i| LineItem {
        name: format!("sku-{}", i),
        qty: (i % 5) as i32 + 1,
        price: 10 + i as i32,
      })
      .collect(),
  }
}

fn filter_data() -> FilterData {
  FilterData {
    items: (0..FILTER_ITEMS)
      .map(|i| FilterItem {
        name: format!("  item-{} <x>  ", i),
      })
      .collect(),
  }
}

handlebars_helper!(hbs_gt: |a: i64, b: i64| a > b);
handlebars_helper!(hbs_mul: |a: i64, b: i64| a * b);

fn hbs_trim(
  h: &Helper,
  _: &Handlebars,
  _: &Context,
  _: &mut RenderContext,
  out: &mut dyn Output,
) -> HelperResult {
  let s = h.param(0).and_then(|p| p.value().as_str()).unwrap_or("");
  out.write(&html_escape(s.trim()))?;
  Ok(())
}

/// Askama 0.16 HTML escaper emits numeric entities (`&#60;`); ROF / Mini / Tera
/// / Upon use named ones (`&lt;`). Same characters, different spelling.
fn askama_html_named(s: &str) -> String {
  s.replace("&#60;", "&lt;")
    .replace("&#62;", "&gt;")
    .replace("&#38;", "&amp;")
    .replace("&#34;", "&quot;")
}

fn assert_same(engine: &str, got: &str, expected: &str) {
  if got == expected {
    return;
  }
  let pos = got
    .bytes()
    .zip(expected.bytes())
    .position(|(a, b)| a != b)
    .unwrap_or_else(|| got.len().min(expected.len()));
  let lo = pos.saturating_sub(24);
  let hi_e = (pos + 48).min(expected.len());
  let hi_g = (pos + 48).min(got.len());
  panic!(
    "{engine} output mismatch at {pos}\nrof : {:?}\n{engine}: {:?}\nrof_len={} {engine}_len={}",
    &expected[lo..hi_e],
    &got[lo..hi_g],
    expected.len(),
    got.len()
  );
}

fn render_rof(rof: &Rof, name: &str, data: impl Serialize) -> String {
  let mut buf = Vec::new();
  rof.render(name, rof_ctx!(data), &mut buf).unwrap();
  String::from_utf8(buf).unwrap()
}

const PAGE_ROF: &str = "<!DOCTYPE html><html><head><title>{%$.title%}</title></head><body>{%include(\"header\", $)%}{%include(\"nav\", $)%}<main>{%for(n in $.notices)%}<div class=\"notice\">{%n%}</div>{%/for%}{%for(post in $.posts)%}<article{%if(post.featured)%} class=\"feat\"{%/if%}><h2>{%post.title%}</h2><p>{%post.summary%}</p><span>{%post.author%}</span></article>{%/for%}</main>{%include(\"footer\", $)%}</body></html>";
const PAGE_HEADER_ROF: &str = "<header><h1>{%$.site%}</h1><span>{%$.user.name%}</span>{%if($.user.is_admin)%}<b>admin</b>{%/if%}</header>";
const PAGE_NAV_ROF: &str = "<nav>{%for(item in $.nav)%}<a href=\"{%item.href%}\"{%if(item.active)%} class=\"on\"{%/if%}>{%item.label%}</a>{%/for%}</nav>";
const PAGE_FOOTER_ROF: &str = "<footer>(c) {%$.site%}</footer>";

const PAGE_JINJA: &str = "<!DOCTYPE html><html><head><title>{{ title }}</title></head><body>{% include \"header\" %}{% include \"nav\" %}<main>{% for n in notices %}<div class=\"notice\">{{ n }}</div>{% endfor %}{% for post in posts %}<article{% if post.featured %} class=\"feat\"{% endif %}><h2>{{ post.title }}</h2><p>{{ post.summary }}</p><span>{{ post.author }}</span></article>{% endfor %}</main>{% include \"footer\" %}</body></html>";
const PAGE_HEADER_JINJA: &str = "<header><h1>{{ site }}</h1><span>{{ user.name }}</span>{% if user.is_admin %}<b>admin</b>{% endif %}</header>";
const PAGE_NAV_JINJA: &str = "<nav>{% for item in nav %}<a href=\"{{ item.href }}\"{% if item.active %} class=\"on\"{% endif %}>{{ item.label }}</a>{% endfor %}</nav>";
const PAGE_FOOTER_JINJA: &str = "<footer>(c) {{ site }}</footer>";

const PAGE_TERA: &str = "<!DOCTYPE html><html><head><title>{{ title }}</title></head><body>{% include \"header.html\" %}{% include \"nav.html\" %}<main>{% for n in notices %}<div class=\"notice\">{{ n }}</div>{% endfor %}{% for post in posts %}<article{% if post.featured %} class=\"feat\"{% endif %}><h2>{{ post.title }}</h2><p>{{ post.summary }}</p><span>{{ post.author }}</span></article>{% endfor %}</main>{% include \"footer.html\" %}</body></html>";
const PAGE_HEADER_TERA: &str = "<header><h1>{{ site }}</h1><span>{{ user.name }}</span>{% if user.is_admin %}<b>admin</b>{% endif %}</header>";
const PAGE_NAV_TERA: &str = "<nav>{% for item in nav %}<a href=\"{{ item.href }}\"{% if item.active %} class=\"on\"{% endif %}>{{ item.label }}</a>{% endfor %}</nav>";
const PAGE_FOOTER_TERA: &str = "<footer>(c) {{ site }}</footer>";

const PAGE_HBS: &str = "<!DOCTYPE html><html><head><title>{{title}}</title></head><body>{{> header}}{{> nav}}<main>{{#each notices}}<div class=\"notice\">{{this}}</div>{{/each}}{{#each posts}}<article{{#if featured}} class=\"feat\"{{/if}}><h2>{{title}}</h2><p>{{summary}}</p><span>{{author}}</span></article>{{/each}}</main>{{> footer}}</body></html>";
const PAGE_HEADER_HBS: &str = "<header><h1>{{site}}</h1><span>{{user.name}}</span>{{#if user.is_admin}}<b>admin</b>{{/if}}</header>";
const PAGE_NAV_HBS: &str = "<nav>{{#each nav}}<a href=\"{{href}}\"{{#if active}} class=\"on\"{{/if}}>{{label}}</a>{{/each}}</nav>";
const PAGE_FOOTER_HBS: &str = "<footer>(c) {{site}}</footer>";

const CATALOG_ROF: &str = "<h1>{%$.title%}</h1><p>{%$.query%}</p>{%for(p in $.products)%}<article{%if(p.featured)%} class=\"feat\"{%/if%}><h2>{%p.name%}</h2><p>{%p.desc%}</p><span>{%p.sku%} {%p.price%}</span>{%if(p.plenty)%}plenty{%elseif(p.in_stock)%}low{%else%}out{%/if%}{%for(t in p.tags)%}<i>{%t%}</i>{%/for%}</article>{%/for%}";
const CATALOG_JINJA: &str = "<h1>{{ title }}</h1><p>{{ query }}</p>{% for p in products %}<article{% if p.featured %} class=\"feat\"{% endif %}><h2>{{ p.name }}</h2><p>{{ p.desc }}</p><span>{{ p.sku }} {{ p.price }}</span>{% if p.plenty %}plenty{% elif p.in_stock %}low{% else %}out{% endif %}{% for t in p.tags %}<i>{{ t }}</i>{% endfor %}</article>{% endfor %}";
const CATALOG_UPON: &str = "<h1>{{ title }}</h1><p>{{ query }}</p>{% for p in products %}<article{% if p.featured %} class=\"feat\"{% endif %}><h2>{{ p.name }}</h2><p>{{ p.desc }}</p><span>{{ p.sku }} {{ p.price }}</span>{% if p.plenty %}plenty{% else if p.in_stock %}low{% else %}out{% endif %}{% for t in p.tags %}<i>{{ t }}</i>{% endfor %}</article>{% endfor %}";
const CATALOG_HBS: &str = "<h1>{{title}}</h1><p>{{query}}</p>{{#each products}}<article{{#if featured}} class=\"feat\"{{/if}}><h2>{{name}}</h2><p>{{desc}}</p><span>{{sku}} {{price}}</span>{{#if plenty}}plenty{{else if in_stock}}low{{else}}out{{/if}}{{#each tags}}<i>{{this}}</i>{{/each}}</article>{{/each}}";

const DEEP_ROF: &str = "<p>{%$.user.id%} {%$.user.plan%} {%$.user.credits%} {%$.user.profile.display%} {%$.user.profile.bio%} {%$.user.profile.address.city%} {%$.user.profile.address.street%} {%$.user.profile.address.zip%}</p>";
const DEEP_JINJA: &str = "<p>{{ user.id }} {{ user.plan }} {{ user.credits }} {{ user.profile.display }} {{ user.profile.bio }} {{ user.profile.address.city }} {{ user.profile.address.street }} {{ user.profile.address.zip }}</p>";
const DEEP_HBS: &str = "<p>{{user.id}} {{user.plan}} {{user.credits}} {{user.profile.display}} {{user.profile.bio}} {{user.profile.address.city}} {{user.profile.address.street}} {{user.profile.address.zip}}</p>";

const EXPR_ROF: &str = "{%for(item in $.items)%}{%item.name%}:{%item.qty * item.price%}:{%if(item.qty > 1)%}multi{%else%}single{%/if%};{%/for%}";
const EXPR_JINJA: &str = "{% for item in items %}{{ item.name }}:{{ item.qty * item.price }}:{% if item.qty > 1 %}multi{% else %}single{% endif %};{% endfor %}";
const EXPR_HBS: &str = "{{#each items}}{{name}}:{{mul qty price}}:{{#if (gt qty 1)}}multi{{else}}single{{/if}};{{/each}}";

const FILTER_ROF: &str = "{%for(item in $.items)%}[{%item.name.trim()%}]{%/for%}";
const FILTER_JINJA: &str = "{% for item in items %}[{{ item.name | trim }}]{% endfor %}";
const FILTER_HBS: &str = "{{#each items}}[{{trim name}}]{{/each}}";

fn register_hbs_helpers(hbs: &mut Handlebars<'_>) {
  hbs.register_helper("gt", Box::new(hbs_gt));
  hbs.register_helper("mul", Box::new(hbs_mul));
  hbs.register_helper("trim", Box::new(hbs_trim));
}

fn upon_html() -> UponEngine<'static> {
  let mut engine = UponEngine::new();
  engine.set_default_formatter(&upon_escape_html);
  engine.add_function("trim", |s: &str| s.trim().to_string());
  engine
}

fn upon_escape_html(
  f: &mut upon::fmt::Formatter<'_>,
  value: &upon::Value,
) -> upon::fmt::Result {
  use std::fmt::Write;
  match value {
    upon::Value::String(s) => {
      for ch in s.chars() {
        match ch {
          '&' => f.write_str("&amp;")?,
          '<' => f.write_str("&lt;")?,
          '>' => f.write_str("&gt;")?,
          '"' => f.write_str("&quot;")?,
          '\'' => f.write_str("&#39;")?,
          c => f.write_char(c)?,
        }
      }
      Ok(())
    }
    _ => upon::fmt::default(f, value),
  }
}

fn rof_engine(escape: AutoEscape) -> Rof {
  Rof::new(RofOptions {
    auto_escape: escape,
    ..Default::default()
  })
}

fn mini_env(escape: MiniEscape) -> Environment<'static> {
  let mut env = Environment::new();
  env.set_auto_escape_callback(move |_| escape.clone());
  env
}

fn bench_simple(c: &mut Criterion) {
  let mut group = c.benchmark_group("simple");
  let data = SimpleData { name: "World" };

  let mut rof = rof_engine(AutoEscape::None);
  rof.add_template("simple", "Hello {%$.name%}!").unwrap();

  let mut mini = mini_env(MiniEscape::None);
  mini.add_template("simple", "Hello {{ name }}!").unwrap();

  let mut tera = Tera::default();
  tera.add_raw_template("simple.txt", "Hello {{ name }}!").unwrap();

  let mut hbs = Handlebars::new();
  hbs.register_escape_fn(no_escape);
  hbs
    .register_template_string("simple", "Hello {{name}}!")
    .unwrap();

  let mut upon = UponEngine::new();
  upon.add_template("simple", "Hello {{ name }}!").unwrap();

  group.bench_function("rof", |b| {
    b.iter_batched(
      || rof_ctx!(data),
      |ctx| {
        let mut buf = Vec::with_capacity(32);
        rof.render("simple", ctx, black_box(&mut buf)).unwrap();
        black_box(buf.len())
      },
      BatchSize::SmallInput,
    );
  });
  group.bench_function("minijinja", |b| {
    let tmpl = mini.get_template("simple").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(MiniSerde(&data))).unwrap()))
  });
  group.bench_function("tera", |b| {
    b.iter_batched(
      || TeraContext::from_serialize(&data).unwrap(),
      |ctx| black_box(tera.render("simple.txt", &ctx).unwrap()),
      BatchSize::SmallInput,
    )
  });
  group.bench_function("handlebars", |b| {
    b.iter(|| black_box(hbs.render("simple", black_box(&data)).unwrap()))
  });
  group.bench_function("upon", |b| {
    let tmpl = upon.get_template("simple").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(&data)).to_string().unwrap()))
  });
  group.bench_function("askama", |b| {
    b.iter(|| {
      black_box(
        AskamaSimple {
          name: black_box(data.name),
        }
        .render()
        .unwrap(),
      )
    })
  });
  group.finish();
}

fn bench_escape(c: &mut Criterion) {
  let mut group = c.benchmark_group("escape");
  let data = EscapeData {
    text: "<script>alert(\"xss\")</script> & more",
  };

  let mut rof = rof_engine(AutoEscape::Html);
  rof.add_template("escape", "Hello {%$.text%}!").unwrap();

  let mut mini = mini_env(MiniEscape::Html);
  mini.add_template("escape", "Hello {{ text }}!").unwrap();

  let mut tera = Tera::default();
  tera
    .add_raw_template("escape.html", "Hello {{ text }}!")
    .unwrap();

  let mut hbs = Handlebars::new();
  hbs
    .register_template_string("escape", "Hello {{text}}!")
    .unwrap();

  let mut upon = UponEngine::new();
  upon.set_default_formatter(&upon_escape_html);
  upon.add_template("escape", "Hello {{ text }}!").unwrap();

  group.bench_function("rof", |b| {
    b.iter_batched(
      || rof_ctx!(data),
      |ctx| {
        let mut buf = Vec::with_capacity(128);
        rof.render("escape", ctx, black_box(&mut buf)).unwrap();
        black_box(buf.len())
      },
      BatchSize::SmallInput,
    );
  });
  group.bench_function("minijinja", |b| {
    let tmpl = mini.get_template("escape").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(MiniSerde(&data))).unwrap()))
  });
  group.bench_function("tera", |b| {
    b.iter_batched(
      || TeraContext::from_serialize(&data).unwrap(),
      |ctx| black_box(tera.render("escape.html", &ctx).unwrap()),
      BatchSize::SmallInput,
    )
  });
  group.bench_function("handlebars", |b| {
    b.iter(|| black_box(hbs.render("escape", black_box(&data)).unwrap()))
  });
  group.bench_function("upon", |b| {
    let tmpl = upon.get_template("escape").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(&data)).to_string().unwrap()))
  });
  group.bench_function("askama", |b| {
    b.iter(|| {
      black_box(
        AskamaEscape {
          text: black_box(data.text),
        }
        .render()
        .unwrap(),
      )
    })
  });
  group.finish();
}

fn bench_teams(c: &mut Criterion) {
  let mut group = c.benchmark_group("teams");
  let data = teams_data();
  group.throughput(Throughput::Elements(TEAM_COUNT as u64));

  let mut rof = rof_engine(AutoEscape::None);
  rof
    .add_template(
      "teams",
      "Year {%$.year%} {%$.name%}{%for(team in $.teams)%}<h2>{%team.name%}</h2><p>{%team.city%}: {%team.score%}</p>{%/for%}",
    )
    .unwrap();

  let jinja = "Year {{ year }} {{ name }}{% for team in teams %}<h2>{{ team.name }}</h2><p>{{ team.city }}: {{ team.score }}</p>{% endfor %}";
  let mut mini = mini_env(MiniEscape::None);
  mini.add_template("teams", jinja).unwrap();

  let mut tera = Tera::default();
  tera.add_raw_template("teams.txt", jinja).unwrap();

  let mut hbs = Handlebars::new();
  hbs.register_escape_fn(no_escape);
  hbs
    .register_template_string(
      "teams",
      "Year {{year}} {{name}}{{#each teams}}<h2>{{name}}</h2><p>{{city}}: {{score}}</p>{{/each}}",
    )
    .unwrap();

  let mut upon = UponEngine::new();
  upon.add_template("teams", jinja).unwrap();

  group.bench_function("rof", |b| {
    b.iter_batched(
      || rof_ctx!(data),
      |ctx| {
        let mut buf = Vec::with_capacity(4096);
        rof.render("teams", ctx, black_box(&mut buf)).unwrap();
        black_box(buf.len())
      },
      BatchSize::SmallInput,
    );
  });
  group.bench_function("minijinja", |b| {
    let tmpl = mini.get_template("teams").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(MiniSerde(&data))).unwrap()))
  });
  group.bench_function("tera", |b| {
    b.iter_batched(
      || TeraContext::from_serialize(&data).unwrap(),
      |ctx| black_box(tera.render("teams.txt", &ctx).unwrap()),
      BatchSize::SmallInput,
    )
  });
  group.bench_function("handlebars", |b| {
    b.iter(|| black_box(hbs.render("teams", black_box(&data)).unwrap()))
  });
  group.bench_function("upon", |b| {
    let tmpl = upon.get_template("teams").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(&data)).to_string().unwrap()))
  });
  group.bench_function("askama", |b| {
    b.iter(|| {
      black_box(
        AskamaTeams {
          year: data.year,
          name: data.name.as_str(),
          teams: data.teams.as_slice(),
        }
        .render()
        .unwrap(),
      )
    })
  });
  group.finish();
}

fn bench_big_table(c: &mut Criterion) {
  let mut group = c.benchmark_group("big_table");
  let data = table_data();
  group.throughput(Throughput::Elements((TABLE_ROWS * TABLE_COLS) as u64));

  let mut rof = rof_engine(AutoEscape::None);
  rof
    .add_template(
      "table",
      "<table>{%for(row in $.table)%}<tr>{%for(col in row)%}<td>{%col%}</td>{%/for%}</tr>{%/for%}</table>",
    )
    .unwrap();

  let jinja = "<table>{% for row in table %}<tr>{% for col in row %}<td>{{ col }}</td>{% endfor %}</tr>{% endfor %}</table>";
  let mut mini = mini_env(MiniEscape::None);
  mini.add_template("table", jinja).unwrap();

  let mut tera = Tera::default();
  tera.add_raw_template("table.txt", jinja).unwrap();

  let mut hbs = Handlebars::new();
  hbs.register_escape_fn(no_escape);
  hbs
    .register_template_string(
      "table",
      "<table>{{#each table}}<tr>{{#each this}}<td>{{this}}</td>{{/each}}</tr>{{/each}}</table>",
    )
    .unwrap();

  let mut upon = UponEngine::new();
  upon.add_template("table", jinja).unwrap();

  group.bench_function("rof", |b| {
    b.iter_batched(
      || rof_ctx!(data),
      |ctx| {
        let mut buf = Vec::with_capacity(16 * 1024);
        rof.render("table", ctx, black_box(&mut buf)).unwrap();
        black_box(buf.len())
      },
      BatchSize::SmallInput,
    );
  });
  group.bench_function("minijinja", |b| {
    let tmpl = mini.get_template("table").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(MiniSerde(&data))).unwrap()))
  });
  group.bench_function("tera", |b| {
    b.iter_batched(
      || TeraContext::from_serialize(&data).unwrap(),
      |ctx| black_box(tera.render("table.txt", &ctx).unwrap()),
      BatchSize::SmallInput,
    )
  });
  group.bench_function("handlebars", |b| {
    b.iter(|| black_box(hbs.render("table", black_box(&data)).unwrap()))
  });
  group.bench_function("upon", |b| {
    let tmpl = upon.get_template("table").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(&data)).to_string().unwrap()))
  });
  group.bench_function("askama", |b| {
    b.iter(|| {
      black_box(
        AskamaTable {
          table: data.table.as_slice(),
        }
        .render()
        .unwrap(),
      )
    })
  });
  group.finish();
}

fn bench_include(c: &mut Criterion) {
  let mut group = c.benchmark_group("include");
  let data = include_data();
  group.throughput(Throughput::Elements(INCLUDE_ITEMS as u64));

  let mut rof = rof_engine(AutoEscape::None);
  rof
    .add_template("item", "{%$.name%}:{%$.value%},")
    .unwrap()
    .add_template(
      "list",
      "<h1>{%$.title%}</h1>{%for(item in $.items)%}{%include('item', item)%}{%/for%}",
    )
    .unwrap();

  let mut mini = mini_env(MiniEscape::None);
  mini.add_template("item", "{{ item.name }}:{{ item.value }},").unwrap();
  mini
    .add_template(
      "list",
      "<h1>{{ title }}</h1>{% for item in items %}{% include \"item\" %}{% endfor %}",
    )
    .unwrap();

  let mut tera = Tera::default();
  tera
    .add_raw_template("item", "{{ item.name }}:{{ item.value }},")
    .unwrap();
  tera
    .add_raw_template(
      "list.txt",
      "<h1>{{ title }}</h1>{% for item in items %}{% include \"item\" %}{% endfor %}",
    )
    .unwrap();

  let mut hbs = Handlebars::new();
  hbs.register_escape_fn(no_escape);
  hbs
    .register_template_string("item", "{{name}}:{{value}},")
    .unwrap();
  hbs
    .register_template_string("list", "<h1>{{title}}</h1>{{#each items}}{{> item}}{{/each}}")
    .unwrap();

  let mut upon = UponEngine::new();
  upon
    .add_template("item", "{{ item.name }}:{{ item.value }},")
    .unwrap();
  upon
    .add_template(
      "list",
      "<h1>{{ title }}</h1>{% for item in items %}{% include \"item\" %}{% endfor %}",
    )
    .unwrap();

  group.bench_function("rof", |b| {
    b.iter_batched(
      || rof_ctx!(data),
      |ctx| {
        let mut buf = Vec::with_capacity(2048);
        rof.render("list", ctx, black_box(&mut buf)).unwrap();
        black_box(buf.len())
      },
      BatchSize::SmallInput,
    );
  });
  group.bench_function("minijinja", |b| {
    let tmpl = mini.get_template("list").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(MiniSerde(&data))).unwrap()))
  });
  group.bench_function("tera", |b| {
    b.iter_batched(
      || TeraContext::from_serialize(&data).unwrap(),
      |ctx| black_box(tera.render("list.txt", &ctx).unwrap()),
      BatchSize::SmallInput,
    )
  });
  group.bench_function("handlebars", |b| {
    b.iter(|| black_box(hbs.render("list", black_box(&data)).unwrap()))
  });
  group.bench_function("upon", |b| {
    let tmpl = upon.get_template("list").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(&data)).to_string().unwrap()))
  });
  group.finish();
}

fn bench_compile(c: &mut Criterion) {
  let mut group = c.benchmark_group("compile");
  let src_rof =
    "<ul>{%for(item in $.items)%}<li>{%item.name%}: {%item.value%}</li>{%/for%}</ul>";
  let src_jinja =
    "<ul>{% for item in items %}<li>{{ item.name }}: {{ item.value }}</li>{% endfor %}</ul>";
  let src_hbs = "<ul>{{#each items}}<li>{{name}}: {{value}}</li>{{/each}}</ul>";

  group.bench_function("rof", |b| {
    let mut rof = rof_engine(AutoEscape::None);
    b.iter(|| {
      rof.add_template("t", black_box(src_rof)).unwrap();
    })
  });
  group.bench_function("minijinja", |b| {
    let mut env = mini_env(MiniEscape::None);
    b.iter(|| {
      env.add_template("t", black_box(src_jinja)).unwrap();
    })
  });
  group.bench_function("tera", |b| {
    let mut tera = Tera::default();
    b.iter(|| {
      tera
        .add_raw_template("t.txt", black_box(src_jinja))
        .unwrap();
    })
  });
  group.bench_function("handlebars", |b| {
    let mut hbs = Handlebars::new();
    b.iter(|| {
      hbs
        .register_template_string("t", black_box(src_hbs))
        .unwrap();
    })
  });
  group.bench_function("upon", |b| {
    b.iter(|| {
      let mut engine = UponEngine::new();
      engine.add_template("t", black_box(src_jinja)).unwrap();
    })
  });
  group.finish();
}

fn bench_page(c: &mut Criterion) {
  let mut group = c.benchmark_group("page");
  let data = page_data();
  group.throughput(Throughput::Elements(PAGE_POSTS as u64));

  let mut rof = rof_engine(AutoEscape::Html);
  rof
    .add_template("header", PAGE_HEADER_ROF)
    .unwrap()
    .add_template("nav", PAGE_NAV_ROF)
    .unwrap()
    .add_template("footer", PAGE_FOOTER_ROF)
    .unwrap()
    .add_template("page", PAGE_ROF)
    .unwrap();

  let mut mini = mini_env(MiniEscape::Html);
  mini.add_template("header", PAGE_HEADER_JINJA).unwrap();
  mini.add_template("nav", PAGE_NAV_JINJA).unwrap();
  mini.add_template("footer", PAGE_FOOTER_JINJA).unwrap();
  mini.add_template("page", PAGE_JINJA).unwrap();

  let mut tera = Tera::default();
  tera.add_raw_template("header.html", PAGE_HEADER_TERA).unwrap();
  tera.add_raw_template("nav.html", PAGE_NAV_TERA).unwrap();
  tera.add_raw_template("footer.html", PAGE_FOOTER_TERA).unwrap();
  tera.add_raw_template("page.html", PAGE_TERA).unwrap();

  let mut hbs = Handlebars::new();
  register_hbs_helpers(&mut hbs);
  hbs.register_partial("header", PAGE_HEADER_HBS).unwrap();
  hbs.register_partial("nav", PAGE_NAV_HBS).unwrap();
  hbs.register_partial("footer", PAGE_FOOTER_HBS).unwrap();
  hbs.register_template_string("page", PAGE_HBS).unwrap();

  let mut upon = upon_html();
  upon.add_template("header", PAGE_HEADER_JINJA).unwrap();
  upon.add_template("nav", PAGE_NAV_JINJA).unwrap();
  upon.add_template("footer", PAGE_FOOTER_JINJA).unwrap();
  upon.add_template("page", PAGE_JINJA).unwrap();

  let expected = render_rof(&rof, "page", &data);
  assert_same(
    "minijinja",
    &mini.get_template("page").unwrap().render(MiniSerde(&data)).unwrap(),
    &expected,
  );
  assert_same(
    "tera",
    &tera
      .render("page.html", &TeraContext::from_serialize(&data).unwrap())
      .unwrap(),
    &expected,
  );
  assert_same("handlebars", &hbs.render("page", &data).unwrap(), &expected);
  assert_same(
    "upon",
    &upon
      .get_template("page")
      .unwrap()
      .render(&data)
      .to_string()
      .unwrap(),
    &expected,
  );

  group.bench_function("rof", |b| {
    b.iter_batched(
      || rof_ctx!(data),
      |ctx| {
        let mut buf = Vec::with_capacity(8192);
        rof.render("page", ctx, black_box(&mut buf)).unwrap();
        black_box(buf.len())
      },
      BatchSize::SmallInput,
    );
  });
  group.bench_function("minijinja", |b| {
    let tmpl = mini.get_template("page").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(MiniSerde(&data))).unwrap()))
  });
  group.bench_function("tera", |b| {
    b.iter_batched(
      || TeraContext::from_serialize(&data).unwrap(),
      |ctx| black_box(tera.render("page.html", &ctx).unwrap()),
      BatchSize::SmallInput,
    )
  });
  group.bench_function("handlebars", |b| {
    b.iter(|| black_box(hbs.render("page", black_box(&data)).unwrap()))
  });
  group.bench_function("upon", |b| {
    let tmpl = upon.get_template("page").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(&data)).to_string().unwrap()))
  });
  group.finish();
}

fn bench_page_bind(c: &mut Criterion) {
  let mut group = c.benchmark_group("page_bind");
  let data = page_data();
  group.throughput(Throughput::Elements(PAGE_POSTS as u64));

  let mut rof = rof_engine(AutoEscape::Html);
  rof
    .add_template("header", PAGE_HEADER_ROF)
    .unwrap()
    .add_template("nav", PAGE_NAV_ROF)
    .unwrap()
    .add_template("footer", PAGE_FOOTER_ROF)
    .unwrap()
    .add_template("page", PAGE_ROF)
    .unwrap();

  let mut mini = mini_env(MiniEscape::Html);
  mini.add_template("header", PAGE_HEADER_JINJA).unwrap();
  mini.add_template("nav", PAGE_NAV_JINJA).unwrap();
  mini.add_template("footer", PAGE_FOOTER_JINJA).unwrap();
  mini.add_template("page", PAGE_JINJA).unwrap();

  let mut tera = Tera::default();
  tera.add_raw_template("header.html", PAGE_HEADER_TERA).unwrap();
  tera.add_raw_template("nav.html", PAGE_NAV_TERA).unwrap();
  tera.add_raw_template("footer.html", PAGE_FOOTER_TERA).unwrap();
  tera.add_raw_template("page.html", PAGE_TERA).unwrap();

  let mut hbs = Handlebars::new();
  register_hbs_helpers(&mut hbs);
  hbs.register_partial("header", PAGE_HEADER_HBS).unwrap();
  hbs.register_partial("nav", PAGE_NAV_HBS).unwrap();
  hbs.register_partial("footer", PAGE_FOOTER_HBS).unwrap();
  hbs.register_template_string("page", PAGE_HBS).unwrap();

  let mut upon = upon_html();
  upon.add_template("header", PAGE_HEADER_JINJA).unwrap();
  upon.add_template("nav", PAGE_NAV_JINJA).unwrap();
  upon.add_template("footer", PAGE_FOOTER_JINJA).unwrap();
  upon.add_template("page", PAGE_JINJA).unwrap();

  group.bench_function("rof", |b| {
    b.iter(|| {
      let ctx = rof_ctx!(data);
      let mut buf = Vec::with_capacity(8192);
      rof.render("page", ctx, black_box(&mut buf)).unwrap();
      black_box(buf.len())
    })
  });
  group.bench_function("minijinja", |b| {
    let tmpl = mini.get_template("page").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(MiniSerde(&data))).unwrap()))
  });
  group.bench_function("tera", |b| {
    b.iter(|| {
      let ctx = TeraContext::from_serialize(&data).unwrap();
      black_box(tera.render("page.html", &ctx).unwrap())
    })
  });
  group.bench_function("handlebars", |b| {
    b.iter(|| black_box(hbs.render("page", black_box(&data)).unwrap()))
  });
  group.bench_function("upon", |b| {
    let tmpl = upon.get_template("page").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(&data)).to_string().unwrap()))
  });
  group.finish();
}

fn bench_catalog(c: &mut Criterion) {
  let mut group = c.benchmark_group("catalog");
  let data = catalog_data();
  group.throughput(Throughput::Elements(CATALOG_ITEMS as u64));

  let mut rof = rof_engine(AutoEscape::Html);
  rof.add_template("catalog", CATALOG_ROF).unwrap();

  let mut mini = mini_env(MiniEscape::Html);
  mini.add_template("catalog", CATALOG_JINJA).unwrap();

  let mut tera = Tera::default();
  tera.add_raw_template("catalog.html", CATALOG_JINJA).unwrap();

  let mut hbs = Handlebars::new();
  register_hbs_helpers(&mut hbs);
  hbs.register_template_string("catalog", CATALOG_HBS).unwrap();

  let mut upon = upon_html();
  upon.add_template("catalog", CATALOG_UPON).unwrap();

  let expected = render_rof(&rof, "catalog", &data);
  assert_same(
    "minijinja",
    &mini.get_template("catalog").unwrap().render(MiniSerde(&data)).unwrap(),
    &expected,
  );
  assert_same(
    "tera",
    &tera
      .render(
        "catalog.html",
        &TeraContext::from_serialize(&data).unwrap(),
      )
      .unwrap(),
    &expected,
  );
  assert_same(
    "handlebars",
    &hbs.render("catalog", &data).unwrap(),
    &expected,
  );
  assert_same(
    "upon",
    &upon
      .get_template("catalog")
      .unwrap()
      .render(&data)
      .to_string()
      .unwrap(),
    &expected,
  );
  assert_same(
    "askama",
    &askama_html_named(
      &AskamaCatalog {
        title: data.title.as_str(),
        query: data.query.as_str(),
        products: data.products.as_slice(),
      }
      .render()
      .unwrap(),
    ),
    &expected,
  );

  group.bench_function("rof", |b| {
    b.iter_batched(
      || rof_ctx!(data),
      |ctx| {
        let mut buf = Vec::with_capacity(16 * 1024);
        rof.render("catalog", ctx, black_box(&mut buf)).unwrap();
        black_box(buf.len())
      },
      BatchSize::SmallInput,
    );
  });
  group.bench_function("minijinja", |b| {
    let tmpl = mini.get_template("catalog").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(MiniSerde(&data))).unwrap()))
  });
  group.bench_function("tera", |b| {
    b.iter_batched(
      || TeraContext::from_serialize(&data).unwrap(),
      |ctx| black_box(tera.render("catalog.html", &ctx).unwrap()),
      BatchSize::SmallInput,
    )
  });
  group.bench_function("handlebars", |b| {
    b.iter(|| black_box(hbs.render("catalog", black_box(&data)).unwrap()))
  });
  group.bench_function("upon", |b| {
    let tmpl = upon.get_template("catalog").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(&data)).to_string().unwrap()))
  });
  group.bench_function("askama", |b| {
    b.iter(|| {
      black_box(
        AskamaCatalog {
          title: data.title.as_str(),
          query: data.query.as_str(),
          products: data.products.as_slice(),
        }
        .render()
        .unwrap(),
      )
    })
  });
  group.finish();
}

fn bench_deep(c: &mut Criterion) {
  let mut group = c.benchmark_group("deep");
  let data = deep_data();

  let mut rof = rof_engine(AutoEscape::Html);
  rof.add_template("deep", DEEP_ROF).unwrap();

  let mut mini = mini_env(MiniEscape::Html);
  mini.add_template("deep", DEEP_JINJA).unwrap();

  let mut tera = Tera::default();
  tera.add_raw_template("deep.html", DEEP_JINJA).unwrap();

  let mut hbs = Handlebars::new();
  hbs.register_template_string("deep", DEEP_HBS).unwrap();

  let mut upon = upon_html();
  upon.add_template("deep", DEEP_JINJA).unwrap();

  let expected = render_rof(&rof, "deep", &data);
  assert_same(
    "minijinja",
    &mini.get_template("deep").unwrap().render(MiniSerde(&data)).unwrap(),
    &expected,
  );
  assert_same(
    "tera",
    &tera
      .render("deep.html", &TeraContext::from_serialize(&data).unwrap())
      .unwrap(),
    &expected,
  );
  assert_same("handlebars", &hbs.render("deep", &data).unwrap(), &expected);
  assert_same(
    "upon",
    &upon
      .get_template("deep")
      .unwrap()
      .render(&data)
      .to_string()
      .unwrap(),
    &expected,
  );
  assert_same(
    "askama",
    &askama_html_named(&AskamaDeep { user: &data.user }.render().unwrap()),
    &expected,
  );

  group.bench_function("rof", |b| {
    b.iter_batched(
      || rof_ctx!(data),
      |ctx| {
        let mut buf = Vec::with_capacity(256);
        rof.render("deep", ctx, black_box(&mut buf)).unwrap();
        black_box(buf.len())
      },
      BatchSize::SmallInput,
    );
  });
  group.bench_function("minijinja", |b| {
    let tmpl = mini.get_template("deep").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(MiniSerde(&data))).unwrap()))
  });
  group.bench_function("tera", |b| {
    b.iter_batched(
      || TeraContext::from_serialize(&data).unwrap(),
      |ctx| black_box(tera.render("deep.html", &ctx).unwrap()),
      BatchSize::SmallInput,
    )
  });
  group.bench_function("handlebars", |b| {
    b.iter(|| black_box(hbs.render("deep", black_box(&data)).unwrap()))
  });
  group.bench_function("upon", |b| {
    let tmpl = upon.get_template("deep").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(&data)).to_string().unwrap()))
  });
  group.bench_function("askama", |b| {
    b.iter(|| black_box(AskamaDeep { user: &data.user }.render().unwrap()))
  });
  group.finish();
}

fn bench_expr(c: &mut Criterion) {
  let mut group = c.benchmark_group("expr");
  let data = expr_data();
  group.throughput(Throughput::Elements(EXPR_ITEMS as u64));

  let mut rof = rof_engine(AutoEscape::None);
  rof.add_template("expr", EXPR_ROF).unwrap();

  let mut mini = mini_env(MiniEscape::None);
  mini.add_template("expr", EXPR_JINJA).unwrap();

  let mut tera = Tera::default();
  tera.add_raw_template("expr.txt", EXPR_JINJA).unwrap();

  let mut hbs = Handlebars::new();
  hbs.register_escape_fn(no_escape);
  register_hbs_helpers(&mut hbs);
  hbs.register_template_string("expr", EXPR_HBS).unwrap();

  // Upon has no `*` / `>` in template expressions; skip it here.

  let expected = render_rof(&rof, "expr", &data);
  assert_same(
    "minijinja",
    &mini.get_template("expr").unwrap().render(MiniSerde(&data)).unwrap(),
    &expected,
  );
  assert_same(
    "tera",
    &tera
      .render("expr.txt", &TeraContext::from_serialize(&data).unwrap())
      .unwrap(),
    &expected,
  );
  assert_same("handlebars", &hbs.render("expr", &data).unwrap(), &expected);
  assert_same(
    "askama",
    &AskamaExpr {
      items: data.items.as_slice(),
    }
    .render()
    .unwrap(),
    &expected,
  );

  group.bench_function("rof", |b| {
    b.iter_batched(
      || rof_ctx!(data),
      |ctx| {
        let mut buf = Vec::with_capacity(2048);
        rof.render("expr", ctx, black_box(&mut buf)).unwrap();
        black_box(buf.len())
      },
      BatchSize::SmallInput,
    );
  });
  group.bench_function("minijinja", |b| {
    let tmpl = mini.get_template("expr").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(MiniSerde(&data))).unwrap()))
  });
  group.bench_function("tera", |b| {
    b.iter_batched(
      || TeraContext::from_serialize(&data).unwrap(),
      |ctx| black_box(tera.render("expr.txt", &ctx).unwrap()),
      BatchSize::SmallInput,
    )
  });
  group.bench_function("handlebars", |b| {
    b.iter(|| black_box(hbs.render("expr", black_box(&data)).unwrap()))
  });
  group.bench_function("askama", |b| {
    b.iter(|| {
      black_box(
        AskamaExpr {
          items: data.items.as_slice(),
        }
        .render()
        .unwrap(),
      )
    })
  });
  group.finish();
}

fn bench_filters(c: &mut Criterion) {
  let mut group = c.benchmark_group("filters");
  let data = filter_data();
  group.throughput(Throughput::Elements(FILTER_ITEMS as u64));

  let mut rof = rof_engine(AutoEscape::Html);
  rof.add_template("filters", FILTER_ROF).unwrap();

  let mut mini = mini_env(MiniEscape::Html);
  mini.add_template("filters", FILTER_JINJA).unwrap();

  let mut tera = Tera::default();
  tera.add_raw_template("filters.html", FILTER_JINJA).unwrap();

  let mut hbs = Handlebars::new();
  register_hbs_helpers(&mut hbs);
  hbs.register_template_string("filters", FILTER_HBS).unwrap();

  let mut upon = upon_html();
  upon.add_template("filters", FILTER_JINJA).unwrap();

  let expected = render_rof(&rof, "filters", &data);
  assert_same(
    "minijinja",
    &mini.get_template("filters").unwrap().render(MiniSerde(&data)).unwrap(),
    &expected,
  );
  assert_same(
    "tera",
    &tera
      .render(
        "filters.html",
        &TeraContext::from_serialize(&data).unwrap(),
      )
      .unwrap(),
    &expected,
  );
  assert_same(
    "handlebars",
    &hbs.render("filters", &data).unwrap(),
    &expected,
  );
  assert_same(
    "upon",
    &upon
      .get_template("filters")
      .unwrap()
      .render(&data)
      .to_string()
      .unwrap(),
    &expected,
  );
  assert_same(
    "askama",
    &askama_html_named(
      &AskamaFilters {
        items: data.items.as_slice(),
      }
      .render()
      .unwrap(),
    ),
    &expected,
  );

  group.bench_function("rof", |b| {
    b.iter_batched(
      || rof_ctx!(data),
      |ctx| {
        let mut buf = Vec::with_capacity(2048);
        rof.render("filters", ctx, black_box(&mut buf)).unwrap();
        black_box(buf.len())
      },
      BatchSize::SmallInput,
    );
  });
  group.bench_function("minijinja", |b| {
    let tmpl = mini.get_template("filters").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(MiniSerde(&data))).unwrap()))
  });
  group.bench_function("tera", |b| {
    b.iter_batched(
      || TeraContext::from_serialize(&data).unwrap(),
      |ctx| black_box(tera.render("filters.html", &ctx).unwrap()),
      BatchSize::SmallInput,
    )
  });
  group.bench_function("handlebars", |b| {
    b.iter(|| black_box(hbs.render("filters", black_box(&data)).unwrap()))
  });
  group.bench_function("upon", |b| {
    let tmpl = upon.get_template("filters").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(&data)).to_string().unwrap()))
  });
  group.bench_function("askama", |b| {
    b.iter(|| {
      black_box(
        AskamaFilters {
          items: data.items.as_slice(),
        }
        .render()
        .unwrap(),
      )
    })
  });
  group.finish();
}

fn bench_compile_page(c: &mut Criterion) {
  let mut group = c.benchmark_group("compile_page");
  group.bench_function("rof", |b| {
    let mut rof = rof_engine(AutoEscape::Html);
    b.iter(|| {
      rof.add_template("t", black_box(PAGE_ROF)).unwrap();
    })
  });
  group.bench_function("minijinja", |b| {
    let mut env = mini_env(MiniEscape::Html);
    b.iter(|| {
      env.add_template("t", black_box(PAGE_JINJA)).unwrap();
    })
  });
  group.bench_function("tera", |b| {
    let mut tera = Tera::default();
    tera.add_raw_template("header.html", PAGE_HEADER_TERA).unwrap();
    tera.add_raw_template("nav.html", PAGE_NAV_TERA).unwrap();
    tera.add_raw_template("footer.html", PAGE_FOOTER_TERA).unwrap();
    b.iter(|| {
      tera
        .add_raw_template("t.html", black_box(PAGE_TERA))
        .unwrap();
    })
  });
  group.bench_function("handlebars", |b| {
    let mut hbs = Handlebars::new();
    b.iter(|| {
      hbs
        .register_template_string("t", black_box(PAGE_HBS))
        .unwrap();
    })
  });
  group.bench_function("upon", |b| {
    b.iter(|| {
      let mut engine = UponEngine::new();
      engine.add_template("t", black_box(PAGE_JINJA)).unwrap();
    })
  });
  group.finish();
}

fn bench_compile_expr(c: &mut Criterion) {
  let mut group = c.benchmark_group("compile_expr");
  group.bench_function("rof", |b| {
    let mut rof = rof_engine(AutoEscape::None);
    b.iter(|| {
      rof.add_template("t", black_box(EXPR_ROF)).unwrap();
    })
  });
  group.bench_function("minijinja", |b| {
    let mut env = mini_env(MiniEscape::None);
    b.iter(|| {
      env.add_template("t", black_box(EXPR_JINJA)).unwrap();
    })
  });
  group.bench_function("tera", |b| {
    let mut tera = Tera::default();
    b.iter(|| {
      tera
        .add_raw_template("t.txt", black_box(EXPR_JINJA))
        .unwrap();
    })
  });
  group.bench_function("handlebars", |b| {
    let mut hbs = Handlebars::new();
    register_hbs_helpers(&mut hbs);
    b.iter(|| {
      hbs
        .register_template_string("t", black_box(EXPR_HBS))
        .unwrap();
    })
  });
  group.finish();
}

criterion_group!(
  benches,
  bench_simple,
  bench_escape,
  bench_teams,
  bench_big_table,
  bench_include,
  bench_compile,
  bench_page,
  bench_page_bind,
  bench_catalog,
  bench_deep,
  bench_expr,
  bench_filters,
  bench_compile_page,
  bench_compile_expr,
  realistic::bench_article,
  realistic::bench_article_bind,
  realistic::bench_listing,
  realistic::bench_listing_bind
);
criterion_main!(benches);
