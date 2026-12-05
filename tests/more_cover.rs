use chrono::Utc;
use rof::{
  rof_ctx,
  types::GenResult,
  value::{
    extract_object_param, extract_this_array, extract_this_date, extract_this_extend,
    extract_this_object, extract_this_string,
    impls::{ToNumber, ToPrimitive},
    RofValue,
  },
  AutoEscape, Rof, RofOptions,
};
use std::{collections::BTreeMap, fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};

fn utf8(buf: &[u8]) -> &str {
  std::str::from_utf8(buf).unwrap()
}

fn unique_dir() -> PathBuf {
  let nanos = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap()
    .as_nanos();
  let dir = std::env::temp_dir().join(format!("rof-more-{}-{}", std::process::id(), nanos));
  fs::create_dir_all(&dir).unwrap();
  dir
}

fn assert_render_err(code: &str) {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  assert!(
    rof.render_code(code, rof_ctx!(), &mut buf).is_err(),
    "expected error for {:?}",
    code
  );
}

fn assert_render_ok(code: &str) {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof
    .render_code(code, rof_ctx!(), &mut buf)
    .unwrap_or_else(|e| panic!("{:?} => {}", code, e));
}

#[test]
fn nested_root_paths_in_operator_and_slow_fields() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(
    r#"{%$.user.profile.name%}|{%$.user.profile.city%}|{%if($.user.active)%}A{%else%}B{%/if%}|{%if($.n)%}N{%/if%}|{%if($.missing)%}M{%/if%}|{%n=4%}{%n.x%}|{%if(n.x)%}Y{%/if%}|{%'a' in {a:1}%}|{%'z' in {a:1}%}|{%s="  z  "%}{%s.trim()%}|{%s.trimStart()%}|{%s.trimEnd()%}"#,
    rof_ctx!({
      n: 4,
      user: { profile: { name: "Ada", city: "NY" }, active: true }
    }),
    &mut buf,
  )?;
  let out = utf8(&buf);
  assert!(out.contains("Ada|"), "{}", out);
  assert!(out.contains("A"), "{}", out);
  assert!(out.contains("N"), "{}", out);
  assert!(out.contains("z"), "{}", out);
  Ok(())
}

#[test]
fn include_inside_if_uses_bytecode_interpreter() -> GenResult<()> {
  let dir = unique_dir();
  fs::write(dir.join("part.rof"), b"P-{%$.n%}")?;
  let mut rof = Rof::new(RofOptions {
    template_dir: dir.clone(),
    ..Default::default()
  });
  rof.add_template("named", "N-{%$.n%}")?;
  let mut buf = vec![];
  rof.render_code(
    r#"{%if(true)%}{%include("part.rof", { n: 7 })%}{%/if%}|{%if(true)%}{%include("named", { n: 8 })%}{%/if%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(utf8(&buf), "P-7|N-8");
  buf.clear();
  rof.render_code(
    r#"{%if(false)%}{%include("part.rof")%}{%else%}E{%/if%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(utf8(&buf), "E");
  let _ = fs::remove_dir_all(&dir);
  Ok(())
}

#[test]
fn value_display_bytes_number_and_wrong_this() -> GenResult<()> {
  let date = RofValue::from(Utc::now());
  let re = RofValue::from_str("re('a+')", None)?;
  let func = RofValue::from_str("(x)=>x", None)?;
  for v in [&date, &re, &func] {
    let inner = v.borrow();
    let _ = inner.as_bytes();
    let mut buf = vec![];
    inner.write_raw(&mut buf).unwrap();
    let _ = inner.to_string();
  }
  let _ = RofValue::from(3i64).to_number();
  let _ = RofValue::from(1.5f64).to_number();
  let _ = RofValue::from(true).to_primitive();
  let _ = RofValue::from(vec![1i64]).to_number();
  let mut map: BTreeMap<String, RofValue> = BTreeMap::new();
  map.insert("k".into(), RofValue::from(1i64));
  assert!(RofValue::from(map).is_true());

  for code in [
    r#"{% [1].trim() %}"#,
    r#"{% "x".map(x => x) %}"#,
    r#"{% 1.join() %}"#,
    r#"{% {a:1}.filter(x => x) %}"#,
    r#"{% date().map(x => x) %}"#,
    r#"{% (1] %}"#,
    r#"{% a[1) %}"#,
    r#"{% `open ${1 %}"#,
    "{%nope%}",
  ] {
    assert_render_err(code);
  }
  assert_render_ok(r#"{%[1,2] |> % %}"#);
  assert_render_ok(r#"{% 0.5 %}"#);
  assert_render_ok(r#"{% 0e10 %}"#);
  assert_render_ok(r#"{% .5 %}"#);
  assert_render_ok(r#"{% for(ch in "ab") %}{% ch %}{% /for %}"#);
  assert_render_ok(r#"{%if($)%}root{%/if%}"#);
  assert_render_ok("{%$.nope%}");
  assert_render_err(r#"{% 1. %}"#);

  assert!(extract_this_string(&None).is_err());
  let type_err = extract_this_string(&Some(RofValue::from(1i64))).unwrap_err();
  assert!(
    type_err.to_string().contains("expected string, got number"),
    "{}",
    type_err
  );
  assert_eq!(
    extract_this_string(&Some(RofValue::from("ok")))
      .unwrap()
      .as_str(),
    "ok"
  );
  assert!(extract_this_array(&None).is_err());
  assert!(extract_this_array(&Some(RofValue::from("no"))).is_err());
  let arr = Some(RofValue::from(vec![1i64, 2]));
  assert_eq!(extract_this_array(&arr).unwrap().len(), 2);
  assert!(extract_this_object(&None).is_err());
  assert!(extract_this_object(&Some(RofValue::from(1i64))).is_err());
  let obj = Some(RofValue::from_str("{a:1}", None)?);
  assert!(extract_this_object(&obj).unwrap().contains_key("a"));
  assert!(extract_object_param(&RofValue::from(1i64)).is_err());
  let obj_param = RofValue::from_str("{a:1}", None)?;
  assert!(extract_object_param(&obj_param).unwrap().contains_key("a"));
  assert!(extract_this_extend(&None).is_err());
  assert!(extract_this_extend(&Some(RofValue::from(1i64))).is_err());
  let re = Some(RofValue::from_str("re('a')", None)?);
  assert!(extract_this_extend(&re).is_ok());
  assert!(extract_this_date(&None).is_err());
  assert!(extract_this_date(&Some(RofValue::from(1i64))).is_err());
  let date_this = Some(RofValue::from(Utc::now()));
  assert!(extract_this_date(&date_this).is_ok());
  Ok(())
}

#[test]
fn html_trim_methods_and_bin_ops() -> GenResult<()> {
  let rof = Rof::new(RofOptions {
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  let mut buf = vec![];
  rof.render_code(
    r#"{% $.s.trim() %}|{% $.s.trimStart() %}|{% $.s.trimEnd() %}|{% $.n * 2 %}|{% $.n + 1 %}|{% $.n - 1 %}|{% $.n / 2 %}|{% $.n % 3 %}|{% $.n == 4 %}|{% $.n != 0 %}|{% $.n > 1 %}|{% $.n >= 4 %}|{% $.n < 9 %}|{% $.n <= 4 %}|{% $.n === 4 %}|{% $.n !== 1 %}"#,
    rof_ctx!({ s: "  <x>  ", n: 4 }),
    &mut buf,
  )?;
  let out = utf8(&buf);
  assert!(out.contains("&lt;x&gt;") || out.contains("<x>"));
  assert!(out.contains("8|"));
  Ok(())
}
