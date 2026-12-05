//! Realistic pages: a blog article (layout, comments, sidebar) and a category
//! listing (filters, 96 product cards). Timed like `page`: precompiled render,
//! ROF/Tera bind in setup; `*_bind` includes serde. Askama omitted (includes).

use std::hint::black_box;

use criterion::{BatchSize, Criterion, Throughput};
use handlebars::Handlebars;
use minijinja::{value::Serde as MiniSerde, AutoEscape as MiniEscape, Environment};
use rof::{AutoEscape, Rof};
use serde::Serialize;
use tera::{Context as TeraContext, Tera};
use upon::Engine as UponEngine;

use super::{
  assert_same, mini_env, register_hbs_helpers, render_rof, rof_engine, upon_html, PageUser, Product,
};

const ARTICLE_NAV: usize = 12;
const ARTICLE_NAV_CHILD: usize = 4;
const ARTICLE_PARAS: usize = 16;
const ARTICLE_COMMENTS: usize = 48;
const ARTICLE_RELATED: usize = 10;
const ARTICLE_POPULAR: usize = 12;
const ARTICLE_TAGS: usize = 24;
const ARTICLE_PAGES: usize = 8;
const FOOTER_COLS: usize = 4;
const FOOTER_LINKS: usize = 8;
const LISTING_ITEMS: usize = 96;
const LISTING_FILTERS: usize = 16;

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
struct FilterChip {
  label: String,
  on: bool,
}

#[derive(Serialize, Clone)]
struct ArticleData {
  site: String,
  title: String,
  description: String,
  category: String,
  date: String,
  query: String,
  user: PageUser,
  author: Author,
  nav: Vec<NavNode>,
  crumbs: Vec<String>,
  paragraphs: Vec<String>,
  tags: Vec<String>,
  comments: Vec<Comment>,
  related: Vec<RelatedItem>,
  popular: Vec<RelatedItem>,
  cloud: Vec<String>,
  links: Vec<NavChild>,
  pages: Vec<PageLink>,
  columns: Vec<FooterCol>,
}

#[derive(Serialize, Clone)]
struct ListingData {
  site: String,
  title: String,
  query: String,
  user: PageUser,
  nav: Vec<NavNode>,
  filters: Vec<FilterChip>,
  products: Vec<Product>,
  pages: Vec<PageLink>,
  columns: Vec<FooterCol>,
}

const HEADER_ROF: &str = "<header><a class=\"logo\">{%$.site%}</a><form><input value=\"{%$.query%}\"></form><span>{%$.user.name%}</span>{%if($.user.is_admin)%}<b>admin</b>{%/if%}</header>";
const HEADER_JINJA: &str = "<header><a class=\"logo\">{{ site }}</a><form><input value=\"{{ query }}\"></form><span>{{ user.name }}</span>{% if user.is_admin %}<b>admin</b>{% endif %}</header>";
const HEADER_HBS: &str = "<header><a class=\"logo\">{{site}}</a><form><input value=\"{{query}}\"></form><span>{{user.name}}</span>{{#if user.is_admin}}<b>admin</b>{{/if}}</header>";

const NAV_ROF: &str = "<nav>{%for(item in $.nav)%}<div class=\"item\"><a href=\"{%item.href%}\"{%if(item.active)%} class=\"on\"{%/if%}>{%item.label%}</a><ul>{%for(c in item.children)%}<li><a href=\"{%c.href%}\">{%c.label%}</a></li>{%/for%}</ul></div>{%/for%}</nav>";
const NAV_JINJA: &str = "<nav>{% for item in nav %}<div class=\"item\"><a href=\"{{ item.href }}\"{% if item.active %} class=\"on\"{% endif %}>{{ item.label }}</a><ul>{% for c in item.children %}<li><a href=\"{{ c.href }}\">{{ c.label }}</a></li>{% endfor %}</ul></div>{% endfor %}</nav>";
const NAV_HBS: &str = "<nav>{{#each nav}}<div class=\"item\"><a href=\"{{href}}\"{{#if active}} class=\"on\"{{/if}}>{{label}}</a><ul>{{#each children}}<li><a href=\"{{href}}\">{{label}}</a></li>{{/each}}</ul></div>{{/each}}</nav>";

const FOOTER_ROF: &str = "<footer><p>(c) {%$.site%}</p>{%for(col in $.columns)%}<section><h4>{%col.heading%}</h4>{%for(l in col.links)%}<a href=\"{%l.href%}\">{%l.label%}</a>{%/for%}</section>{%/for%}</footer>";
const FOOTER_JINJA: &str = "<footer><p>(c) {{ site }}</p>{% for col in columns %}<section><h4>{{ col.heading }}</h4>{% for l in col.links %}<a href=\"{{ l.href }}\">{{ l.label }}</a>{% endfor %}</section>{% endfor %}</footer>";
const FOOTER_HBS: &str = "<footer><p>(c) {{site}}</p>{{#each columns}}<section><h4>{{heading}}</h4>{{#each links}}<a href=\"{{href}}\">{{label}}</a>{{/each}}</section>{{/each}}</footer>";

const SIDEBAR_ROF: &str = "<aside>{%for(p in $.popular)%}<a href=\"{%p.href%}\">{%p.title%}</a>{%/for%}<p>{%for(t in $.cloud)%}<i>{%t%}</i>{%/for%}</p>{%for(l in $.links)%}<a href=\"{%l.href%}\">{%l.label%}</a>{%/for%}</aside>";
const SIDEBAR_JINJA: &str = "<aside>{% for p in popular %}<a href=\"{{ p.href }}\">{{ p.title }}</a>{% endfor %}<p>{% for t in cloud %}<i>{{ t }}</i>{% endfor %}</p>{% for l in links %}<a href=\"{{ l.href }}\">{{ l.label }}</a>{% endfor %}</aside>";
const SIDEBAR_HBS: &str = "<aside>{{#each popular}}<a href=\"{{href}}\">{{title}}</a>{{/each}}<p>{{#each cloud}}<i>{{this}}</i>{{/each}}</p>{{#each links}}<a href=\"{{href}}\">{{label}}</a>{{/each}}</aside>";

const COMMENT_ROF: &str = "<article class=\"cmt{%if($.staff)%} staff{%/if%}\"><b>{%$.author%}</b><p>{%$.body%}</p>{%for(reply in $.replies)%}<div class=\"reply\"><b>{%reply.author%}</b><p>{%reply.body%}</p></div>{%/for%}</article>";
const COMMENT_JINJA: &str = "<article class=\"cmt{% if comment.staff %} staff{% endif %}\"><b>{{ comment.author }}</b><p>{{ comment.body }}</p>{% for reply in comment.replies %}<div class=\"reply\"><b>{{ reply.author }}</b><p>{{ reply.body }}</p></div>{% endfor %}</article>";
const COMMENT_HBS: &str = "<article class=\"cmt{{#if staff}} staff{{/if}}\"><b>{{author}}</b><p>{{body}}</p>{{#each replies}}<div class=\"reply\"><b>{{author}}</b><p>{{body}}</p></div>{{/each}}</article>";

const CARD_ROF: &str = "<article class=\"card{%if($.featured)%} feat{%/if%}\"><h2>{%$.name%}</h2><p>{%$.desc%}</p><span>{%$.sku%} {%$.price%}</span>{%if($.plenty)%}plenty{%elseif($.in_stock)%}low{%else%}out{%/if%}{%for(t in $.tags)%}<i>{%t%}</i>{%/for%}</article>";
const CARD_JINJA: &str = "<article class=\"card{% if p.featured %} feat{% endif %}\"><h2>{{ p.name }}</h2><p>{{ p.desc }}</p><span>{{ p.sku }} {{ p.price }}</span>{% if p.plenty %}plenty{% elif p.in_stock %}low{% else %}out{% endif %}{% for t in p.tags %}<i>{{ t }}</i>{% endfor %}</article>";
const CARD_UPON: &str = "<article class=\"card{% if p.featured %} feat{% endif %}\"><h2>{{ p.name }}</h2><p>{{ p.desc }}</p><span>{{ p.sku }} {{ p.price }}</span>{% if p.plenty %}plenty{% else if p.in_stock %}low{% else %}out{% endif %}{% for t in p.tags %}<i>{{ t }}</i>{% endfor %}</article>";
const CARD_HBS: &str = "<article class=\"card{{#if featured}} feat{{/if}}\"><h2>{{name}}</h2><p>{{desc}}</p><span>{{sku}} {{price}}</span>{{#if plenty}}plenty{{else if in_stock}}low{{else}}out{{/if}}{{#each tags}}<i>{{this}}</i>{{/each}}</article>";

const ARTICLE_ROF: &str = concat!(
  "<!DOCTYPE html><html><head><meta charset=\"utf-8\">",
  "<title>{%$.title%}</title>",
  "<meta name=\"description\" content=\"{%$.description%}\">",
  "</head><body>",
  "{%include(\"header\", $)%}",
  "{%include(\"nav\", $)%}",
  "<ol class=\"bc\">{%for(b in $.crumbs)%}<li>{%b%}</li>{%/for%}</ol>",
  "<div class=\"wrap\"><article>",
  "<p class=\"meta\">{%$.category%} · {%$.author.name%} · {%$.date%}</p>",
  "<h1>{%$.title%}</h1>",
  "{%for(p in $.paragraphs)%}<p>{%p%}</p>{%/for%}",
  "<p class=\"tags\">{%for(t in $.tags)%}<i>{%t%}</i>{%/for%}</p>",
  "</article>",
  "<section class=\"comments\">{%for(comment in $.comments)%}{%include(\"comment\", comment)%}{%/for%}</section>",
  "<section class=\"related\">{%for(r in $.related)%}<a href=\"{%r.href%}\"><h3>{%r.title%}</h3><p>{%r.summary%}</p></a>{%/for%}</section>",
  "<nav class=\"pg\">{%for(p in $.pages)%}{%if(p.current)%}<b>{%p.n%}</b>{%else%}<a href=\"?p={%p.n%}\">{%p.n%}</a>{%/if%}{%/for%}</nav>",
  "{%include(\"sidebar\", $)%}",
  "</div>",
  "{%include(\"footer\", $)%}",
  "</body></html>",
);

const ARTICLE_JINJA: &str = concat!(
  "<!DOCTYPE html><html><head><meta charset=\"utf-8\">",
  "<title>{{ title }}</title>",
  "<meta name=\"description\" content=\"{{ description }}\">",
  "</head><body>",
  "{% include \"header\" %}",
  "{% include \"nav\" %}",
  "<ol class=\"bc\">{% for b in crumbs %}<li>{{ b }}</li>{% endfor %}</ol>",
  "<div class=\"wrap\"><article>",
  "<p class=\"meta\">{{ category }} · {{ author.name }} · {{ date }}</p>",
  "<h1>{{ title }}</h1>",
  "{% for p in paragraphs %}<p>{{ p }}</p>{% endfor %}",
  "<p class=\"tags\">{% for t in tags %}<i>{{ t }}</i>{% endfor %}</p>",
  "</article>",
  "<section class=\"comments\">{% for comment in comments %}{% include \"comment\" %}{% endfor %}</section>",
  "<section class=\"related\">{% for r in related %}<a href=\"{{ r.href }}\"><h3>{{ r.title }}</h3><p>{{ r.summary }}</p></a>{% endfor %}</section>",
  "<nav class=\"pg\">{% for p in pages %}{% if p.current %}<b>{{ p.n }}</b>{% else %}<a href=\"?p={{ p.n }}\">{{ p.n }}</a>{% endif %}{% endfor %}</nav>",
  "{% include \"sidebar\" %}",
  "</div>",
  "{% include \"footer\" %}",
  "</body></html>",
);

const ARTICLE_TERA: &str = concat!(
  "<!DOCTYPE html><html><head><meta charset=\"utf-8\">",
  "<title>{{ title }}</title>",
  "<meta name=\"description\" content=\"{{ description }}\">",
  "</head><body>",
  "{% include \"header.html\" %}",
  "{% include \"nav.html\" %}",
  "<ol class=\"bc\">{% for b in crumbs %}<li>{{ b }}</li>{% endfor %}</ol>",
  "<div class=\"wrap\"><article>",
  "<p class=\"meta\">{{ category }} · {{ author.name }} · {{ date }}</p>",
  "<h1>{{ title }}</h1>",
  "{% for p in paragraphs %}<p>{{ p }}</p>{% endfor %}",
  "<p class=\"tags\">{% for t in tags %}<i>{{ t }}</i>{% endfor %}</p>",
  "</article>",
  "<section class=\"comments\">{% for comment in comments %}{% include \"comment.html\" %}{% endfor %}</section>",
  "<section class=\"related\">{% for r in related %}<a href=\"{{ r.href }}\"><h3>{{ r.title }}</h3><p>{{ r.summary }}</p></a>{% endfor %}</section>",
  "<nav class=\"pg\">{% for p in pages %}{% if p.current %}<b>{{ p.n }}</b>{% else %}<a href=\"?p={{ p.n }}\">{{ p.n }}</a>{% endif %}{% endfor %}</nav>",
  "{% include \"sidebar.html\" %}",
  "</div>",
  "{% include \"footer.html\" %}",
  "</body></html>",
);

const ARTICLE_HBS: &str = concat!(
  "<!DOCTYPE html><html><head><meta charset=\"utf-8\">",
  "<title>{{title}}</title>",
  "<meta name=\"description\" content=\"{{description}}\">",
  "</head><body>",
  "{{> header}}",
  "{{> nav}}",
  "<ol class=\"bc\">{{#each crumbs}}<li>{{this}}</li>{{/each}}</ol>",
  "<div class=\"wrap\"><article>",
  "<p class=\"meta\">{{category}} · {{author.name}} · {{date}}</p>",
  "<h1>{{title}}</h1>",
  "{{#each paragraphs}}<p>{{this}}</p>{{/each}}",
  "<p class=\"tags\">{{#each tags}}<i>{{this}}</i>{{/each}}</p>",
  "</article>",
  "<section class=\"comments\">{{#each comments}}{{> comment}}{{/each}}</section>",
  "<section class=\"related\">{{#each related}}<a href=\"{{href}}\"><h3>{{title}}</h3><p>{{summary}}</p></a>{{/each}}</section>",
  "<nav class=\"pg\">{{#each pages}}{{#if current}}<b>{{n}}</b>{{else}}<a href=\"?p={{n}}\">{{n}}</a>{{/if}}{{/each}}</nav>",
  "{{> sidebar}}",
  "</div>",
  "{{> footer}}",
  "</body></html>",
);

const LISTING_ROF: &str = concat!(
  "<!DOCTYPE html><html><head><title>{%$.title%}</title></head><body>",
  "{%include(\"header\", $)%}",
  "{%include(\"nav\", $)%}",
  "<h1>{%$.title%}</h1>",
  "<ul class=\"filters\">{%for(f in $.filters)%}<li{%if(f.on)%} class=\"on\"{%/if%}>{%f.label%}</li>{%/for%}</ul>",
  "<div class=\"grid\">{%for(p in $.products)%}{%include(\"card\", p)%}{%/for%}</div>",
  "<nav class=\"pg\">{%for(p in $.pages)%}{%if(p.current)%}<b>{%p.n%}</b>{%else%}<a href=\"?p={%p.n%}\">{%p.n%}</a>{%/if%}{%/for%}</nav>",
  "{%include(\"footer\", $)%}",
  "</body></html>",
);

const LISTING_JINJA: &str = concat!(
  "<!DOCTYPE html><html><head><title>{{ title }}</title></head><body>",
  "{% include \"header\" %}",
  "{% include \"nav\" %}",
  "<h1>{{ title }}</h1>",
  "<ul class=\"filters\">{% for f in filters %}<li{% if f.on %} class=\"on\"{% endif %}>{{ f.label }}</li>{% endfor %}</ul>",
  "<div class=\"grid\">{% for p in products %}{% include \"card\" %}{% endfor %}</div>",
  "<nav class=\"pg\">{% for p in pages %}{% if p.current %}<b>{{ p.n }}</b>{% else %}<a href=\"?p={{ p.n }}\">{{ p.n }}</a>{% endif %}{% endfor %}</nav>",
  "{% include \"footer\" %}",
  "</body></html>",
);

const LISTING_TERA: &str = concat!(
  "<!DOCTYPE html><html><head><title>{{ title }}</title></head><body>",
  "{% include \"header.html\" %}",
  "{% include \"nav.html\" %}",
  "<h1>{{ title }}</h1>",
  "<ul class=\"filters\">{% for f in filters %}<li{% if f.on %} class=\"on\"{% endif %}>{{ f.label }}</li>{% endfor %}</ul>",
  "<div class=\"grid\">{% for p in products %}{% include \"card.html\" %}{% endfor %}</div>",
  "<nav class=\"pg\">{% for p in pages %}{% if p.current %}<b>{{ p.n }}</b>{% else %}<a href=\"?p={{ p.n }}\">{{ p.n }}</a>{% endif %}{% endfor %}</nav>",
  "{% include \"footer.html\" %}",
  "</body></html>",
);

const LISTING_HBS: &str = concat!(
  "<!DOCTYPE html><html><head><title>{{title}}</title></head><body>",
  "{{> header}}",
  "{{> nav}}",
  "<h1>{{title}}</h1>",
  "<ul class=\"filters\">{{#each filters}}<li{{#if on}} class=\"on\"{{/if}}>{{label}}</li>{{/each}}</ul>",
  "<div class=\"grid\">{{#each products}}{{> card}}{{/each}}</div>",
  "<nav class=\"pg\">{{#each pages}}{{#if current}}<b>{{n}}</b>{{else}}<a href=\"?p={{n}}\">{{n}}</a>{{/if}}{{/each}}</nav>",
  "{{> footer}}",
  "</body></html>",
);

fn chrome_user() -> PageUser {
  PageUser {
    name: String::from("Ada & Co"),
    email: String::from("ada@example.com"),
    is_admin: true,
  }
}

fn chrome_nav() -> Vec<NavNode> {
  (0..ARTICLE_NAV)
    .map(|i| NavNode {
      href: format!("s{}", i),
      label: format!("Section {} & more", i),
      active: i == 2,
      children: (0..ARTICLE_NAV_CHILD)
        .map(|j| NavChild {
          href: format!("s{}-c{}", i, j),
          label: format!("Child {}-{} <x>", i, j),
        })
        .collect(),
    })
    .collect()
}

fn chrome_columns() -> Vec<FooterCol> {
  (0..FOOTER_COLS)
    .map(|i| FooterCol {
      heading: format!("Col {} & legal", i),
      links: (0..FOOTER_LINKS)
        .map(|j| NavChild {
          href: format!("f{}-{}", i, j),
          label: format!("Link {}-{} <n>", i, j),
        })
        .collect(),
    })
    .collect()
}

fn chrome_pages(current: i32) -> Vec<PageLink> {
  (1..=ARTICLE_PAGES as i32)
    .map(|n| PageLink {
      n,
      current: n == current,
    })
    .collect()
}

fn related_item(prefix: &str, i: usize) -> RelatedItem {
  RelatedItem {
    href: format!("{}-{}", prefix, i),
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
    user: chrome_user(),
    author: Author {
      name: String::from("Ada & Lovelace"),
    },
    nav: chrome_nav(),
    crumbs: vec![
      String::from("Home"),
      String::from("Blog & News"),
      String::from("Rust <notes>"),
      String::from("This post"),
    ],
    paragraphs: (0..ARTICLE_PARAS)
      .map(|i| format!("{}{}", chunk.repeat(8), i))
      .collect(),
    tags: (0..ARTICLE_TAGS)
      .map(|i| format!("tag-{} & x", i))
      .collect(),
    comments: (0..ARTICLE_COMMENTS)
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
    related: (0..ARTICLE_RELATED).map(|i| related_item("rel", i)).collect(),
    popular: (0..ARTICLE_POPULAR).map(|i| related_item("pop", i)).collect(),
    cloud: (0..ARTICLE_TAGS)
      .map(|i| format!("cloud-{} <t>", i))
      .collect(),
    links: (0..8)
      .map(|i| NavChild {
        href: format!("w{}", i),
        label: format!("Widget {} & more", i),
      })
      .collect(),
    pages: chrome_pages(3),
    columns: chrome_columns(),
  }
}

fn listing_data() -> ListingData {
  ListingData {
    site: String::from("Northwind & Co"),
    title: String::from("Catalog <beta>"),
    query: String::from("red & blue"),
    user: chrome_user(),
    nav: chrome_nav(),
    filters: (0..LISTING_FILTERS)
      .map(|i| FilterChip {
        label: format!("Filter {} & size", i),
        on: i == 1,
      })
      .collect(),
    products: (0..LISTING_ITEMS)
      .map(|i| Product {
        name: format!("Widget {}", i),
        sku: format!("SKU-{:04}", i),
        desc: format!(
          "{}{}",
          "Desc <b> of this product & more for shoppers. ",
          i
        )
        .repeat(4),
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
    pages: chrome_pages(2),
    columns: chrome_columns(),
  }
}

struct ArticleEngines {
  rof: Rof,
  mini: Environment<'static>,
  tera: Tera,
  hbs: Handlebars<'static>,
  upon: UponEngine<'static>,
  data: ArticleData,
  expected: String,
}

fn article_engines() -> ArticleEngines {
  let data = article_data();
  let mut rof = rof_engine(AutoEscape::Html);
  rof
    .add_template("header", HEADER_ROF)
    .unwrap()
    .add_template("nav", NAV_ROF)
    .unwrap()
    .add_template("footer", FOOTER_ROF)
    .unwrap()
    .add_template("sidebar", SIDEBAR_ROF)
    .unwrap()
    .add_template("comment", COMMENT_ROF)
    .unwrap()
    .add_template("article", ARTICLE_ROF)
    .unwrap();

  let mut mini = mini_env(MiniEscape::Html);
  mini.add_template("header", HEADER_JINJA).unwrap();
  mini.add_template("nav", NAV_JINJA).unwrap();
  mini.add_template("footer", FOOTER_JINJA).unwrap();
  mini.add_template("sidebar", SIDEBAR_JINJA).unwrap();
  mini.add_template("comment", COMMENT_JINJA).unwrap();
  mini.add_template("article", ARTICLE_JINJA).unwrap();

  let mut tera = Tera::default();
  tera.add_raw_template("header.html", HEADER_JINJA).unwrap();
  tera.add_raw_template("nav.html", NAV_JINJA).unwrap();
  tera.add_raw_template("footer.html", FOOTER_JINJA).unwrap();
  tera.add_raw_template("sidebar.html", SIDEBAR_JINJA).unwrap();
  tera.add_raw_template("comment.html", COMMENT_JINJA).unwrap();
  tera.add_raw_template("article.html", ARTICLE_TERA).unwrap();

  let mut hbs = Handlebars::new();
  register_hbs_helpers(&mut hbs);
  hbs.register_partial("header", HEADER_HBS).unwrap();
  hbs.register_partial("nav", NAV_HBS).unwrap();
  hbs.register_partial("footer", FOOTER_HBS).unwrap();
  hbs.register_partial("sidebar", SIDEBAR_HBS).unwrap();
  hbs.register_partial("comment", COMMENT_HBS).unwrap();
  hbs.register_template_string("article", ARTICLE_HBS).unwrap();

  let mut upon = upon_html();
  upon.add_template("header", HEADER_JINJA).unwrap();
  upon.add_template("nav", NAV_JINJA).unwrap();
  upon.add_template("footer", FOOTER_JINJA).unwrap();
  upon.add_template("sidebar", SIDEBAR_JINJA).unwrap();
  upon.add_template("comment", COMMENT_JINJA).unwrap();
  upon.add_template("article", ARTICLE_JINJA).unwrap();

  let expected = render_rof(&rof, "article", &data);
  eprintln!(
    "article output: {} bytes ({:.1} KiB)",
    expected.len(),
    expected.len() as f64 / 1024.0
  );
  assert_same(
    "minijinja",
    &mini
      .get_template("article")
      .unwrap()
      .render(MiniSerde(&data))
      .unwrap(),
    &expected,
  );
  assert_same(
    "tera",
    &tera
      .render("article.html", &TeraContext::from_serialize(&data).unwrap())
      .unwrap(),
    &expected,
  );
  assert_same(
    "handlebars",
    &hbs.render("article", &data).unwrap(),
    &expected,
  );
  assert_same(
    "upon",
    &upon
      .get_template("article")
      .unwrap()
      .render(&data)
      .to_string()
      .unwrap(),
    &expected,
  );

  ArticleEngines {
    rof,
    mini,
    tera,
    hbs,
    upon,
    data,
    expected,
  }
}

struct ListingEngines {
  rof: Rof,
  mini: Environment<'static>,
  tera: Tera,
  hbs: Handlebars<'static>,
  upon: UponEngine<'static>,
  data: ListingData,
  expected: String,
}

fn listing_engines() -> ListingEngines {
  let data = listing_data();
  let mut rof = rof_engine(AutoEscape::Html);
  rof
    .add_template("header", HEADER_ROF)
    .unwrap()
    .add_template("nav", NAV_ROF)
    .unwrap()
    .add_template("footer", FOOTER_ROF)
    .unwrap()
    .add_template("card", CARD_ROF)
    .unwrap()
    .add_template("listing", LISTING_ROF)
    .unwrap();

  let mut mini = mini_env(MiniEscape::Html);
  mini.add_template("header", HEADER_JINJA).unwrap();
  mini.add_template("nav", NAV_JINJA).unwrap();
  mini.add_template("footer", FOOTER_JINJA).unwrap();
  mini.add_template("card", CARD_JINJA).unwrap();
  mini.add_template("listing", LISTING_JINJA).unwrap();

  let mut tera = Tera::default();
  tera.add_raw_template("header.html", HEADER_JINJA).unwrap();
  tera.add_raw_template("nav.html", NAV_JINJA).unwrap();
  tera.add_raw_template("footer.html", FOOTER_JINJA).unwrap();
  tera.add_raw_template("card.html", CARD_JINJA).unwrap();
  tera.add_raw_template("listing.html", LISTING_TERA).unwrap();

  let mut hbs = Handlebars::new();
  register_hbs_helpers(&mut hbs);
  hbs.register_partial("header", HEADER_HBS).unwrap();
  hbs.register_partial("nav", NAV_HBS).unwrap();
  hbs.register_partial("footer", FOOTER_HBS).unwrap();
  hbs.register_partial("card", CARD_HBS).unwrap();
  hbs.register_template_string("listing", LISTING_HBS).unwrap();

  let mut upon = upon_html();
  upon.add_template("header", HEADER_JINJA).unwrap();
  upon.add_template("nav", NAV_JINJA).unwrap();
  upon.add_template("footer", FOOTER_JINJA).unwrap();
  upon.add_template("card", CARD_UPON).unwrap();
  upon.add_template("listing", LISTING_JINJA).unwrap();

  let expected = render_rof(&rof, "listing", &data);
  eprintln!(
    "listing output: {} bytes ({:.1} KiB)",
    expected.len(),
    expected.len() as f64 / 1024.0
  );
  assert_same(
    "minijinja",
    &mini
      .get_template("listing")
      .unwrap()
      .render(MiniSerde(&data))
      .unwrap(),
    &expected,
  );
  assert_same(
    "tera",
    &tera
      .render("listing.html", &TeraContext::from_serialize(&data).unwrap())
      .unwrap(),
    &expected,
  );
  assert_same(
    "handlebars",
    &hbs.render("listing", &data).unwrap(),
    &expected,
  );
  assert_same(
    "upon",
    &upon
      .get_template("listing")
      .unwrap()
      .render(&data)
      .to_string()
      .unwrap(),
    &expected,
  );

  ListingEngines {
    rof,
    mini,
    tera,
    hbs,
    upon,
    data,
    expected,
  }
}

pub fn bench_article(c: &mut Criterion) {
  let mut group = c.benchmark_group("article");
  let eng = article_engines();
  let data = eng.data.clone();
  let bytes = eng.expected.len() as u64;
  group.throughput(Throughput::Bytes(bytes));

  let cap = eng.expected.len();
  group.bench_function("rof", |b| {
    b.iter_batched(
      || rof::rof_ctx!(data),
      |ctx| {
        let mut buf = Vec::with_capacity(cap);
        eng.rof.render("article", ctx, black_box(&mut buf)).unwrap();
        black_box(buf.len())
      },
      BatchSize::SmallInput,
    );
  });
  group.bench_function("minijinja", |b| {
    let tmpl = eng.mini.get_template("article").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(MiniSerde(&data))).unwrap()))
  });
  group.bench_function("tera", |b| {
    b.iter_batched(
      || TeraContext::from_serialize(&data).unwrap(),
      |ctx| black_box(eng.tera.render("article.html", &ctx).unwrap()),
      BatchSize::SmallInput,
    )
  });
  group.bench_function("handlebars", |b| {
    b.iter(|| black_box(eng.hbs.render("article", black_box(&data)).unwrap()))
  });
  group.bench_function("upon", |b| {
    let tmpl = eng.upon.get_template("article").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(&data)).to_string().unwrap()))
  });
  group.finish();
}

pub fn bench_article_bind(c: &mut Criterion) {
  let mut group = c.benchmark_group("article_bind");
  let eng = article_engines();
  let data = eng.data.clone();
  group.throughput(Throughput::Bytes(eng.expected.len() as u64));
  let cap = eng.expected.len();

  group.bench_function("rof", |b| {
    b.iter(|| {
      let ctx = rof::rof_ctx!(data);
      let mut buf = Vec::with_capacity(cap);
      eng.rof.render("article", ctx, black_box(&mut buf)).unwrap();
      black_box(buf.len())
    })
  });
  group.bench_function("minijinja", |b| {
    let tmpl = eng.mini.get_template("article").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(MiniSerde(&data))).unwrap()))
  });
  group.bench_function("tera", |b| {
    b.iter(|| {
      let ctx = TeraContext::from_serialize(&data).unwrap();
      black_box(eng.tera.render("article.html", &ctx).unwrap())
    })
  });
  group.bench_function("handlebars", |b| {
    b.iter(|| black_box(eng.hbs.render("article", black_box(&data)).unwrap()))
  });
  group.bench_function("upon", |b| {
    let tmpl = eng.upon.get_template("article").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(&data)).to_string().unwrap()))
  });
  group.finish();
}

pub fn bench_listing(c: &mut Criterion) {
  let mut group = c.benchmark_group("listing");
  let eng = listing_engines();
  let data = eng.data.clone();
  group.throughput(Throughput::Bytes(eng.expected.len() as u64));
  let cap = eng.expected.len();

  group.bench_function("rof", |b| {
    b.iter_batched(
      || rof::rof_ctx!(data),
      |ctx| {
        let mut buf = Vec::with_capacity(cap);
        eng.rof.render("listing", ctx, black_box(&mut buf)).unwrap();
        black_box(buf.len())
      },
      BatchSize::SmallInput,
    );
  });
  group.bench_function("minijinja", |b| {
    let tmpl = eng.mini.get_template("listing").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(MiniSerde(&data))).unwrap()))
  });
  group.bench_function("tera", |b| {
    b.iter_batched(
      || TeraContext::from_serialize(&data).unwrap(),
      |ctx| black_box(eng.tera.render("listing.html", &ctx).unwrap()),
      BatchSize::SmallInput,
    )
  });
  group.bench_function("handlebars", |b| {
    b.iter(|| black_box(eng.hbs.render("listing", black_box(&data)).unwrap()))
  });
  group.bench_function("upon", |b| {
    let tmpl = eng.upon.get_template("listing").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(&data)).to_string().unwrap()))
  });
  group.finish();
}

pub fn bench_listing_bind(c: &mut Criterion) {
  let mut group = c.benchmark_group("listing_bind");
  let eng = listing_engines();
  let data = eng.data.clone();
  group.throughput(Throughput::Bytes(eng.expected.len() as u64));
  let cap = eng.expected.len();

  group.bench_function("rof", |b| {
    b.iter(|| {
      let ctx = rof::rof_ctx!(data);
      let mut buf = Vec::with_capacity(cap);
      eng.rof.render("listing", ctx, black_box(&mut buf)).unwrap();
      black_box(buf.len())
    })
  });
  group.bench_function("minijinja", |b| {
    let tmpl = eng.mini.get_template("listing").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(MiniSerde(&data))).unwrap()))
  });
  group.bench_function("tera", |b| {
    b.iter(|| {
      let ctx = TeraContext::from_serialize(&data).unwrap();
      black_box(eng.tera.render("listing.html", &ctx).unwrap())
    })
  });
  group.bench_function("handlebars", |b| {
    b.iter(|| black_box(eng.hbs.render("listing", black_box(&data)).unwrap()))
  });
  group.bench_function("upon", |b| {
    let tmpl = eng.upon.get_template("listing").unwrap();
    b.iter(|| black_box(tmpl.render(black_box(&data)).to_string().unwrap()))
  });
  group.finish();
}
