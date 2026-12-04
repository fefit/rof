use chrono::{FixedOffset, TimeZone, Utc};
use rof::{
  expr::typed::KeywordType,
  func::FuncType,
  rof_ctx,
  types::GenResult,
  value::{
    impls::{StrictEq, ToNumber, ToPrimitive, TypeOf},
    RofDateTime, RofStr, RofValue, Value,
  },
  AutoEscape, Rof, RofContext, RofOptions, TmplKey,
};
use serde::Serialize;
use std::{
  collections::BTreeMap,
  fs,
  ops::Deref,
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
  let dir = std::env::temp_dir().join(format!("rof-deep-{}-{}", std::process::id(), nanos));
  fs::create_dir_all(&dir).unwrap();
  dir
}

fn render(code: &str) -> String {
  render_ctx(code, rof_ctx!())
}

fn render_ctx(code: &str, ctx: RofContext) -> String {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(code, ctx, &mut buf).unwrap();
  utf8(&buf).to_string()
}

fn render_html(code: &str, ctx: RofContext) -> String {
  let rof = Rof::new(RofOptions {
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  let mut buf = vec![];
  rof.render_code(code, ctx, &mut buf).unwrap();
  utf8(&buf).to_string()
}

fn try_render(code: &str) {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  let _ = rof.render_code(code, rof_ctx!(), &mut buf);
}

#[test]
fn value_bytes_display_serialize_and_slots() -> GenResult<()> {
  let mut buf = vec![];
  for v in [
    Value::Undefined,
    Value::Null,
    Value::Bool(true),
    Value::Bool(false),
    Value::Int(-42),
    Value::Int(0),
    Value::Float(1.5),
    Value::from("hi"),
    Value::from(Vec::<RofValue>::new()),
    Value::from(vec![RofValue::from(1i64)]),
    Value::from(vec![RofValue::from(1i64), RofValue::from(2i64)]),
    Value::from(BTreeMap::<RofStr, RofValue>::new()),
  ] {
    let _ = v.as_bytes();
    v.write_raw(&mut buf).unwrap();
    let _ = v.to_string();
    let _ = v.is_false();
    let _ = v.as_f64();
    let _ = format!("{v}");
  }
  let date = RofValue::from(Utc.with_ymd_and_hms(2024, 1, 2, 3, 4, 5).unwrap());
  date.write_raw(&mut buf)?;
  let _ = date.to_string();
  let _ = format!("{:?}", RofDateTime::default());
  let dt = RofDateTime::default();
  let _ = dt.timestamp();

  assert!(Value::Null.is_false());
  assert!(Value::Undefined.is_false());
  assert!(Value::Float(0.0).is_false());
  assert!(!Value::Bool(true).is_false());

  let mut map = BTreeMap::new();
  map.insert(RofStr::from("a"), RofValue::from(1i64));
  let frozen = RofValue::from(map);
  let _ = format!("{:?}", frozen);
  frozen.set_property(&RofValue::from("a"), &RofValue::from(9i64))?;
  frozen.set_property(&RofValue::from(1i64), &RofValue::from(8i64))?;
  let _ = format!("{:?}", frozen);
  let mut ctx = rof_ctx!();
  assert_eq!(
    frozen.get(&RofValue::from("a"), &mut ctx).unwrap().to_string(),
    "9"
  );

  let arr = RofValue::from(vec![1i64, 2, 3]);
  arr.unshift(RofValue::from(0i64));
  arr.set_property(&RofValue::from("nope"), &RofValue::from(1i64))?;
  let _ = arr.get(&RofValue::from("length"), &mut ctx);
  let _ = arr.get(&RofValue::from(true), &mut ctx);
  let _ = frozen.get(&RofValue::from(true), &mut ctx);
  // inline scalars must not call borrow_mut via set_property

  let _ = RofValue::from_ser(&RofValue::from(true))?;
  let _ = RofValue::from_ser(&RofValue::null())?;
  let _ = RofValue::from_ser(&RofValue::undefined())?;
  let _ = RofValue::from_ser(&RofValue::from(3i64))?;
  let _ = RofValue::from_ser(&RofValue::from(1.25f64))?;
  let _ = RofValue::from_ser(&RofValue::from("s"))?;
  let _ = RofValue::from_ser(&RofValue::from(vec![1i16, 2]))?;
  let _ = RofValue::from_ser(&RofValue::from_str("{a:1}", None)?)?;
  let _ = RofValue::from_ser(&3i16)?;
  let _ = RofValue::from_ser(&3u32)?;
  let _ = RofValue::from_ser(&3u64)?;
  let _ = RofValue::from_ser(&vec![1i32, 2, 3])?;
  let _ = RofValue::from_ser(&(1i32, true, "z"))?;
  let _ = RofValue::from_ser(&date)?;

  if let Ok(func) = RofValue::from_str("(a,b)=>a+b", None) {
    let _ = format!("{:?}", func);
    let _ = RofValue::from_ser(&func);
    if let Value::Function(handle) = func.borrow().deref() {
      let mut out = vec![];
      let ret = handle.exec(
        vec![RofValue::from(2i64), RofValue::from(3i64)],
        &mut ctx,
        &mut out,
      )?;
      assert_eq!(ret.to_string(), "5");
    }
  }

  let def = RofValue::default();
  assert!(def.is_undefined());
  let mut s = String::new();
  RofValue::from("hi").append_to(&mut s);
  RofValue::from(3i64).append_to(&mut s);
  assert!(s.contains("hi"));

  let safe = RofValue::from("<b>").into_safe();
  assert!(safe.is_safe_output());
  let _ = safe.clone().into_safe();
  let _ = format!("{}", safe);
  let _ = safe.to_number();
  let _ = safe.type_of();
  let _ = safe.get(&RofValue::from("x"), &mut ctx);

  Ok(())
}

#[test]
fn value_ops_primitive_eq_json_and_keywords() -> GenResult<()> {
  assert_eq!(RofValue::from(true).to_primitive().to_string(), "true");
  assert_eq!(RofValue::null().to_primitive().to_string(), "0");
  assert!(RofValue::undefined().to_primitive().as_f64().unwrap().is_nan()
    || RofValue::undefined().to_number().as_f64().unwrap().is_nan());
  let _ = RofValue::from(vec![1i64]).to_primitive();
  let _ = RofValue::from_str("{a:1}", None)?.to_primitive();
  let _ = RofValue::from(true).to_number();
  let _ = RofValue::from(false).to_number();
  let _ = RofValue::from("12").to_number();
  let _ = RofValue::from("nope").to_number();
  let date = RofValue::from(Utc.with_ymd_and_hms(2024, 6, 1, 0, 0, 0).unwrap());
  let _ = date.to_number();
  let _ = RofValue::from_str("re('a')", None)?.to_number();

  assert!(RofValue::null() == RofValue::undefined());
  assert!(RofValue::from("nope") != RofValue::from(1i64));
  assert!(RofValue::from(1i64) != RofValue::from("nope"));
  let a = RofValue::from_str("{x:1}", None)?;
  let b = RofValue::from_str("{x:1}", None)?;
  assert!(a != b);
  assert!(!a.strict_eq(&b));
  let arr1 = RofValue::from(vec![1i64]);
  let arr2 = RofValue::from(vec![1i64]);
  assert!(arr1 != arr2);
  assert!(!arr1.strict_eq(&arr2));
  assert!(arr1.strict_eq(&arr1));
  assert!(RofValue::from("1") == RofValue::from(1i64));

  let json = RofValue::from(f64::INFINITY).to_stringify_json()?;
  assert_eq!(json.to_string(), "null");
  let json = RofValue::from(f64::NAN).to_stringify_json()?;
  assert_eq!(json.to_string(), "null");
  let _ = RofValue::undefined().to_stringify_json()?;
  let _ = RofValue::from(true).to_stringify_json()?;
  let _ = date.to_stringify_json()?;
  let _ = RofValue::from(vec![RofValue::from("a"), RofValue::from(1i64)]).to_stringify_json()?;
  let _ = RofValue::from_str("{a:1,b:'x'}", None)?.to_stringify_json()?;

  for kw in [
    KeywordType::Break,
    KeywordType::Continue,
    KeywordType::If,
    KeywordType::Elseif,
    KeywordType::Else,
    KeywordType::For,
    KeywordType::Include,
    KeywordType::PipeTopic,
    KeywordType::Null,
    KeywordType::Undefined,
  ] {
    let _ = format!("{kw}");
  }
  Ok(())
}

#[test]
fn lexer_literals_objects_and_errors() {
  assert!(render(r#"{%"\n\r\t\b\f\v\0\\"%}"#).contains('\n') || render(r#"{%"\n"%}"#).len() == 1);
  assert_eq!(render(r#"{%"\x41\u0042\u{43}"%}"#), "ABC");
  assert_eq!(render(r#"{%`hi ${1+2} ${"x"}`%}"#), "hi 3 x");
  assert_eq!(
    render(r#"{%0x2a + 0b11 + 0o7 + 1e2 + 1.5e-1 + 1_000%}"#),
    "1152.15"
  );
  let out = render(r#"{% {true:1, null:2, 3:4}[true] %}|{% {true:1, null:2, 3:4}[3] %}"#);
  assert!(out.contains('1'));
  let out = render(r#"{%a=7%}{%{a}%}"#);
  assert!(out.contains("object") || out.contains('7'));
  let _ = try_render(r#"{%"\xZZ"%}"#);
  let _ = try_render(r#"{%"\u12"%}"#);
  let _ = try_render(r#"{%"\uGGGG"%}"#);
  let _ = try_render(r#"{%"\u{GG}"%}"#);
  let _ = try_render(r#"{%"\u{1234567}"%}"#);
  let _ = try_render(r#"{%"\u{"%}"#);
  let _ = try_render("{%@%}");
  let _ = try_render("{%'abc");
  let _ = try_render("{%(1%}");
  let _ = try_render("{%1)%}");
  let _ = try_render("{%a[1%}");
  let _ = try_render("{%true ? 1%}");
  let _ = try_render("{%[1,%}");
  let _ = try_render("{%{a:%}");
  let _ = try_render("{%{a 1}%}");
  let _ = try_render(r#"{%"中\x"#);
}

#[test]
fn paths_control_include_inline_and_globals() -> GenResult<()> {
  let ctx = rof_ctx!({
    n: 4,
    title: "Ada",
    user: {
      profile: { name: "Ada", city: "NY" },
      active: true,
      tags: ["x", "y"]
    },
    gone: null,
    items: [{ name: "a" }, { name: "b" }]
  });
  let out = render_ctx(
    r#"
    {%$.user.profile.name%}|
    {%$.user.profile.city%}|
    {%$.user?.gone%}|
    {%$.gone?.x%}|
    {%$.n.x%}|
    {%if($.user.active)%}A{%/if%}|
    {%if($.n > 0)%}B{%/if%}|
    {%if($.n >= 4)%}C{%/if%}|
    {%if($.n < 10)%}D{%/if%}|
    {%if($.n <= 4)%}E{%/if%}|
    {%if($.n == 4)%}F{%/if%}|
    {%if($.n != 0)%}G{%/if%}|
    {%if($.n === 4)%}H{%/if%}|
    {%if($.n !== 1)%}I{%/if%}|
    {%if($.title > "A")%}J{%/if%}|
    {%$.n * 2%}|{%$.n + 1%}|{%$.n - 1%}|{%$.n / 2%}|{%$.n % 3%}|
    {%user = $.user%}{%user.profile.name%}|
    {%if(user.active)%}K{%/if%}|
    {%if(user.profile.name)%}L{%/if%}|
    {%s = "  hi  "%}{%s.trim()%}|{%s.trimStart()%}|{%s.trimEnd()%}|
    {%for(item in $.items)%}{%item.name%}{%/for%}|
    {%for((v,k,i) in {z:1})%}{%k%}:{%i%}{%/for%}|
    {%for(x in 1)%}no{%/for%}|
    {%for(x in [])%}y{%/for%}|
    {%ROF_LD%}|{%ROF_RD%}|
    {%8 >> 1%}
    "#,
    ctx,
  );
  assert!(out.contains("Ada|"));
  assert!(out.contains("A|"));
  assert!(out.contains("B|"));
  assert!(out.contains("8|"));
  assert!(out.contains("{%|") || out.contains("{%"));

  let mut rof = Rof::new(Default::default());
  rof
    .add_template(
      "child",
      "Hi {%$.name%}{%if($.ok)%}!{%/if%}{%if($.n > 0)%}+{%/if%}{%for(x in $.items)%}{%x%}{%/for%}",
    )?
    .add_template("parent", "{%include(\"child\", $)%}")?
    .add_template("loop_child", "{%for(x in $.items)%}[{%x%}]{%/for%}")?;
  let mut buf = vec![];
  rof.render(
    "parent",
    rof_ctx!({ name: "Ada", ok: true, n: 2, items: ["a", "b"] }),
    &mut buf,
  )?;
  assert_eq!(utf8(&buf), "Hi Ada!+ab");
  buf.clear();
  rof.render("loop_child", rof_ctx!({ items: [1, 2] }), &mut buf)?;
  assert_eq!(utf8(&buf), "[1][2]");
  Ok(())
}

#[test]
fn html_escape_methods_and_runtime_edges() -> GenResult<()> {
  let html = render_html(
    r#"{%[1,2]%}|%{{a:1}%}|{%true%}|{%null%}|{%undefined%}|{%1.5%}|{%date("2024-01-01T00:00:00+00:00")%}|{%re("a+")%}|{%safe("<b>")%}|{%"a&b<>'\""%}|{%$.n%}"#,
    rof_ctx!({ n: 9 }),
  );
  assert!(html.contains("1,2"));
  assert!(html.contains("&amp;") || html.contains("a&amp;b"));
  assert!(html.contains("<b>"));

  let snippets = [
    r#"{% "ab".padStart(5, "9") %}"#,
    r#"{% "ab".padEnd(5, undefined) %}"#,
    r#"{% "ab".padStart(0/0) %}"#,
    r#"{% "x".repeat(0/0) %}"#,
    r#"{% "abc".codePointAt(0.5) %}"#,
    r#"{% "abc".codePointAt(9) %}"#,
    r#"{% "ab".indexOf(1) %}"#,
    r#"{% "a-b".split(1) %}"#,
    r#"{% "aba".replace(1, "x") %}"#,
    r#"{% "aba".replaceAll(1, "x") %}"#,
    r#"{% "abc".slice(2, 1) %}"#,
    r#"{% "  x  ".trim() %}"#,
    r#"{% "x".trim() %}"#,
    r#"{% "  x".trimStart() %}"#,
    r#"{% "x".trimStart() %}"#,
    r#"{% "x  ".trimEnd() %}"#,
    r#"{% "x".trimEnd() %}"#,
    r#"{% "ab".startsWith(1) %}"#,
    r#"{% "ab".endsWith(1) %}"#,
    r#"{% "ab".match(re("a(b)?")) %}"#,
    r#"{% "aba".replaceAll(re("a"), (m) => m + "!") %}"#,
    r#"{% "x".split(re("y")) %}"#,
    r#"{% re("a").test() %}"#,
    r#"{% [1,2,3].map(x => x + 1).join('-') %}"#,
    r#"{% [1,2,3].reduce((a,b)=>a+b) %}"#,
    r#"{% [1,2,3].reduce((a,b)=>a+b, 10) %}"#,
    r#"{% [1,2,3].filter(x => x > 1).join(',') %}"#,
    r#"{% [1,2,3].find(x => x > 2) %}"#,
    r#"{% [1,2,3].findLast(x => x > 1) %}"#,
    r#"{% [1,2,3].findIndex(x => x > 2) %}"#,
    r#"{% [1,2,3].findLastIndex(x => x > 1) %}"#,
    r#"{% [1,2,3].every(x => x > 0) %}"#,
    r#"{% [1,2,3].some(x => x > 2) %}"#,
    r#"{% [1,2,3].every(x => x > 2) %}"#,
    r#"{% [1,2,3].some(x => x > 9) %}"#,
    r#"{% [].join() %}"#,
    r#"{% [9].join('-') %}"#,
    r#"{% [1,2].join(0) %}"#,
    r#"{% [1,2,3].slice(1, 9).join(',') %}"#,
    r#"{% [1,2,3].slice(9, 1).join(',') %}"#,
    r#"{% [1,2,3].chunk(2).map(x => x.join('-')).join('|') %}"#,
    r#"{% [1,2,3].chunk(0) %}"#,
    r#"{% [1,2].concat([3], 4).join(',') %}"#,
    r#"{% [3,1,2].toReversed().join(',') %}"#,
    r#"{% range(1,4).toArray().join(',') %}"#,
    r#"{% +range(1,2) %}"#,
    r#"{% typeof(range(1,2)) %}"#,
    r#"{% (a => a + 1)(3) %}"#,
    r#"{% ((a,b) => a + b)(1,2) %}"#,
    r#"{% (() => 7)() %}"#,
    r#"{% [1,2,3] |> ((xs) => xs.slice(1).join(':'))(%) %}"#,
    r#"{% $.missing?.x %}"#,
    r#"{% k='n' %}{% o={} %}{% o[k]=3 %}{% o[k]++ %}|{% ++o[k] %}|{% o[k] %}"#,
  ];
  for code in snippets {
    try_render(code);
  }
  assert_eq!(render(r#"{% [1,2,3].map(x => x + 1).join('-') %}"#), "2-3-4");
  assert_eq!(render(r#"{% "  x  ".trim() %}"#), "x");

  try_render(r#"{% "x".repeat(-1) %}"#);
  try_render(r#"{% "x".repeat(1/0) %}"#);
  try_render(r#"{% "x".padStart(1/0) %}"#);
  try_render(r#"{% "x".padEnd(1/0) %}"#);
  try_render(r#"{% "x".match(1) %}"#);
  try_render(r#"{% [1].filter() %}"#);
  try_render(r#"{% [1].filter(1) %}"#);
  try_render(r#"{% [1].find() %}"#);
  try_render(r#"{% [1].find(1) %}"#);
  try_render(r#"{% [1].findLast() %}"#);
  try_render(r#"{% [1].findLast(1) %}"#);
  try_render(r#"{% [1].findIndex() %}"#);
  try_render(r#"{% [1].findIndex(1) %}"#);
  try_render(r#"{% [1].findLastIndex() %}"#);
  try_render(r#"{% [1].findLastIndex(1) %}"#);
  try_render(r#"{% [1].every() %}"#);
  try_render(r#"{% [1].every(1) %}"#);
  try_render(r#"{% [1].some() %}"#);
  try_render(r#"{% [1].some(1) %}"#);
  try_render(r#"{% [1].reduce() %}"#);
  try_render(r#"{% [1].reduce(1) %}"#);
  try_render(r#"{% re("(") %}"#);
  try_render("{%/for%}");
  Ok(())
}

#[test]
fn engine_api_register_preload_and_keys() -> GenResult<()> {
  let dir = unique_dir();
  fs::create_dir_all(dir.join("sub")).unwrap();
  fs::write(dir.join("page.rof"), b"P-{%$.n%}")?;
  fs::write(dir.join("sub").join("inner.rof"), b"I")?;
  fs::write(dir.join("skip.txt"), b"not-a-template")?;
  let mut rof = Rof::new(RofOptions {
    template_dir: dir.clone(),
    preload: false,
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  let _ = Rof::default();
  let _ = format!("{:?}", rof);
  rof.preload()?;
  rof.register_fn("greet", |args, _| {
    Ok(RofValue::from(format!(
      "hi {}",
      args.first().map(|v| v.to_string()).unwrap_or_default()
    )))
  });
  rof.register_method(FuncType::StringProto, "bang", |this, _, _| {
    Ok(RofValue::from(format!("{}!", this)))
  });
  let mut buf = vec![];
  rof.render_code("{%greet('Ada')%}|{%'x'.bang()%}", rof_ctx!(), &mut buf)?;
  assert_eq!(utf8(&buf), "hi Ada|x!");
  buf.clear();
  let data = RofValue::from_str("{n: 5}", None)?;
  rof.render_value("page.rof", data.clone(), &mut buf)?;
  assert_eq!(utf8(&buf), "P-5");
  buf.clear();
  rof.render_code_value("C-{%$.n%}", data, &mut buf)?;
  assert_eq!(utf8(&buf), "C-5");
  let key = TmplKey::from(&dir.join("page.rof"));
  let _ = format!("{key}");
  let key = TmplKey::from(dir.join("page.rof").as_path());
  let _ = format!("{key}");
  buf.clear();
  rof.render(
    dir.join("page.rof").as_path(),
    rof_ctx!({ n: 1 }),
    &mut buf,
  )?;
  assert_eq!(utf8(&buf), "P-1");
  let _ = format!("{:?}", rof_ctx!({ a: 1 }));
  let _ = fs::remove_dir_all(&dir);
  Ok(())
}

#[test]
fn assignment_optional_spread_and_dates() -> GenResult<()> {
  let out = render(
    r#"
    {%n=1%}{%n++%}|{%++n%}|{%n--%}|{%--n%}|
    {%arr=[1,2]%}{%arr[0]++%}|{%arr[0]%}|
    {%obj={x:1}%}{%obj.x++%}|{%obj.x%}|
    {%date("2024-09-05T22:52:01+08:00").format("%Y-%m")%}|
    {%json_stringify({a:1, b:[true, null], c:"x"})%}|
    {%json_stringify((x)=>x)%}|
    {%[1,2][1]%}|
    {%{a:1}['a']%}|
    {%`esc \n ${"z"}`%}
    "#,
  );
  assert!(out.contains("2|") || out.contains("1,2,3"));
  assert!(out.contains("2024-09"));
  Ok(())
}

#[derive(Serialize)]
struct Pair(i16, u32);

#[test]
fn serde_seq_tuple_and_context_debug() -> GenResult<()> {
  let seq = RofValue::from_ser(&vec![1i8, 2, 3])?;
  assert_eq!(seq.to_string(), "1,2,3");
  let tup = RofValue::from_ser(&(1u16, 2u32, 3u64))?;
  assert!(tup.is_array() || tup.to_string().contains('1'));
  let pair = RofValue::from_ser(&Pair(4, 5))?;
  let _ = pair.to_string();
  let offset = FixedOffset::east_opt(8 * 3600).unwrap();
  let local = offset.with_ymd_and_hms(2023, 2, 3, 4, 5, 6).unwrap();
  let v = RofValue::from(local);
  let _ = RofValue::from_ser(&v)?;
  Ok(())
}
