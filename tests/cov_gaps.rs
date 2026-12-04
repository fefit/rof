//! Hits remaining uncovered branches in builtins, extend values, and RofStr.

use regex::Regex;
use rof::{
  context::RofContext,
  escape::write_html_escaped,
  func::{
    builtin::builtin_funcs, date::date_proto_funcs, global::global_funcs, string::string_proto_funcs,
  },
  rof_ctx,
  types::GenResult,
  value::{
    extend::{ForRange, RegExp, SafeOutput},
    extract_object_param, extract_this_array, extract_this_date, extract_this_extend,
    extract_this_object, extract_this_string,
    impls::{Iterable, StrictEq, ToNumber, ToPrimitive, TypeOf},
    Function, RofStr, RofValue, Value,
  },
  AutoEscape, Rof, RofOptions, TemplateOptions,
};
use std::{
  collections::HashSet,
  convert::TryFrom,
  hash::{Hash, Hasher},
  ops::Deref,
  rc::Rc,
  sync::Arc,
};

fn render(code: &str) -> String {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  match rof.render_code(code, rof_ctx!(), &mut buf) {
    Ok(()) => String::from_utf8(buf).unwrap(),
    Err(e) => format!("ERR:{e}"),
  }
}

fn render_ok(code: &str) -> String {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(code, rof_ctx!(), &mut buf).unwrap();
  String::from_utf8(buf).unwrap()
}

#[test]
fn builtin_if_for_include_edges() {
  let fns = builtin_funcs();
  let mut ctx = RofContext::new();
  let mut out = vec![];
  let none = None;
  let empty_if = fns.get("if").unwrap()(&none, vec![], &mut ctx, &mut out).unwrap();
  assert!(empty_if.is_false());
  let empty_elseif = fns.get("elseif").unwrap()(&none, vec![], &mut ctx, &mut out).unwrap();
  assert!(empty_elseif.is_false());
  let else_true = fns.get("else").unwrap()(&none, vec![], &mut ctx, &mut out).unwrap();
  assert!(else_true.is_true());
  let for_v = fns.get("for").unwrap()(
    &none,
    vec![RofValue::from(7i64)],
    &mut ctx,
    &mut out,
  )
  .unwrap();
  assert_eq!(for_v.to_string(), "7");
  assert!(fns.get("include").unwrap()(&none, vec![], &mut ctx, &mut out).is_err());
  assert!(fns.get("include").unwrap()(&none, vec![RofValue::from(1i64)], &mut ctx, &mut out).is_err());

  let miss = render(r#"{%x = include("rof-missing-no-such-file.rof")%}{%x%}"#);
  assert!(miss.starts_with("ERR:"));
  let no_data = render(r#"{%include("also-missing.rof")%}"#);
  assert!(no_data.starts_with("ERR:"));
}

#[test]
fn regexp_optional_group_and_test_args() {
  let out = render_ok(r#"{%"ab".match(re("(a)|(z)"))%}|{%re("a+").test(111)%}|{%re("a+").test()%}|{%typeof(re("x").nope)%}|{%typeof(re("x")[0])%}"#);
  assert!(out.contains("undefined"));
  assert!(out.contains("false"));

  let re = RegExp::try_from("a(b)?").unwrap();
  let _ = format!("{}", re);
  assert!(re.to_number().as_f64().unwrap().is_nan());
  assert_eq!(re.type_of(), "regexp");
  assert!(!re.is_iterable());
  let shared = Rc::new(Regex::new("xy").unwrap());
  let from_rc = RegExp::from(Rc::clone(&shared));
  assert!(from_rc.test("xy"));
  let v = RofValue::from(from_rc);
  assert_eq!(v.type_of(), "regexp");
}

#[test]
fn extend_wrong_this_and_safe_output() -> GenResult<()> {
  let mut ctx = RofContext::new();
  let mut out = vec![];
  assert!(extract_this_extend(&None).is_err());
  assert!(extract_this_extend(&Some(RofValue::from(1i64))).is_err());

  let re_val = RofValue::from(RegExp::try_from("z")?);
  let test_val = re_val.get(&RofValue::from("test"), &mut ctx).unwrap();
  let handle = match test_val.borrow().deref() {
    Value::Function(func) => func.handle.clone(),
    other => panic!("expected function, got {other:?}"),
  };
  let wrong_re = Function {
    this: Some(RofValue::from(ForRange::new((0.0, 2.0, 1.0)))),
    handle,
  };
  assert!(wrong_re
    .exec(vec![RofValue::from("z")], &mut ctx, &mut out)
    .is_err());

  let range_val = RofValue::from(ForRange::new((1.0, 3.0, 1.0)));
  let to_array = range_val.get(&RofValue::from("toArray"), &mut ctx).unwrap();
  let range_handle = match to_array.borrow().deref() {
    Value::Function(func) => func.handle.clone(),
    other => panic!("expected function, got {other:?}"),
  };
  let wrong_range = Function {
    this: Some(RofValue::from(RegExp::try_from("z")?)),
    handle: range_handle,
  };
  assert!(wrong_range.exec(vec![], &mut ctx, &mut out).is_err());

  let obj = RofValue::from_str("{a:1}", None)?;
  let safe = RofValue::from(SafeOutput(obj));
  assert_eq!(safe.type_of(), "object");
  assert!(!safe.is_iterable());
  assert_eq!(
    safe.get(&RofValue::from("a"), &mut ctx).unwrap().to_string(),
    "1"
  );
  Ok(())
}

#[test]
fn range_unknown_members_and_to_array() {
  let out = render_ok(r#"{%typeof(range(1,3).nope)%}|{%range(1,3)[0]%}|{%range(1,4).toArray().join(",")%}|{%range(3,0,-1).toArray().join(",")%}|{%range(1.5,3.5,0.5).toArray().join(",")%}"#);
  assert!(out.contains("undefined") || out.contains("null"));
  assert!(out.contains("1,2,3"));
  let range = ForRange::new((1.0, 3.0, 1.0));
  let _ = format!("{}", range);
  assert!(range.to_number().as_f64().unwrap().is_nan());
  let down = ForRange::new((4.0, 1.0, -1.0));
  let items: Vec<_> = down.as_iterator().unwrap().collect();
  assert_eq!(items.len(), 3);
}

#[test]
fn rof_str_intern_and_converts() {
  let empty = RofStr::from_static("");
  assert!(empty.is_empty());
  let a = RofStr::from_static("title");
  let b = RofStr::from_static("title");
  assert!(Arc::ptr_eq(a.as_arc(), b.as_arc()));
  let _ = RofStr::default();
  let s = RofStr::from("abc");
  let as_ref: &str = s.as_ref();
  assert_eq!(as_ref, "abc");
  assert_eq!(&*s, "abc");
  let owned = String::from("abc");
  let from_ref_string = RofStr::from(&owned);
  assert_eq!(from_ref_string.as_str(), "abc");
  let clone_from = RofStr::from(&s);
  assert_eq!(clone_from.as_str(), "abc");
  let interned_owned = RofStr::from(String::from("abc"));
  assert!(Arc::ptr_eq(s.as_arc(), interned_owned.as_arc()));
  assert!(RofStr::from(String::new()).is_empty());
  let empty_arc: Arc<str> = Arc::from("");
  assert!(RofStr::from(empty_arc).is_empty());
  let short_arc: Arc<str> = Arc::from("hi");
  assert_eq!(RofStr::from(short_arc).as_str(), "hi");
  let long = "x".repeat(40);
  let long_arc: Arc<str> = Arc::from(long.as_str());
  assert_eq!(RofStr::from(long_arc).len(), 40);
  let long_owned = RofStr::from("y".repeat(40));
  assert_eq!(long_owned.len(), 40);
  assert_eq!(s.concat(""), s);
  assert_eq!(RofStr::empty().concat("z").as_str(), "z");
  assert_eq!(s, "abc");
  assert_eq!(s, *"abc");
  assert!(s < RofStr::from("abd"));
  let mut set = HashSet::new();
  set.insert(s.clone());
  assert!(set.contains(&s));
  let mut hasher = std::collections::hash_map::DefaultHasher::new();
  s.hash(&mut hasher);
  let _: String = s.clone().into();
  let _: Arc<str> = s.clone().into();
}

#[test]
fn value_eq_strict_and_primitive() -> GenResult<()> {
  let obj_a = RofValue::from_str("{a:1}", None)?;
  let obj_b = RofValue::from_str("{a:1}", None)?;
  assert_eq!(obj_a, obj_a.clone());
  assert_ne!(obj_a, obj_b);
  let arr_a = RofValue::from(vec![RofValue::from(1i64)]);
  let arr_b = RofValue::from(vec![RofValue::from(1i64)]);
  assert_eq!(arr_a, arr_a.clone());
  assert_ne!(arr_a, arr_b);
  assert!(RofValue::null() == RofValue::undefined());
  assert!(RofValue::undefined() == RofValue::null());
  assert!(RofValue::undefined().strict_eq(&RofValue::undefined()));
  assert!(RofValue::null().strict_eq(&RofValue::null()));
  assert!(!RofValue::null().strict_eq(&RofValue::undefined()));
  assert!(RofValue::from(1i64).strict_eq(&RofValue::from(1.0f64)));
  assert!(RofValue::from(1.0f64).strict_eq(&RofValue::from(1i64)));
  assert!(RofValue::from(true) == RofValue::from(1i64));
  assert!(RofValue::from(1i64) == RofValue::from(true));
  assert!(RofValue::from("1") == RofValue::from(1i64));
  assert!(RofValue::from(1i64) == RofValue::from("1"));
  assert!(RofValue::from("x") != RofValue::from(1i64));
  assert!(RofValue::from(1i64) != RofValue::from("x"));
  assert!(RofValue::from(1i64) != obj_a);
  assert!(obj_a != RofValue::from(1i64));
  let _ = RofValue::from(true).to_primitive();
  let _ = RofValue::null().to_primitive();
  let _ = RofValue::undefined().to_primitive();
  let _ = arr_a.to_primitive();
  let _ = obj_a.to_primitive();
  let _ = RofValue::undefined().to_number();
  let _ = RofValue::null().to_number();
  let _ = RofValue::from(false).to_number();
  let _ = RofValue::from(true).to_number();
  let _ = RofValue::from("12").to_number();
  assert!(RofValue::from("a") < RofValue::from("b"));
  assert!(RofValue::from(1i64) < RofValue::from(2i64));
  assert!(RofValue::from(1i64) < RofValue::from(1.5f64));
  let date = render_ok("{%date(0) + 0%}|{%+date(0)%}");
  assert!(!date.is_empty());
  let re = RofValue::from(RegExp::try_from("z").unwrap());
  let _ = re.to_number();
  let _ = re.to_primitive();
  assert_eq!(re, re.clone());
  assert!(re.strict_eq(&re.clone()));
  let handle: rof::value::FuncHandle = Arc::new(|_, _, _, _| Ok(RofValue::from(1i64)));
  let func = RofValue::from(handle);
  assert!(func.strict_eq(&func.clone()));
  assert!(!func.strict_eq(&RofValue::from(1i64)));
  Ok(())
}

#[test]
fn add_non_numeric_primitives_concat() {
  let left = RofValue::from(true) + RofValue::from(false);
  assert_eq!(left.to_string(), "truefalse");
  let obj = RofValue::from_str("{a:1}", None).unwrap();
  let mixed = obj + RofValue::from(vec![RofValue::from(1i64)]);
  assert!(!mixed.to_string().is_empty());
}

#[test]
fn extract_this_wrong_types() {
  let arr = RofValue::from(vec![RofValue::from(1i64)]);
  let obj = RofValue::from_str("{a:1}", None).unwrap();
  assert!(extract_this_string(&None).is_err());
  assert!(extract_this_string(&Some(RofValue::from(1i64))).is_err());
  assert!(extract_this_array(&None).is_err());
  assert!(extract_this_array(&Some(obj.clone())).is_err());
  assert!(extract_this_array(&Some(arr.clone())).is_ok());
  assert!(extract_this_object(&None).is_err());
  assert!(extract_this_object(&Some(arr.clone())).is_err());
  assert!(extract_this_object(&Some(obj.clone())).is_ok());
  assert!(extract_this_date(&None).is_err());
  assert!(extract_this_date(&Some(arr.clone())).is_err());
  assert!(extract_this_extend(&Some(arr.clone())).is_err());
  assert!(extract_object_param(&arr).is_err());
  assert!(extract_object_param(&obj).is_ok());
}

#[test]
fn string_proto_edge_args() -> GenResult<()> {
  let fns = string_proto_funcs();
  let this = Some(RofValue::from("hello"));
  let mut ctx = RofContext::new();
  let mut out = vec![];
  let mut call = |name: &str, args: Vec<RofValue>| {
    fns.get(name).unwrap()(&this, args, &mut ctx, &mut out)
  };
  assert!(call("match", vec![]).is_err());
  assert!(call(
    "match",
    vec![RofValue::from(ForRange::new((0.0, 1.0, 1.0)))]
  )
  .is_err());
  assert_eq!(call("includes", vec![])?.to_string(), "false");
  assert_eq!(
    call("includes", vec![RofValue::from(1i64)])?.to_string(),
    "false"
  );
  assert_eq!(
    call("endsWith", vec![RofValue::from(1i64)])?.to_string(),
    "false"
  );
  assert_eq!(
    call("repeat", vec![RofValue::from(f64::NAN)])?.to_string(),
    ""
  );
  assert!(call("repeat", vec![RofValue::from(f64::INFINITY)]).is_err());
  assert_eq!(
    call("repeat", vec![RofValue::from(2.9)])?.to_string(),
    "hellohello"
  );
  assert_eq!(
    call("indexOf", vec![RofValue::from(1i64)])?.to_string(),
    "-1"
  );
  assert!(call("codePointAt", vec![RofValue::from(-1i64)])?.is_undefined());
  assert!(call("codePointAt", vec![RofValue::from(f64::NAN)])?.is_undefined());
  assert!(call("codePointAt", vec![RofValue::from(f64::INFINITY)])?.is_undefined());
  assert!(!call("codePointAt", vec![RofValue::from(1.2)])?.is_undefined());
  assert!(call("padStart", vec![RofValue::from(f64::INFINITY)]).is_err());
  let _ = call("padStart", vec![RofValue::from(f64::NAN)])?;
  let _ = call("padStart", vec![RofValue::from("z")])?;
  let _ = call("padStart", vec![RofValue::from(8i64)])?;
  let _ = call(
    "padStart",
    vec![RofValue::from(8i64), RofValue::undefined()],
  )?;
  let _ = call("padStart", vec![RofValue::from(8i64), RofValue::from(0i64)])?;
  let padded = call(
    "padStart",
    vec![RofValue::from(8i64), RofValue::from("xy")],
  )?;
  assert_eq!(padded.to_string(), "xyxhello");
  let _ = call("padStart", vec![RofValue::from(2i64)])?;
  assert!(call("padEnd", vec![RofValue::from(f64::INFINITY)]).is_err());
  let _ = call("padEnd", vec![RofValue::from(f64::NAN)])?;
  let _ = call("padEnd", vec![RofValue::from("z")])?;
  let _ = call("padEnd", vec![RofValue::from(8i64)])?;
  let _ = call("padEnd", vec![RofValue::from(8i64), RofValue::undefined()])?;
  let _ = call("padEnd", vec![RofValue::from(8i64), RofValue::from(0i64)])?;
  let _ = call("padEnd", vec![RofValue::from(8i64), RofValue::from("xy")])?;
  Ok(())
}

#[test]
fn value_bytes_date_function_extend() -> GenResult<()> {
  let mut ctx = RofContext::new();
  let mut out = vec![];
  let date = global_funcs().get("date").unwrap()(
    &None,
    vec![RofValue::from(0i64)],
    &mut ctx,
    &mut out,
  )?;
  let _ = date.borrow().as_bytes();
  date.borrow().write_raw(&mut out)?;
  let _ = format!("{}", date.borrow().deref());
  assert!(extract_this_date(&Some(date.clone())).is_ok());
  let handle: rof::value::FuncHandle = Arc::new(|_, _, _, _| Ok(RofValue::from(1i64)));
  let func = RofValue::from(handle);
  let _ = func.borrow().as_bytes();
  func.borrow().write_raw(&mut out)?;
  let _ = format!("{}", func.borrow().deref());
  let re = RofValue::from(RegExp::try_from("z")?);
  let _ = re.borrow().as_bytes();
  re.borrow().write_raw(&mut out)?;
  let _ = format!("{}", re.borrow().deref());
  let _ = render_ok("{%-42%}|{%0%}");
  Ok(())
}

#[test]
fn date_format_and_html_escape() -> GenResult<()> {
  let mut ctx = RofContext::new();
  let mut out = vec![];
  let date = global_funcs().get("date").unwrap()(
    &None,
    vec![RofValue::from(0i64)],
    &mut ctx,
    &mut out,
  )?;
  let fns = date_proto_funcs();
  let this = Some(date);
  assert!(fns.get("format").unwrap()(&this, vec![], &mut ctx, &mut out).is_err());
  assert!(fns
    .get("format")
    .unwrap()(&this, vec![RofValue::from(1i64)], &mut ctx, &mut out)
    .is_err());
  let formatted = fns.get("format").unwrap()(
    &this,
    vec![RofValue::from("%Y")],
    &mut ctx,
    &mut out,
  )?;
  assert!(!formatted.to_string().is_empty());

  let mut escaped = vec![];
  write_html_escaped(&mut escaped, br#"a&b<c>d"e'f"#)?;
  assert!(std::str::from_utf8(&escaped).unwrap().contains("&amp;"));
  assert!(std::str::from_utf8(&escaped).unwrap().contains("&#39;"));

  let mut rof = Rof::new(RofOptions {
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  rof.add_template_with("q", r#"{%"'"%}"#, TemplateOptions::new().auto_escape(AutoEscape::Html))?;
  let mut buf = vec![];
  rof.render("q", rof_ctx!(), &mut buf)?;
  assert_eq!(std::str::from_utf8(&buf).unwrap(), "&#39;");

  let mut buf = vec![];
  rof.render_code(
    r#"{%$.gone?.x%}|{%if($.gone?.name)%}Y{%else%}N{%/if%}"#,
    rof_ctx!({ gone: null }),
    &mut buf,
  )?;
  assert!(std::str::from_utf8(&buf).unwrap().contains("N"));
  Ok(())
}
