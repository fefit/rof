use rof::{
  error::{RuntimeError, TemplateError},
  func::FuncType,
  rof_ctx,
  types::GenResult,
  value::{RofValue, Value},
  FromRofArg, IntoRofRet, Rof,
};
use std::{
  ops::Deref,
  sync::Arc,
  thread,
};

#[rof::function]
fn macro_join(args: &[RofValue]) -> String {
  args.iter().map(|v| v.to_string()).collect()
}

#[rof::method(string)]
fn bang(this: String) -> String {
  format!("{}!", this)
}

#[derive(rof::RofType, Debug, PartialEq)]
struct Point {
  x: i64,
  y: i64,
}

#[rof::function]
fn concat_all(args: &[RofValue]) -> String {
  args.iter().map(|v| v.to_string()).collect()
}

#[rof::function]
fn hypot(p: Point) -> i64 {
  p.x * p.x + p.y * p.y
}

#[rof::function]
fn origin() -> Point {
  Point { x: 0, y: 0 }
}

#[rof::method(array, name = "sum")]
fn array_sum(this: Vec<i64>) -> i64 {
  this.iter().sum()
}

fn buf_to_string(buf: &[u8]) -> &str {
  std::str::from_utf8(buf).unwrap()
}

#[test]
fn register_global_function() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof.register_fn("concat_all", |args, ctx| {
    if args.is_empty() {
      return Err(
        RuntimeError::InvalidArgument(
          *ctx.get_position(),
          String::from("'concat_all' needs at least one parameter"),
        )
        .into(),
      );
    }
    let mut ret = String::new();
    for arg in args {
      ret.push_str(&arg.to_string());
    }
    Ok(RofValue::from(ret))
  });
  let mut buf = vec![];
  rof.render_code(r#"{%concat_all(1, 3, "hello")%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "13hello");
  Ok(())
}

#[test]
fn register_string_method() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof.register_method(FuncType::StringProto, "reverse", |this, _args, _ctx| {
    let reversed = this
      .as_str()
      .map(|s| s.chars().rev().collect::<String>())
      .unwrap_or_default();
    Ok(RofValue::from(reversed))
  });
  let mut buf = vec![];
  rof.render_code(r#"{%"rof".reverse()%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "for");
  buf.clear();
  rof.render_code(
    r#"{%$.name.reverse()%}"#,
    rof_ctx!({ name: "abc" }),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "cba");
  Ok(())
}

#[test]
fn register_array_and_object_methods() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof
    .register_method(FuncType::ArrayProto, "sum", |this, _args, _ctx| {
      let mut total = 0.0;
      if let Value::Array(arr) = this.borrow().deref() {
        for item in arr.iter() {
          if let Some(num) = item.as_f64() {
            total += num;
          }
        }
      }
      Ok(RofValue::from(total))
    })
    .register_method(FuncType::ObjectProto, "pick", |this, args, _ctx| {
      let key = args.first().map(|v| v.to_string()).unwrap_or_default();
      if let Value::Object(obj) = this.borrow().deref() {
        return Ok(obj.get(key.as_str()).cloned().unwrap_or_else(RofValue::undefined));
      }
      Ok(RofValue::undefined())
    });
  let mut buf = vec![];
  rof.render_code(r#"{%[1, 2, 3].sum()%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "6");
  buf.clear();
  rof.render_code(r#"{%{a: 1, b: 2}.pick("b")%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "2");
  Ok(())
}

#[test]
fn custom_functions_are_instance_scoped() -> GenResult<()> {
  let mut rof_with_fn = Rof::new(Default::default());
  rof_with_fn.register_fn("answer", |_, _| Ok(RofValue::from(42)));
  let rof_without_fn = Rof::new(Default::default());

  let mut buf = vec![];
  rof_with_fn.render_code(r#"{%answer()%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "42");

  buf.clear();
  let err = rof_without_fn
    .render_code(r#"{%answer()%}"#, rof_ctx!(), &mut buf)
    .unwrap_err();
  assert!(matches!(
    err.downcast_ref::<TemplateError>(),
    Some(TemplateError::Runtime {
      source: RuntimeError::UndefinedVariable(_, name),
      ..
    }) if name == "answer"
  ));
  Ok(())
}

#[test]
fn include_inherits_custom_functions() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof
    .register_fn("shout", |args, _| {
      let text = args.first().map(|v| v.to_string()).unwrap_or_default();
      Ok(RofValue::from(text.to_uppercase()))
    })
    .add_template("child", "{%shout($.msg)%}")?
    .add_template("parent", "{%include('child', { msg: 'ok' })%}")?
    .add_template("nested", "{%include('parent')%}")?;
  let mut buf = vec![];
  rof.render("parent", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "OK");
  buf.clear();
  rof.render("nested", rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "OK");
  Ok(())
}

#[test]
fn custom_global_can_override_builtin() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof.register_fn("typeof", |_, _| Ok(RofValue::from("custom")));
  let mut buf = vec![];
  rof.render_code(r#"{%typeof(1)%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "custom");
  Ok(())
}

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn frozen_engine_is_send_sync() {
  assert_send_sync::<Rof>();
  assert_send_sync::<rof::tmpl::Template>();
}

#[test]
fn proc_macro_functions_are_discovered() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(r#"{%macro_join(1, "a")%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "1a");
  buf.clear();
  rof.render_code(r#"{%"ok".bang()%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "ok!");
  Ok(())
}

#[test]
fn rof_type_roundtrip() -> GenResult<()> {
  let mut ctx = rof_ctx!();
  let value = Point { x: 3, y: 7 }.into_rof_ret(&mut ctx)?;
  let back = Point::from_rof_arg(Some(&value), &ctx)?;
  assert_eq!(back, Point { x: 3, y: 7 });
  Ok(())
}

#[test]
fn rof_type_as_function_arg_and_return() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut buf = vec![];
  rof.render_code(r#"{%hypot({ x: 3, y: 4 })%}|{%origin().x%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "25|0");
  buf.clear();
  rof.render_code(r#"{%[1, 2, 3].sum()%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "6");
  Ok(())
}

#[test]
fn readme_advanced_usage() -> GenResult<()> {
  let mut rof = Rof::html();
  rof
    .register_fn("money", |args, _| {
      let n = args.first().and_then(|v| v.as_f64()).unwrap_or(0.0);
      Ok(RofValue::from(format!("${n:.2}")))
    })
    .register_method(FuncType::StringProto, "slug", |this, _, _| {
      Ok(RofValue::from(
        this
          .as_str()
          .map(|s| s.trim().to_lowercase().replace(' ', "-"))
          .unwrap_or_default(),
      ))
    })
    .add_template("row", "{%$.name%} × {%$.qty%} = {%money($.qty * $.price)%}")?
    .add_template(
      "cart",
      r#"<h1>{%$.title.slug()%}</h1>
{%for((item, i) in $.items.filter(x => x.ok))%}{%i%}. {%include("row", item)%}
{%/for%}<p>{%$.items.filter(x => x.ok).map(x => x.name).join(" · ")%}</p>
<p>{%money($.items.filter(x => x.ok).map(x => x.qty * x.price).reduce((a, b) => a + b, 0))%}</p>
<p>{%$.user?.city ?? "n/a"%}</p>"#,
    )?;
  let mut buf = vec![];
  rof.render(
    "cart",
    rof_ctx!({
      title: "Ada Lovelace",
      user: { city: "Paris" },
      items: [
        { name: "pen", qty: 2, price: 3, ok: true },
        { name: "skip", qty: 9, price: 1, ok: false },
        { name: "ink", qty: 1, price: 4, ok: true },
      ],
    }),
    &mut buf,
  )?;
  assert_eq!(
    buf_to_string(&buf),
    "<h1>ada-lovelace</h1>\n0. pen × 2 = $6.00\n1. ink × 1 = $4.00\n<p>pen · ink</p>\n<p>$10.00</p>\n<p>Paris</p>"
  );
  buf.clear();
  rof.render_code(
    r#"{%concat_all(1, "x")%} {%hypot({ x: 3, y: 4 })%} {%[2, 3].sum()%} {%origin().x%}"#,
    rof_ctx!(),
    &mut buf,
  )?;
  assert_eq!(buf_to_string(&buf), "1x 25 5 0");
  Ok(())
}

#[test]
fn concurrent_render_shared_engine() -> GenResult<()> {
  let mut rof = Rof::new(Default::default());
  rof.add_template("hello", "hi {%$.n%}")?;
  let rof = Arc::new(rof);
  let workers: Vec<_> = (0..8)
    .map(|i| {
      let rof = rof.clone();
      thread::spawn(move || {
        let mut buf = vec![];
        rof
          .render("hello", rof_ctx!({ n: i }), &mut buf)
          .map(|_| buf)
      })
    })
    .collect();
  for (i, worker) in workers.into_iter().enumerate() {
    let buf = worker.join().expect("worker panicked")?;
    assert_eq!(buf_to_string(&buf), format!("hi {}", i));
  }
  Ok(())
}

#[test]
fn clone_then_register_is_copy_on_write() -> GenResult<()> {
  let rof = Rof::new(Default::default());
  let mut with_fn = rof.clone();
  with_fn.register_fn("secret", |_, _| Ok(RofValue::from(1)));
  let mut buf = vec![];
  with_fn.render_code(r#"{%secret()%}"#, rof_ctx!(), &mut buf)?;
  assert_eq!(buf_to_string(&buf), "1");
  buf.clear();
  let err = rof
    .render_code(r#"{%secret()%}"#, rof_ctx!(), &mut buf)
    .unwrap_err();
  assert!(matches!(
    err.downcast_ref::<TemplateError>(),
    Some(TemplateError::Runtime {
      source: RuntimeError::UndefinedVariable(_, name),
      ..
    }) if name == "secret"
  ));
  Ok(())
}
