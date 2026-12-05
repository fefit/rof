use rof::{
  convert::{FromRofArg, IntoRofRet},
  expr::Expr,
  func::registry::{wrap_method, FuncRegistry},
  func::FuncType,
  rof_ctx,
  types::GenResult,
  value::{RofStr, RofValue},
  AutoEscape, Rof, RofContext, RofOptions, TemplateOptions, TmplKey,
};
use std::{
  collections::BTreeMap,
  fs,
  path::PathBuf,
  sync::Arc,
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
  let dir = std::env::temp_dir().join(format!("rof-gap-{}-{}", std::process::id(), nanos));
  fs::create_dir_all(&dir).unwrap();
  dir
}

fn render_ctx(code: &str, ctx: RofContext) -> String {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(code, ctx, &mut buf).unwrap();
  utf8(&buf).to_string()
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

fn assert_parse_err(code: &str) {
  let mut expr = Expr::new();
  assert!(
    expr.parse(code).is_err(),
    "expected parse error for {:?}",
    code
  );
}

fn assert_parse_ok(code: &str) {
  let mut expr = Expr::new();
  expr
    .parse(code)
    .unwrap_or_else(|e| panic!("{:?} => {}", code, e));
}

#[test]
fn mixed_numeric_ops_and_bit_ops() {
  let snippets = [
    "{%1 + 1.5%}",
    "{%1.5 + 1%}",
    "{%1.5 + 1.5%}",
    r#"{%"a"+1%}"#,
    r#"{%1+"b"%}"#,
    "{%1.5-1%}",
    "{%3-1.5%}",
    "{%1.5-0.5%}",
    "{%1.5*2%}",
    "{%2*1.5%}",
    "{%1.5*1.5%}",
    "{%4/2%}",
    "{%3/1.5%}",
    "{%1.5/3%}",
    "{%1.5/0.5%}",
    "{%5%2%}",
    "{%5%1.5%}",
    "{%5.5%2%}",
    "{%5.5%1.5%}",
    "{%2**-1%}",
    "{%2**1.5%}",
    "{%1.5**2%}",
    "{%1.5**1.5%}",
    "{%3&1%}",
    "{%1.5&1%}",
    "{%1&1.5%}",
    "{%1.5&1.5%}",
    "{%1|2%}",
    "{%1.5|1%}",
    "{%1|1.5%}",
    "{%1.5|1.5%}",
    "{%1^3%}",
    "{%1.5^1%}",
    "{%1^1.5%}",
    "{%1.5^1.5%}",
    "{%1<<1%}",
    "{%1.5<<1%}",
    "{%1<<1.5%}",
    "{%1.5<<1.5%}",
    "{%8>>1%}",
    "{%8.0>>1%}",
    "{%8>>1.0%}",
    "{%8.0>>1.0%}",
    "{%8>>>1%}",
    "{%8.0>>>1%}",
    "{%8>>>1.0%}",
    "{%8.0>>>1.0%}",
    "{%~1%}",
    "{%~1.5%}",
    r#"{%~"1"%}"#,
    "{%1>=2%}",
    "{%1<=2%}",
    "{%1===2%}",
    "{%1!==2%}",
  ];
  for code in snippets {
    assert_render_ok(code);
  }
}

#[test]
fn parser_errors_and_wait_end() {
  for code in [
    "{%if%}",
    "{%for%}",
    "{%for x%}",
    "{%()%}",
    "{%1 2%}",
    "{%1 if%}",
    "{%else x%}",
    "{%break x%}",
    "{%1++ ++%}",
    "{%++1%}",
    "{%(1)++%}",
    "{%1 = 2%}",
    "{%a?.b = 1%}",
    "{%1 => 2%}",
    "{%(1) => x%}",
    "{%(a,1) => x%}",
    "{%a[1,2]%}",
    "{%a[]%}",
    "{%a.1%}",
    "{%a.(1)%}",
    "{% |> 1%}",
    "{%1 |> 2%}",
    "{%include%}",
    "{%for in x%}",
    "{%1 && && 2%}",
    "{%1e%}",
    "{%1e+%}",
    "{%0b2%}",
    "{%0o8%}",
    "{%}%}",
    "{%1 {%}",
    "{%{a 1}%}",
    "{%{,}%}",
    "{%[1 2]%}",
    "{%true ? 1%}",
    "{%'hello%}world%}",
    "{%`hi ${1+2}%}",
    "{%hello",
    "{%obj.if%}",
    "{%obj.true%}",
    "{%obj.false%}",
    "{%obj.null%}",
    "{%obj.undefined%}",
    "{%obj.for%}",
    "{%obj.include%}",
    "{%{ [k]: 1 }}",
    "{%elseif(1)%}x{%/if%}",
    "{%/if%}",
    "{%/for%}",
    "{%break%}",
    "{%continue%}",
    "{%1()%}",
    "{%null[0]=1%}",
    "{%a=[1]%}{%a[9]=2%}{%a[true]=3%}{%a%}",
    "{%missing?.()%}",
    "{% $.['title'] %}",
  ] {
    assert_render_err(code);
  }
  for code in [
    "{%k='a'%}{%{[k]:1}[k]%}",
    "{% { a : 1 , } %}",
    "{% { 'a': 1 } %}",
    "{%if(1, true)%}x{%/if%}",
    "{%for((v,k) in {a:1})%}{%v%}-{%k%}{%/for%}",
    "{%for((v,k,i) in {z:9})%}{%v%}-{%k%}-{%i%}{%/for%}",
    "{%for((item,k,i) in [{name:'Ada'}])%}{%item.name%}-{%k%}-{%i%}{%/for%}",
    "{%((a,b)=>a+b)(1)%}",
    "{%null[0]%}",
    "{%null?.[0]%}",
    "{%o={}%}{%o[0]=1%}{%o[0]%}",
    "{%arr=[3]%}{%arr[0]++%}{%arr[0]*2%}",
    "{%arr=[true]%}{%arr[0]++%}{%arr[0]%}",
    "{%ROF_LD+ROF_RD%}",
    "{%typeof(ROF_LD)%}",
    "{% [ROF_RD] %}",
    r#"{%"中文\n"%}"#,
    r#"{%"\u{1F600}"%}"#,
    r#"{%0b101%}"#,
    r#"{%0o77%}"#,
    r#"{%1e+2%}"#,
    r#"{%1E-1%}"#,
    "{%if($)%}root{%/if%}",
    "{% $['n'] %}",
    "{%a=undefined%}{%a?.x%}",
    "{%n=1%}{%n[0]=1%}",
  ] {
    assert_render_ok(code);
  }
  for code in ["a[]", "(1)=>x", "1=>2", "++", "a++ ++"] {
    assert_parse_err(code);
  }
  for code in ["a=1", "1==2", "1?2:3", "()=>1", "a in b", "1 in [1]", "a[1,2]"] {
    assert_parse_ok(code);
  }
}

#[test]
fn html_nullish_root_and_loop_fields() -> GenResult<()> {
  let rof = Rof::new(RofOptions {
    auto_escape: AutoEscape::Html,
    ..Default::default()
  });
  let mut buf = vec![];
  rof.render_code(
    r#"{%$.gone%}|{%$.miss%}|{%$.n%}|{%$.html%}"#,
    rof_ctx!({ gone: null, n: 3, html: "<x>" }),
    &mut buf,
  )?;
  let out = utf8(&buf);
  assert!(out.contains("null") || out.contains("undefined") || out.contains("3"));

  let out = render_ctx(
    r#"{%for((item,k,i) in $.items)%}{%item.name%}:{%k%}:{%i%};{%/for%}"#,
    rof_ctx!({ items: [{ name: "Ada" }, { name: "Bob" }] }),
  );
  assert!(out.contains("Ada"));
  Ok(())
}

#[test]
fn include_variants_and_relative_dir() -> GenResult<()> {
  let dir = unique_dir();
  fs::write(dir.join("plain.rof"), b"P")?;
  fs::write(dir.join("child.rof"), b"{%if($.n)%}Y{%else%}N{%/if%}")?;
  fs::write(dir.join("assign.rof"), b"{%x=1%}{%x%}")?;
  let mut rof = Rof::new(RofOptions {
    template_dir: PathBuf::from("."),
    ..Default::default()
  });
  let _ = format!("{:?}", rof);
  rof.add_template("plain", "P")?;
  rof.add_template("iffy", "{%if($.n)%}Y{%else%}N{%/if%}")?;
  rof.add_template("assign_child", "{%x=1%}{%x%}")?;
  rof.add_template("inc_root", "{%include(\"plain\", $)%}")?;
  rof.add_template("inc_plain", "{%include(\"plain\")%}")?;
  rof.add_template("inc_after_assign", "{%x=1%}{%include(\"plain\", $)%}")?;
  rof.add_template("inc_in_if", "{%if(true)%}{%include(\"plain\", $)%}{%/if%}")?;
  let mut buf = vec![];
  for name in [
    "inc_root",
    "inc_plain",
    "inc_after_assign",
    "inc_in_if",
    "iffy",
    "assign_child",
  ] {
    buf.clear();
    rof
      .render(name, rof_ctx!({ n: 1 }), &mut buf)
      .unwrap_or_else(|e| panic!("{} => {}", name, e));
  }
  buf.clear();
  rof.set_template_options(
    "iffy",
    TemplateOptions::new().auto_escape(AutoEscape::Html),
  );
  rof
    .render("inc_root", rof_ctx!({ n: 1 }), &mut buf)
    .unwrap_or_else(|e| panic!("inc_root after options => {}", e));

  let missing = Rof::new(RofOptions {
    template_dir: PathBuf::from("/rof-missing-dir-does-not-exist"),
    preload: true,
    ..Default::default()
  });
  let _ = missing.preload();

  let file_rof = Rof::new(RofOptions {
    template_dir: dir.clone(),
    ..Default::default()
  });
  buf.clear();
  file_rof.render("child.rof", rof_ctx!({ n: 1 }), &mut buf)?;
  buf.clear();
  file_rof.render_code(
    r#"{%include("assign.rof", $)%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  let _ = fs::remove_dir_all(&dir);
  Ok(())
}

#[test]
fn convert_and_fast_ops_and_context_values() -> GenResult<()> {
  let mut ctx = RofContext::new();
  assert!(i64::from_rof_arg(None, &ctx).is_err());
  assert!(String::from_rof_arg(None, &ctx).is_err());
  assert!(RofValue::from_rof_arg(None, &ctx).is_err());
  assert!(Vec::<i64>::from_rof_arg(Some(&RofValue::from(1i64)), &ctx).is_err());
  assert!(Option::<i64>::from_rof_arg(None, &ctx)?.is_none());
  assert!(Option::<i64>::from_rof_arg(Some(&RofValue::null()), &ctx)?.is_none());
  assert_eq!(
    Option::<i64>::from_rof_arg(Some(&RofValue::from(4i64)), &ctx)?.unwrap(),
    4
  );
  assert_eq!(
    Vec::<i64>::from_rof_arg(Some(&RofValue::from(vec![1i64, 2])), &ctx)?,
    vec![1, 2]
  );
  assert!(bool::from_rof_arg(Some(&RofValue::from(true)), &ctx)?);
  assert_eq!(f64::from_rof_arg(Some(&RofValue::from(1.5)), &ctx)?, 1.5);
  assert!(f64::from_rof_arg(Some(&RofValue::from("x")), &ctx).is_err());
  assert_eq!(usize::from_rof_arg(Some(&RofValue::from(3i64)), &ctx)?, 3);
  let _ = RofStr::from_rof_arg(Some(&RofValue::from("k")), &ctx)?;
  let _ = Arc::<str>::from_rof_arg(Some(&RofValue::from("k")), &ctx)?;

  assert!(().into_rof_ret(&mut ctx)?.is_undefined());
  assert_eq!(
    String::from("z").into_rof_ret(&mut ctx)?.to_string(),
    "z"
  );
  assert_eq!("z".into_rof_ret(&mut ctx)?.to_string(), "z");
  assert_eq!(
    RofStr::from("z").into_rof_ret(&mut ctx)?.to_string(),
    "z"
  );
  assert_eq!(
    Arc::<str>::from("z").into_rof_ret(&mut ctx)?.to_string(),
    "z"
  );
  assert_eq!(true.into_rof_ret(&mut ctx)?.to_string(), "true");
  assert_eq!(3i64.into_rof_ret(&mut ctx)?.to_string(), "3");
  assert_eq!(1.5f64.into_rof_ret(&mut ctx)?.to_string(), "1.5");
  assert_eq!(4usize.into_rof_ret(&mut ctx)?.to_string(), "4");
  assert_eq!(2i32.into_rof_ret(&mut ctx)?.to_string(), "2");
  assert!(None::<i64>.into_rof_ret(&mut ctx)?.is_undefined());
  assert_eq!(
    Some(9i64).into_rof_ret(&mut ctx)?.to_string(),
    "9"
  );
  assert_eq!(
    vec![1i64, 2].into_rof_ret(&mut ctx)?.to_string(),
    "1,2"
  );
  let mut map = BTreeMap::new();
  map.insert(String::from("a"), 1i64);
  let obj = map.into_rof_ret(&mut ctx)?;
  assert!(obj.is_true());
  let ok: GenResult<i64> = Ok(8);
  assert_eq!(ok.into_rof_ret(&mut ctx)?.to_string(), "8");

  let mut out = vec![];
  let none_method = wrap_method(|_, _, _| Ok(RofValue::from(1i64)));
  assert!(none_method(&None, vec![], &mut ctx, &mut out).is_err());
  let _ = format!("{:?}", FuncRegistry::default());
  let _ = TmplKey::from("named");
  Ok(())
}

#[test]
fn stringify_iter_extend_and_optional_root() -> GenResult<()> {
  let range = RofValue::from_str("range(1,3)", None)?;
  let items: Vec<_> = (&range).into_iter().collect();
  assert_eq!(items.len(), 2);
  let json = RofValue::from(1.25f64).to_stringify_json()?;
  assert_eq!(json.to_string(), "1.25");
  let out = render_ctx("{%$.a?.b?.c%}|{%if($.a.b)%}Y{%/if%}", rof_ctx!({ a: { b: 1 } }));
  assert!(out.contains('1') || out.contains('Y'));
  let re = RofValue::from_str("re('a(b)?')", None)?;
  let mut ctx = rof_ctx!();
  let _ = re.get(&RofValue::from("test"), &mut ctx);
  let _ = re.get(&RofValue::from(1i64), &mut ctx);
  Ok(())
}

#[test]
fn register_global_write_ident() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof.register_fn("answer", |_, _| Ok(RofValue::from(42i64)));
  let mut buf = vec![];
  rof.render_code("{%answer%}|{%answer()%}", rof_ctx!(), &mut buf)?;
  assert!(utf8(&buf).contains("42"));
  rof.register_method(FuncType::DateProto, "tag", |_, _, _| {
    Ok(RofValue::from("d"))
  });
  buf.clear();
  rof
    .render_code("{%date().tag()%}", rof_ctx!(), &mut buf)
    .unwrap_or_else(|e| panic!("date().tag() => {}", e));
  assert_eq!(utf8(&buf), "d");
  Ok(())
}
