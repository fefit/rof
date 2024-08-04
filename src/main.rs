use std::{
  cell::RefCell,
  collections::{BTreeMap, HashMap},
  rc::Rc,
  time::Instant,
};

use rof::{
  context::RofContext,
  expr::Expr,
  types::GenResult,
  value::{ContextValueExecutor, RofValue, Value},
  Rof,
};

fn main() -> GenResult<()> {
  // let mut expr = Expr::default();
  // let sen = r#"if(a)"#;
  // println!("sen:{}", sen);
  // expr.parse(sen)?;
  // println!("expr:{:?}", expr);
  // let mut executor = ContextValueExecutor::try_from(expr.queue.remove(0))?;
  // let mut ctx = RofContext::default();
  // let mut data = HashMap::new();
  // let mut test_data = HashMap::new();
  // test_data.insert(
  //   String::from("a"),
  //   RofValue::from(Value::String(String::from("hello,rof!"))),
  // );
  // data.insert(
  //   String::from("test"),
  //   RofValue::from(Value::Object(test_data)),
  // );
  // data.insert(String::from("a"), 1.into());
  // ctx.set_data(Value::Object(data).into());
  // println!("{:?}", executor(&mut ctx));
  // println!("ctx==>{:?}", ctx);
  let start_time = Instant::now();
  let rof = Rof::new(Default::default());

  let mut ctx = RofContext::default();
  let mut data = BTreeMap::new();
  let mut list = BTreeMap::new();
  list.insert(String::from("id"), RofValue::from(1));
  list.insert(String::from("name"), RofValue::from("great"));
  list.insert(String::from("detail"), RofValue::from("details"));
  data.insert(String::from("a"), RofValue::from(-1));
  data.insert(String::from("b"), RofValue::from(2));
  data.insert(String::from("list"), Value::Object(list).into());
  ctx.set_data(Value::Object(data).into());
  // let result = rof.render_code(r#"abc{%$.a |> escape(%) %}def"#, ctx)?;
  let result = rof.render("./template/index.html", ctx)?;
  println!("render time:{:?}µs", start_time.elapsed().as_micros());
  println!("render result:{:?}", std::str::from_utf8(&result).unwrap());
  Ok(())
}
