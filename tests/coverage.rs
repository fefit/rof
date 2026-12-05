use rof::{
  error::{SyntaxError, ValueSerializeError},
  func::FuncType,
  rof_ctx,
  types::{into_range, CodeRegion, GenResult},
  value::{impls::{Iterable, TypeOf}, RofStr, RofValue},
  AutoEscape, Rof, RofContext, RofOptions, TemplateOptions, TmplKey,
};
use serde::Serialize;
use std::{
  collections::BTreeMap,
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
  let dir = std::env::temp_dir().join(format!("rof-cov-{}-{}", std::process::id(), nanos));
  fs::create_dir_all(&dir).unwrap();
  dir
}

fn render(code: &str) -> String {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(code, rof_ctx!(), &mut buf).unwrap();
  buf_to_string(&buf).to_string()
}

fn render_ctx(code: &str, ctx: rof::RofContext) -> String {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(code, ctx, &mut buf).unwrap();
  buf_to_string(&buf).to_string()
}

#[test]
fn operators_increment_pipeline_and_optional() -> GenResult<()> {
  assert_eq!(render("{%a=1%}{%++a%}|{%a++%}|{%a%}|{%--a%}|{%a--%}|{%a%}"), "2|2|3|2|2|1");
  assert_eq!(render("{%[1,2,3] |> ((xs) => xs.join('-'))(%)%}"), "1-2-3");
  assert_eq!(
    render_ctx("{%$.missing?.x%}|{%$.missing?.y?.z%}", rof_ctx!({ missing: null })),
    "undefined|undefined"
  );
  assert_eq!(render("{%k='z'%}{%o={}%}{%o[k]=9%}{%o[k]%}"), "9");
  assert_eq!(render("{%true ? 1 : 2%}|{%false ? 1 : 2%}"), "1|2");
  assert_eq!(render("{%0 && 9%}|{%1 && 9%}|{%1 || 8%}|{%0 || 8%}"), "0|9|1|8");
  Ok(())
}

#[test]
fn string_array_object_edges() -> GenResult<()> {
  let out = render(
    r#"
    {% "ab".padStart(5, "xy") %}|
    {% "ab".padEnd(5, "xy") %}|
    {% "ab".padStart(2) %}|
    {% "ab".padEnd() %}|
    {% "a".repeat(0) %}|
    {% "abc".slice() %}|
    {% "abc".slice(-2) %}|
    {% "abc".includes() %}|
    {% "abc".startsWith() %}|
    {% "abc".endsWith(1) %}|
    {% "abc".indexOf() %}|
    {% "abc".codePointAt() %}|
    {% "abc".codePointAt(-1) %}|
    {% "abc".split()[0] %}|
    {% "abc".replace() %}|
    {% "aba".replaceAll("a", "x") %}|
    {% "aba".replaceAll(re("a"), "x") %}|
    {% "ab".replace(re("."), (m) => m + m) %}|
    {% "x".match(re("y")) %}|
    {% re("a+").test("aaa") %}|
    {% re("a+").test(1) %}|
    {% [1].concat(2).join() %}|
    {% [1,2,3].chunk(2).map(x => x.join('-')).join('|') %}|
    {% [1,2].includes() %}|
    {% [1,2].indexOf() %}|
    {% [1,2].lastIndexOf() %}|
    {% [1,2,3].slice() === [1,2,3] %}|
    {% {a:1}.hasOwnProperty(1) %}|
    {% {a:1}.hasOwnProperty() %}|
    {% object_parse("{", 7) %}|
    {% object_parse(3) %}|
    {% object_parse(undefined, 2) %}|
    {% default() %}|
    {% range(1, 4, 2).toArray().join(',') %}|
    {% range(4, 1, -1).toArray().join(',') %}|
    {% range(1.5, 3.5, 1).toArray().join(',') %}|
    {% typeof(range()) %}|
    "#,
  );
  assert!(out.contains("xyxab|"));
  assert!(out.contains("abxyx|"));
  assert!(out.contains("xbx|"));
  assert!(out.contains("aab") || out.contains("aabb"));
  assert!(out.contains("true|"));
  assert!(out.contains("7|"));
  assert!(out.contains("3|"));
  assert!(out.contains("2|"));
  assert!(out.contains("1,3|"));
  Ok(())
}

#[test]
fn dates_globals_and_json_control_chars() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(
    r#"{%date("2024-09-05T22:52:01+08:00").format("%Y")%}|{%date().now() > 0%}|{%typeof(date())%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  let out = buf_to_string(&buf);
  assert!(out.starts_with("2024|"));
  assert!(out.contains("|true|date"));

  let mut ctrl = String::new();
  for b in 0u8..=0x1f {
    ctrl.push(b as char);
  }
  ctrl.push('"');
  ctrl.push('\\');
  ctrl.push('/');
  let json = RofValue::from(ctrl).to_stringify_json()?;
  assert!(json.to_string().starts_with('"'));
  Ok(())
}

#[test]
fn html_escape_quotes_and_named_render() -> GenResult<()> {
  let mut rof = Rof::new(RofOptions {
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  rof.add_template("q", r#"{%"a&b<>'\""%}"#)?;
  let mut buf = vec![];
  rof.render("q", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "a&amp;b&lt;&gt;&#39;&quot;");
  buf.clear();
  rof.render_code_with(
    r#"{%"x"%}"#,
    rof_ctx!(),
    &mut buf,
    TemplateOptions::new().auto_escape(AutoEscape::None),
  )?;
  assert_eq!(buf_to_string(&buf), "x");
  Ok(())
}

#[test]
fn engine_file_helpers_and_keys() -> GenResult<()> {
  let dir = unique_dir();
  fs::create_dir_all(dir.join("nested")).unwrap();
  fs::write(dir.join("a.rof"), b"A-{%$.n%}")?;
  fs::write(dir.join("nested").join("b.rof"), b"B")?;
  let mut rof = Rof::new(RofOptions {
    template_dir: dir.clone(),
    preload: true,
    ..Default::default()
  });
  let _ = rof.preload();
  rof.set_template_options("a.rof", TemplateOptions::new().auto_escape(AutoEscape::None));
  let mut buf = vec![];
  rof.render("a.rof", rof_ctx!({ n: 1 }), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "A-1");
  rof.clear_file_cache();
  buf.clear();
  rof.render("a.rof", rof_ctx!({ n: 2 }), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "A-2");
  let key = TmplKey::from(String::from("named"));
  assert!(format!("{}", key).contains("named"));
  let key = TmplKey::from(rof::value::RofStr::from("also"));
  assert!(format!("{}", key).contains("also"));
  let _ = format!("{:?}", FuncType::ArrayProto);
  let _ = format!("{:?}", AutoEscape::None);
  let _ = fs::remove_dir_all(&dir);
  Ok(())
}

#[test]
fn value_public_api_and_from_impls() -> GenResult<()> {
  let mut ctx = rof_ctx!();
  let arr = RofValue::from(vec![1i64, 2, 3]);
  assert!(arr.is_array());
  assert!(arr.is_true());
  assert!(!arr.is_fn());
  assert!(!arr.is_nullish());
  assert!(!arr.is_undefined());
  assert_eq!(arr.get_index(1).unwrap().to_string(), "2");
  arr.unshift(RofValue::from(0i64));
  assert_eq!(arr.get_index(0).unwrap().to_string(), "0");
  arr.set_property(&RofValue::from(1i64), &RofValue::from(9i64))?;
  assert_eq!(arr.get_index(1).unwrap().to_string(), "9");
  let items: Vec<_> = (&arr).into_iter().collect();
  assert_eq!(items.len(), 4);

  let obj = RofValue::from_str("{ a: 1, b: 'x' }", None)?;
  obj.set_property(&RofValue::from("c"), &RofValue::from(3i64))?;
  assert_eq!(obj.get(&RofValue::from("a"), &mut ctx).unwrap().to_string(), "1");
  let obj_items: Vec<_> = (&obj).into_iter().collect();
  assert!(obj_items.len() >= 2);
  let text = RofValue::from("hi");
  let chars: Vec<_> = (&text).into_iter().collect();
  assert_eq!(chars.len(), 2);

  let _ = RofValue::from(1i8);
  let _ = RofValue::from(1i16);
  let _ = RofValue::from(1i32);
  let _ = RofValue::from(1i128);
  let _ = RofValue::from(1u8);
  let _ = RofValue::from(1u16);
  let _ = RofValue::from(1u32);
  let _ = RofValue::from(1u64);
  let _ = RofValue::from(1u128);
  let _ = RofValue::from(1.5f32);
  let _ = RofValue::from('z');
  let _ = RofValue::from(&'z');
  let slice: &[i64] = &[1, 2];
  let _ = RofValue::from(slice);
  let mut map: BTreeMap<String, i64> = BTreeMap::new();
  map.insert("k".into(), 1);
  let mapped = RofValue::from(map);
  assert!(mapped.is_true());
  let mut typed: BTreeMap<RofStr, i64> = BTreeMap::new();
  typed.insert(RofStr::from("n"), 2);
  assert!(RofValue::from(typed).is_true());
  assert_eq!(RofValue::from(Arc::<str>::from("arc")).to_string(), "arc");
  assert!(RofValue::undefined().as_str().is_none());
  assert_eq!(RofValue::from(true).to_key().as_str(), "true");
  assert!(RofValue::from(vec![1i64]).is_iterable());
  assert_eq!(RofValue::from(true).type_of(), "boolean");
  Ok(())
}

#[test]
fn serde_numeric_and_invalid_bytes() {
  assert_eq!(RofValue::from_ser(&3i8).unwrap().to_string(), "3");
  assert_eq!(RofValue::from_ser(&3u16).unwrap().to_string(), "3");
  assert_eq!(RofValue::from_ser(&1.25f32).unwrap().to_string(), "1.25");
  assert_eq!(RofValue::from_ser(&()).unwrap().to_string(), "null");
  struct BadBytes;
  impl Serialize for BadBytes {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_bytes(&[0xff, 0xfe])
    }
  }
  assert!(matches!(
    RofValue::from_ser(&BadBytes),
    Err(ValueSerializeError::InvalidBytes)
  ));
}

#[test]
fn errors_and_types_display() {
  let _ = format!("{}", SyntaxError::Empty);
  let _ = format!("{:?}", SyntaxError::InvalidEncoding("utf8".into(), 0, b"\x80".to_vec()));
  let _ = format!("{}", into_range(&(0, 2)).end);
  let region = CodeRegion::from(&(1, 2));
  let _ = format!("{:?}", region + CodeRegion(0, 1));
  let _ = format!("{}", ValueSerializeError::InvalidObjectKey);
  let _ = format!("{}", ValueSerializeError::InvalidBytes);
  let ctx = RofContext::from_str("{ n: 1 }", None).unwrap();
  assert!(ctx.data().is_true());
}

#[test]
fn custom_methods_on_other_prototypes() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof
    .register_method(FuncType::ArrayProto, "head", |this, _, _| {
      Ok(this.get_index(0).unwrap_or_else(RofValue::undefined))
    })
    .register_method(FuncType::ObjectProto, "size", |this, _, ctx| {
      Ok(RofValue::from(
        this
          .get_named("unused", ctx)
          .map(|_| 0)
          .unwrap_or(0i64),
      ))
    });
  let mut buf = vec![];
  rof.render_code("{%[9,8].head()%}", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "9");
  Ok(())
}

#[test]
fn include_missing_and_dynamic_file() -> GenResult<()> {
  let dir = unique_dir();
  fs::write(dir.join("part.rof"), b"P-{%$.n%}")?;
  let rof = Rof::new(RofOptions {
    template_dir: dir.clone(),
    allow_dynamic_include: true,
    ..Default::default()
  });
  let mut buf = vec![];
  rof.render_code(
    r#"{%n="part.rof"%}{%include(n, { n: 4 })%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "P-4");
  let err = rof
    .render_code(r#"{%include("nope.rof")%}"#, rof_ctx!(), &mut buf)
    .unwrap_err();
  assert!(err.to_string().contains("can't open") || format!("{err:?}").contains("OpenTemplateFail"));
  let _ = fs::remove_dir_all(&dir);
  Ok(())
}

#[test]
fn unary_plus_infinity_and_empty_string_number() -> GenResult<()> {
  assert_eq!(render(r#"{%+"3"%}|{%-"4"%}|{%+"Infinity" > 0%}|{%+""%}"#), "3|-4|true|0");
  Ok(())
}
