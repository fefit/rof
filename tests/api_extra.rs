use rof::{
  error::{TemplateError, ValueSerializeError},
  func::FuncType,
  rof_ctx,
  types::{into_range, CodeRegion, GenResult},
  value::{RofStr, RofValue},
  AutoEscape, Rof, RofContext, RofOptions, TemplateOptions, TmplKey,
};
use serde::Serialize;
use std::{
  collections::{BTreeMap, HashMap},
  fs,
  path::PathBuf,
  sync::Arc,
  time::{SystemTime, UNIX_EPOCH},
};

fn buf_to_string(buf: &[u8]) -> &str {
  std::str::from_utf8(buf).unwrap()
}

fn unique_dir() -> PathBuf {
  let nanos = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap()
    .as_nanos();
  let dir = std::env::temp_dir().join(format!("rof-api-{}-{}", std::process::id(), nanos));
  fs::create_dir_all(&dir).unwrap();
  dir
}

fn render_err(code: &str) -> anyhow::Error {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(code, rof_ctx!(), &mut buf).unwrap_err()
}

#[test]
fn types_and_keys() {
  let range = into_range(&(1, 4));
  assert_eq!(range, 1..4);
  let region = CodeRegion::from(&(2, 5)) + CodeRegion(1, 1);
  assert_eq!(format!("{:?}", region), "[line:3,col:6]");
  assert_eq!(TmplKey::from("page").to_string(), "[code template]page");
  assert_eq!(
    TmplKey::from(PathBuf::from("a.rof")).to_string(),
    "[file template]a.rof"
  );
  let _ = format!("{:?}", Rof::default());
  let opts = TemplateOptions::new().auto_escape(AutoEscape::Html);
  assert_eq!(opts.auto_escape, Some(AutoEscape::Html));
}

#[test]
fn rof_str_helpers() {
  let a = RofStr::from("hello");
  let b = RofStr::from(String::from("hello"));
  assert_eq!(a, b);
  assert_eq!(a, "hello");
  assert_eq!(a, "hello");
  assert!(a.as_str() < "world");
  assert_eq!(a.concat("!").as_str(), "hello!");
  assert_eq!(a.concat("").as_str(), "hello");
  let empty = RofStr::from("");
  assert_eq!(empty.concat("x").as_str(), "x");
  let long = "abcdefghijklmnopqrstuvwxyz012345".to_string();
  let s = RofStr::from(long.clone());
  assert_eq!(s.as_str(), long);
  let from_arc = RofStr::from(Arc::<str>::from("abc"));
  assert_eq!(from_arc.as_str(), "abc");
  let _: String = s.clone().into();
  let _: Arc<str> = s.into();
}

#[test]
fn context_from_str_and_ser() -> GenResult<()> {
  #[derive(Serialize)]
  struct Person {
    name: &'static str,
    age: u8,
  }
  let ctx = RofContext::from_ser(&Person {
    name: "Ada",
    age: 36,
  })?;
  assert_eq!(ctx.data().to_string(), "[object Object]");
  let ctx = RofContext::from_str("{ name: 'Ada', age: 1 + 2 }", None)?;
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code("{%$.name%}-{%$.age%}", ctx, &mut buf)?;
  assert_eq!(buf_to_string(&buf), "Ada-3");
  let mut parent = rof_ctx!({ x: 10 });
  let value = RofValue::from_str("$.x * 2", Some(&mut parent))?;
  assert_eq!(value.to_string(), "20");
  Ok(())
}

#[test]
fn add_file_template_and_missing_file() -> GenResult<()> {
  let dir = unique_dir();
  fs::write(dir.join("page.rof"), b"file:{%$.n%}")?;
  let mut rof = Rof::new(RofOptions {
    template_dir: dir.clone(),
    ..Default::default()
  });
  rof.add_file_template("page.rof")?;
  let mut buf = vec![];
  rof.render("page.rof", rof_ctx!({ n: 9 }), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "file:9");
  let err = rof
    .render("missing.rof", rof_ctx!(), &mut buf)
    .unwrap_err();
  assert!(err.to_string().contains("can't open") || format!("{err:?}").contains("OpenTemplateFail"));
  let _ = fs::remove_dir_all(&dir);
  Ok(())
}

#[cfg(feature = "dev")]
#[test]
fn watch_is_idempotent() -> GenResult<()> {
  let dir = unique_dir();
  fs::write(dir.join("page.rof"), b"one")?;
  let mut rof = Rof::new(RofOptions {
    template_dir: dir.clone(),
    ..Default::default()
  });
  let options = rof::WatchOptions::builder()
    .add_exclude("*.tmp")
    .add_exclude("scratch/*")
    .build();
  rof.watch(&options)?;
  rof.watch(&rof::WatchOptions::default())?;
  let mut buf = vec![];
  rof.render("page.rof", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "one");
  let _ = fs::remove_dir_all(&dir);
  Ok(())
}

#[test]
fn discover_and_date_method() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof.discover();
  rof.register_method(FuncType::DateProto, "year", |this, _, _| {
    Ok(RofValue::from(this.to_string()))
  });
  let mut buf = vec![];
  rof.render_code("{%date(0, 'utc').now() > 0%}|{%typeof(date(0, 'utc').year())%}", rof_ctx!(), &mut buf)?;
  assert!(buf_to_string(&buf).starts_with("false|"));
  Ok(())
}

fn assert_err_contains(code: &str, needle: &str) {
  let msg = render_err(code).to_string();
  assert!(
    msg.contains(needle),
    "{} => {} (expected {:?})",
    code,
    msg,
    needle
  );
}

#[test]
fn syntax_and_runtime_errors() {
  assert!(render_err("{%%}").downcast_ref::<TemplateError>().is_some());
  assert_err_contains("{%* unclosed", "unclosed comment");
  assert_err_contains("{%* comment", "unclosed comment");
  assert_err_contains("{%raw%}no end", "unmatched raw");
  assert_err_contains("{%/if%}", "end block");
  assert_err_contains("{%/zzz%}", "unknown end block");
  assert_err_contains("{%break%}", "for");
  assert_err_contains("{%continue%}", "for");
  assert_err_contains("{%elseif(true)%}x{%/if%}", "if");
  assert_err_contains("{%1()%}", "function");
  assert_err_contains("{%undefined.a = 1%}", "undefined");
  assert_err_contains("{%null.a()%}", "function");
  assert_err_contains("{%include()%}", "include");
  assert_err_contains("{%include(1)%}", "include");
  assert_err_contains("{%[1].map()%}", "function");
  assert_err_contains("{%[1].map(1)%}", "function");
  assert_err_contains("{%'ab'.match()%}", "regexp");
  assert_err_contains("{%date(0).format()%}", "format");
  assert_err_contains("{%re()%}", "pattern");
  assert_err_contains("{%object_keys()%}", "object");
  assert_err_contains("{%object_values()%}", "object");
  assert_err_contains("{%object_parse()%}", "object_parse");
  assert_err_contains("{%'x'.repeat(-1)%}", "repeat");
}

#[test]
fn include_as_expression_and_assign() -> GenResult<()> {
  let mut rof = Rof::new(RofOptions {
    allow_dynamic_include: true,
    ..Default::default()
  });
  rof
    .add_template("child", "C-{%$.n%}")?
    .add_template_with(
      "html_child",
      "<b>{%$.n%}</b>",
      TemplateOptions::new().auto_escape(AutoEscape::Html),
    )?;
  let mut buf = vec![];
  rof.render_code(
    r#"{%n="child"%}{%include(n, { n: 1 })%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "C-1");
  buf.clear();
  rof.render_code(r#"{%h = include("child", { n: 2 })%}[{%h%}]"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "[C-2]");
  buf.clear();
  rof.render_code(
    r#"{%h = include("html_child", { n: "<" })%}{%h%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "<b>&lt;</b>");
  Ok(())
}

#[test]
fn extra_methods_and_globals() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(
    r##"
    {%default(null, undefined, 3)%}|
    {%typeof()%}|
    {%json_stringify()%}|
    {%safe()%}|
    {%[3,1,2].toReversed().join(',')%}|
    {%"abc".codePointAt(1)%}|
    {%"a|b|c".split(re('\\|')).join('-')%}|
    {%"abc".split()[0]%}|
    {%"abc".replace()%}|
    {%"a".repeat()%}|
    {%"ab".slice()%}|
    {%"x".includes()%}|
    {%typeof((a)=>a)%}|
    {%1 && 2%}|
    {%0 || 4%}|
    {%null ?? 8%}|
    {%undefined ?? 9%}|
    {%5 & 3%}|
    {%5 | 2%}|
    {%5 ^ 1%}|
    {%1 << 3%}|
    {%8 >> 2%}|
    {%~0%}|
    {%!0%}|
    {%+"3"%}|
    {%-4%}|
    {%2 ** 3%}|
    {%7 % 4%}|
    {%1.5 + 2%}|
    {%$.a?.b%}|
    {%true === 1%}|
    {%true == 1%}|
    {%"2" != 3%}
    "##,
    rof_ctx!({ a: null }),
    &mut buf,
  )?;
  let out = buf_to_string(&buf);
  assert!(out.contains("3|"));
  assert!(out.contains("undefined|"));
  assert!(out.contains("2,1,3|"));
  assert!(out.contains("98|"));
  assert!(out.contains("a-b-c|"));
  assert!(out.contains("function|"));
  assert!(out.contains("8|"));
  assert!(out.contains("9|"));
  assert!(out.contains("true"));
  Ok(())
}

#[test]
fn object_for_in_and_else_chain() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(
    r#"{%for((v,k,i) in {a:1,b:2})%}{%i%}:{%k%}={%v%};{%/for%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "0:a=1;1:b=2;");
  buf.clear();
  rof.render_code(
    r#"{%if(false)%}a{%elseif(false)%}b{%else%}c{%/if%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "c");
  buf.clear();
  rof.render_code(
    r#"{%for(x in [1,2,3])%}{%if(x===2)%}{%continue%}{%/if%}{%if(x===3)%}{%break%}{%/if%}{%x%},{%/for%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "1,");
  Ok(())
}

#[test]
fn relative_file_options_and_debug() -> GenResult<()> {
  let dir = unique_dir();
  fs::create_dir_all(dir.join("sub")).unwrap();
  fs::write(dir.join("sub").join("inner.rof"), b"inner")?;
  let mut rof = Rof::new(RofOptions {
    template_dir: dir.clone(),
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  rof.add_file_template_with(
    dir.join("sub").join("inner.rof"),
    TemplateOptions::new().auto_escape(AutoEscape::None),
  )?;
  let mut buf = vec![];
  rof.render(dir.join("sub").join("inner.rof"), rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "inner");
  let _ = format!("{:?}", FuncType::StringProto);
  let _ = fs::remove_dir_all(&dir);
  Ok(())
}

#[derive(Serialize)]
struct UnitStruct;

#[derive(Serialize)]
struct Newtype(i32);

#[derive(Serialize)]
struct TupleStruct(i32, &'static str);

#[derive(Serialize)]
enum SerEnum {
  Unit,
  New(u8),
  Tup(i32, bool),
  Rec { z: i32 },
}

struct AsBytes<'a>(&'a [u8]);
impl Serialize for AsBytes<'_> {
  fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_bytes(self.0)
  }
}

#[derive(Serialize)]
struct SerPayload {
  unit: UnitStruct,
  newtype: Newtype,
  tuple: TupleStruct,
  e_unit: SerEnum,
  e_new: SerEnum,
  e_tup: SerEnum,
  e_rec: SerEnum,
  none: Option<i32>,
  some: Option<i32>,
  map: HashMap<String, i32>,
  ch: char,
}

#[test]
fn serde_value_shapes() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  let payload = SerPayload {
    unit: UnitStruct,
    newtype: Newtype(3),
    tuple: TupleStruct(1, "a"),
    e_unit: SerEnum::Unit,
    e_new: SerEnum::New(2),
    e_tup: SerEnum::Tup(4, true),
    e_rec: SerEnum::Rec { z: 5 },
    none: None,
    some: Some(8),
    map: HashMap::from([("k".into(), 1)]),
    ch: 'x',
  };
  let ctx = RofContext::from_ser(&payload)?;
  rof.render_code(
    "{%$.newtype%}|{%$.tuple.join(',')%}|{%$.e_unit%}|{%$.e_new.New%}|{%$.e_rec.Rec.z%}|{%typeof($.none)%}|{%$.some%}|{%$.ch%}|{%$.map.k%}",
    ctx,
    &mut buf,
  )?;
  let out = buf_to_string(&buf);
  assert!(out.contains("3|"));
  assert!(out.contains("8"));
  assert!(out.contains("x"));
  assert!(out.contains("|1"));
  let bytes = RofValue::from_ser(&AsBytes(b"hi")).unwrap();
  assert_eq!(bytes.to_string(), "hi");
  let map: HashMap<String, i32> = HashMap::from([("a".into(), 1)]);
  assert!(RofValue::from_ser(&map).unwrap().is_true());
  let btree: BTreeMap<String, i32> = BTreeMap::from([("b".into(), 2)]);
  assert!(RofValue::from_ser(&btree).unwrap().is_true());
  let bad: HashMap<i32, i32> = HashMap::from([(1, 2)]);
  assert!(matches!(
    RofValue::from_ser(&bad),
    Err(ValueSerializeError::InvalidObjectKey | ValueSerializeError::Serialize(_))
  ));
  Ok(())
}

#[test]
fn object_for_in_yields_insertion_order() {
  let mut rof = Rof::new(Default::default());
  rof
    .add_template("keys", "{%for((v, k) in $)%}{%k%}{%/for%}")
    .unwrap();
  let mut buf = Vec::new();
  rof
    .render("keys", rof_ctx!({ z: 1, a: 2, m: 3 }), &mut buf)
    .unwrap();
  assert_eq!(buf_to_string(&buf), "zam");
  buf.clear();
  rof
    .render_code(
      r#"{%for((v,k) in {b:1, a:2, "10":3})%}{%k%}{%/for%}"#,
      rof_ctx!(),
      &mut buf,
    )
    .unwrap();
  assert_eq!(buf_to_string(&buf), "ba10");
}
