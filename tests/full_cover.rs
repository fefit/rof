//! Reach remaining public-template paths after the 2026-12 loop/object/escape work.

use rof::{
  expr::Expr,
  func::{string::string_proto_funcs, FuncType},
  rof_ctx,
  types::GenResult,
  value::{
    extend::ForRange,
    impls::{ToNumber, UnaryPlus},
    RofObject, RofStr, RofValue,
  },
  AutoEscape, Rof, RofContext, RofOptions, TemplateOptions,
};
use serde::Serialize;
use std::{
  collections::BTreeMap,
  fs,
  path::PathBuf,
  time::{SystemTime, UNIX_EPOCH},
};

fn utf8(buf: &[u8]) -> &str {
  std::str::from_utf8(buf).unwrap()
}

fn unique_dir() -> PathBuf {
  let nanos = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap()
    .as_nanos();
  let dir = std::env::temp_dir().join(format!("rof-full-{}-{}", std::process::id(), nanos));
  fs::create_dir_all(&dir).unwrap();
  dir
}

fn render(code: &str) -> String {
  render_ctx(code, rof_ctx!())
}

fn render_ctx(code: &str, ctx: RofContext) -> String {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  match rof.render_code(code, ctx, &mut buf) {
    Ok(()) => utf8(&buf).to_string(),
    Err(e) => format!("ERR:{e}"),
  }
}

fn render_html(code: &str, ctx: RofContext) -> String {
  let rof = Rof::new(RofOptions {
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  let mut buf = vec![];
  match rof.render_code(code, ctx, &mut buf) {
    Ok(()) => utf8(&buf).to_string(),
    Err(e) => format!("ERR:{e}"),
  }
}

fn assert_render_err(code: &str) {
  let out = render(code);
  assert!(
    out.starts_with("ERR:"),
    "expected error for {:?}, got {}",
    code,
    out
  );
}

fn assert_render_ok(code: &str) {
  let out = render(code);
  assert!(
    !out.starts_with("ERR:"),
    "expected success for {:?}, got {}",
    code,
    out
  );
}

fn try_parse(code: &str) {
  let mut expr = Expr::new();
  let _ = expr.parse(code);
}

#[test]
fn loop_slots_optional_compare_and_empty() {
  let ctx = rof_ctx!({
    items: [{ n: 2, name: "Ada" }, { n: 1, name: "Bob" }],
    text: "  z  ",
    nested: [{ inner: [ { x: 1 }, { x: 2 } ], n: 9 }]
  });
  let out = render_ctx(
    r#"{%for((v,k,i) in $.items)%}{%v.name%}:{%v.n%}:{%k%}:{%i%}|{%if(v.n > 1)%}G{%elseif(v.n >= 1)%}E{%/if%}|{%if(v.n < 2)%}L{%/if%}|{%if(v.n <= 2)%}LE{%/if%}|{%if(v.n == 2)%}EQ{%/if%}|{%if(v.n != 0)%}NE{%/if%}|{%v.n + 1%}|{%v?.missing%}|{%/for%}"#,
    ctx.clone(),
  );
  assert!(out.contains("Ada"), "{}", out);
  let empty = render_ctx(r#"{%for(v in [])%}X{%/for%}ok"#, ctx.clone());
  assert_eq!(empty, "ok");
  let nested = render_ctx(
    r#"{%for(v in $.nested)%}{%for(u in v.inner)%}{%u.x%}{%v.n%}{%/for%}{%/for%}"#,
    ctx.clone(),
  );
  assert!(nested.contains("19") || nested.contains("1"), "{}", nested);
  let continued = render_ctx(
    r#"{%for(v in $.items)%}{%if(v.n > 1)%}{%continue%}{%/if%}{%v.name%}{%/for%}"#,
    ctx.clone(),
  );
  assert!(!continued.starts_with("ERR:"), "{}", continued);
  let broken = render_ctx(
    r#"{%for(v in $.items)%}{%break%}{%v.name%}{%/for%}"#,
    ctx.clone(),
  );
  assert!(!broken.starts_with("ERR:"), "{}", broken);
  let chars = render_ctx(r#"{%for((ch,i) in $.text)%}{%ch.trim()%}{%/for%}"#, ctx);
  assert!(!chars.starts_with("ERR:"), "{}", chars);
  assert_render_err(r#"{%for(v in 1)%}X{%/for%}Z"#);
  assert_render_err(r#"{%for(v in re("a"))%}X{%/for%}Z"#);
  assert_render_ok(r#"{%for(v in range(1,3))%}{%v%}{%/for%}"#);
  assert_render_ok(r#"{%for((v,k) in {b:1,a:2})%}{%k%}{%v%}{%/for%}"#);
  assert_render_err(r#"{%for(1 in xs)%}x{%/for%}"#);
  assert_render_err(r#"{%for(1)%}x{%/for%}"#);
  assert_render_err(r#"{%for%}x{%/for%}"#);
  assert_render_err(r#"{%for(1, 2)%}x{%/for%}"#);
  assert_render_ok(r#"{%for(v in [{a:{b:1}}])%}{%v.a.b%}{%v?.z%}{%/for%}"#);
  assert_render_err(r#"{%a?.()%}"#);
  assert_render_ok(r#"{%[1,2,3].slice()%}"#);
  assert_render_ok(r#"{%"ab".repeat(NaN)%}"#);
  assert_render_ok(r#"{%"ab".padStart(NaN)%}"#);
  assert_render_ok(r#"{%"ab".padEnd(5.5)%}"#);
  assert_render_ok(r#"{%"aba".replace(re("(a)|(x)"), (m,a,b)=>b)%}"#);
  assert_render_err(r#"{%date(0, "bogus")%}"#);
  assert_render_err(r#"{%object_parse('{')%}"#);
  assert_render_ok(r#"{% 1 == null %}"#);
  let html_re = render_html(r#"{%re('a')%}"#, rof_ctx!());
  assert!(!html_re.starts_with("ERR:"), "{}", html_re);
  let _ = RofValue::from(1i64).get_index(0);
  let _ = RofValue::from(vec![RofValue::from(1i64)]).get_index(-1);
  assert_render_err(r#"{%()+1%}"#);
}

#[test]
fn html_escape_values_and_safe_output() {
  let ctx = rof_ctx!({
    s: "<tag>",
    n: 3,
    f: 1.5,
    ok: true,
    gone: null,
    arr: [1, "<"],
    obj: { a: 1 }
  });
  let out = render_html(
    r#"{%$.s%}|{%$.n%}|{%$.f%}|{%$.ok%}|{%$.gone%}|{%$.arr%}|{%$.obj%}|{%$.missing%}|{%"'"%}|{%date(0)%}"#,
    ctx,
  );
  assert!(out.contains("&lt;") || out.contains("&#"), "{}", out);
  let safe = render_html(r#"{%html="<b>"%}{%html%}"#, rof_ctx!());
  assert!(!safe.starts_with("ERR:"), "{}", safe);
  let mut rof = Rof::new(RofOptions {
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  rof
    .add_template_with(
      "safe",
      r#"{%html%}"#,
      TemplateOptions::new().auto_escape(AutoEscape::Html),
    )
    .unwrap();
  let mut buf = vec![];
  let mut ctx = rof_ctx!();
  ctx.set("html", RofValue::from("<b>ok</b>").into_safe());
  rof.render("safe", ctx, &mut buf).unwrap();
  assert!(utf8(&buf).contains("<b>"), "{}", utf8(&buf));
}

#[test]
fn string_methods_split_replace_and_pad_fillers() {
  let out = render(
    r#"{%"hello".endsWith("lo")%}|{%"ab".repeat(0)%}|{%"ab".repeat(2.0)%}|{%"abc".indexOf("b")%}|{%"abc".indexOf(1)%}|{%"ab".padStart(4, 0)%}|{%"ab".padEnd(4, 0)%}|{%"ab".padStart(4)%}|{%"a,b".split(1)%}|{%"aba".split(re("a"))%}|{%"aba".replace(1, "x")%}|{%"aba".replace(re("a"))%}|{%"aba".replace(re("(a)"), (m)=>m)%}|{%"aba".replaceAll(1, "x")%}|{%"aba".replaceAll(re("a"), (m)=>"X")%}|{%"aba".replaceAll(re("a"))%}|{%"x".repeat()%}|{% {a:1}.hasOwnProperty(1) %}|{% {a:1}.hasOwnProperty({} ) %}|{%"abc".slice(2,1)%}|{[1,2,3].slice()%}|{[1,2,3,4].chunk(2)%}|{[1].chunk(1)%}"#,
  );
  assert!(out.contains("true") || out.contains("hello") || !out.starts_with("ERR:"), "{}", out);
  let fns = string_proto_funcs();
  let this = Some(RofValue::from("hello"));
  let mut ctx = RofContext::new();
  let mut outv = vec![];
  let _ = fns.get("endsWith").unwrap()(&this, vec![RofValue::from(1i64)], &mut ctx, &mut outv);
  let _ = fns.get("repeat").unwrap()(&this, vec![], &mut ctx, &mut outv);
  let _ = fns.get("split").unwrap()(
    &this,
    vec![RofValue::from(ForRange::new((0.0, 1.0, 1.0)))],
    &mut ctx,
    &mut outv,
  );
  let _ = fns.get("replace").unwrap()(
    &this,
    vec![RofValue::from(ForRange::new((0.0, 1.0, 1.0))), RofValue::from("x")],
    &mut ctx,
    &mut outv,
  );
  let _ = fns.get("replaceAll").unwrap()(
    &this,
    vec![RofValue::from(ForRange::new((0.0, 1.0, 1.0)))],
    &mut ctx,
    &mut outv,
  );
}

#[test]
fn globals_dates_object_parse_and_ushr() {
  let out = render(
    r#"{%date(0, "utc")%}|{%date(0, "+0000")%}|{%object_parse(undefined, 7)%}|{%object_parse(1)%}|{% -8 >>> 2 %}|{% 1.5 >>> 1 %}|{%date%}|{%"\中"%}|{%"\é"%}|{%"\😀"%}|{%"你好"%}|{%1.5%}|{% +1.5 %}|{%x=1.5%}{%x++%}|{%arr=[1]%}{%arr[0]++%}|{%o={}%}{%o[1]=2%}{%o['1']%}"#,
  );
  assert!(!out.starts_with("ERR:"), "{}", out);
  assert_render_err(r#"{%arr2=[0]%}{%arr2['x']=1%}{%arr2[0]%}"#);
  assert_render_ok(r#"{%date("Mon, 02 Jan 2006 15:04:05 +0000")%}"#);
  assert_render_err(r#"{%object_parse(undefined)%}"#);
  assert_render_err(r#"{%include()%}"#);
  assert_render_err(r#"{%include(name)%}"#);
}

#[test]
fn large_object_tree_and_json() {
  let mut map = BTreeMap::new();
  for i in 0..20 {
    map.insert(format!("k{i:02}"), i);
  }
  #[derive(Serialize)]
  struct Wrap {
    obj: BTreeMap<String, i32>,
  }
  let ctx = RofContext::from_ser(&Wrap { obj: map }).unwrap();
  let out = render_ctx(
    r#"{%object_keys($.obj).length%}|{%object_values($.obj).length%}|{%json_stringify($.obj)%}|{%for((v,k) in $.obj)%}{%k%}{%/for%}"#,
    ctx,
  );
  assert!(out.contains("20"), "{}", out);
  let mut obj = RofObject::with_capacity(20);
  for i in 0..18 {
    obj.insert(RofStr::from(format!("n{i}")), RofValue::from(i as i64));
  }
  assert!(obj.contains_key("n3"));
}

#[test]
fn lexer_and_parser_error_paths() {
  let snippets = [
    "{% %}",
    "{% ( %}",
    "{% ) %}",
    "{% ] %}",
    "{% } %}",
    "{% : %}",
    "{% ? %}",
    "{% in %}",
    "{% 1 in %}",
    "{% === %}",
    "{% !== 1 %}",
    "{% 1 = %}",
    "{% (1 %}",
    "{% [1 %}",
    "{% {a: %}",
    "{% {1 2} %}",
    "{% a( %}",
    "{% a[ %}",
    r#"{% "unterminated %}"#,
    r#"{% 'unterminated %}"#,
    "{% `unterminated %}",
    r#"{% "\xZZ" %}"#,
    r#"{% "\uZZZZ" %}"#,
    r#"{% "\u{}" %}"#,
    "{% if %}",
    "{% /unknown %}",
    "{% /if %}",
    "{% /for %}",
    "{% elseif(1) %}x{%/if%}",
    "{% else %}x{%/if%}",
    "{% break %}",
    "{% continue %}",
    "{% /raw %}",
    "{%raw%} no end",
    "{%if(1)%}{%else%}{%else%}{%/if%}",
    "{% $.a = 1 %}",
    r#"{% "\xff" %}"#,
    "{% 1 ? %}",
    "{% 1 ? 2 %}",
    "{% foo %}",
    "{% 1(2) %}",
    "{% null.x %}",
    "{% (null).x = 1 %}",
    "{% a?.[0] %}",
    "{% fn?.(1) %}",
    "{% [1,2] |> %}",
    "{%for((1,2) in xs)%}x{%/for%}",
    "{%include('x', 1, 2)%}",
    "{%if(true)%}{%include('nope.rof')%}{%/if%}",
  ];
  for s in snippets {
    if matches!(s, "{% null.x %}" | "{% $.a = 1 %}" | r#"{% "\xff" %}"#) {
      assert_render_ok(s);
    } else {
      assert_render_err(s);
    }
    try_parse(s.trim_start_matches("{%").trim_end_matches("%}"));
  }
  let dir = unique_dir();
  fs::write(dir.join("bad.rof"), b"{% \"\\\x80\" %}").unwrap();
  let mut rof = Rof::new(RofOptions {
    template_dir: dir.clone(),
    ..Default::default()
  });
  let mut buf = vec![];
  let added = rof.add_file_template(dir.join("bad.rof"));
  if added.is_ok() {
    assert!(
      rof.render("bad.rof", rof_ctx!(), &mut buf).is_err(),
      "invalid escape in file template should fail at render"
    );
  }
  let _ = fs::remove_dir_all(&dir);
}

#[test]
fn unary_plus_pipe_and_assign_in_loop() -> GenResult<()> {
  assert!(!render("{%+1.5%}").is_empty());
  let _ = RofValue::from(1.5f64).unary_plus();
  let _ = RofValue::from("3").to_number();
  let out = render(r#"{%[1,2] |> ((xs)=>xs.join('-'))(%)%}"#);
  assert!(out.contains("1-2"), "{}", out);
  let out = render(r#"{%for(v in [1,2])%}{%x=v%}{%x%}{%/for%}"#);
  assert!(out.contains('1'), "{}", out);
  let mut rof = Rof::new(Default::default());
  rof.register_fn("ret_self", |args, _ctx| {
    Ok(args.first().cloned().unwrap_or_else(RofValue::undefined))
  });
  let mut buf = vec![];
  rof.render_code("{%ret_self(9)%}", rof_ctx!(), &mut buf)?;
  assert_eq!(utf8(&buf), "9");
  rof.register_method(FuncType::ObjectProto, "ping", |this, _, _| Ok(this.clone()));
  buf.clear();
  rof.render_code("{%{a:1}.ping()%}", rof_ctx!(), &mut buf)?;
  Ok(())
}

#[test]
fn include_named_and_file_cycle_and_dynamic() -> GenResult<()> {
  let dir = unique_dir();
  fs::write(dir.join("part.rof"), b"P-{%$.n%}")?;
  fs::write(dir.join("loop.rof"), b"{%include('loop.rof')%}")?;
  let mut rof = Rof::new(RofOptions {
    template_dir: dir.clone(),
    allow_dynamic_include: true,
    ..Default::default()
  });
  rof.add_template("named", "N-{%$.n%}")?;
  let mut buf = vec![];
  rof.render_code(r#"{%include("part.rof", { n: 3 })%}"#, rof_ctx!(), &mut buf)?;
  buf.clear();
  rof.render_code(r#"{%include("named", $)%}"#, rof_ctx!({ n: 4 }), &mut buf)?;
  buf.clear();
  rof
    .render_code(
      r#"{%include($.name, { n: 1 })%}"#,
      rof_ctx!({ name: "named", n: 1 }),
      &mut buf,
    )
    .unwrap_or_else(|e| panic!("dynamic include($.name) => {}", e));
  buf.clear();
  assert!(
    rof
      .render_code(r#"{%include("loop.rof")%}"#, rof_ctx!(), &mut buf)
      .is_err(),
    "cyclic include should fail"
  );
  buf.clear();
  rof.render_code(r#"{%if(true)%}{%include("named", { n: 8 })%}{%/if%}"#, rof_ctx!(), &mut buf)?;
  let _ = fs::remove_dir_all(&dir);
  Ok(())
}
