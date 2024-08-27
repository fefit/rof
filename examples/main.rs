use chrono::Utc;
use rof::{
  context::RofContext,
  expr::Expr,
  rof_ctx, rof_value,
  types::GenResult,
  value::{ContextValueExecutor, RofDateTime, RofValue, Value},
  Rof, RofOptions,
};
use serde::Serialize;
use std::{
  cell::RefCell,
  collections::{BTreeMap, HashMap},
  path::PathBuf,
  rc::Rc,
  str::FromStr,
  time::Instant,
};

#[derive(Serialize)]
pub struct Person {
  pub name: &'static str,
  pub age: u8,
  pub is_student: bool,
  pub date: RofDateTime,
  pub mates: Option<HashMap<&'static str, Box<Person>>>,
}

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
  let rof = Rof::new(RofOptions {
    template_dir: PathBuf::from("./examples/"),
    ..Default::default()
  });

  let mut mates = HashMap::new();
  mates.insert(
    "one",
    Box::new(Person {
      name: "Gaven",
      age: 24,
      is_student: true,
      mates: None,
      date: RofDateTime::from(
        chrono::DateTime::from_timestamp_millis(Utc::now().timestamp_micros()).unwrap(),
      ),
    }),
  );
  let person = Person {
    name: "jack",
    age: 25,
    is_student: true,
    mates: Some(mates),
    date: RofDateTime::from(
      chrono::DateTime::from_timestamp_millis(Utc::now().timestamp_millis()).unwrap(),
    ),
  };
  // let ctx = RofContext::from_ser(&person)?;
  // let ctx = RofContext::from_str(
  //   r##"{
  //   name: "rof",
  //   age: 24,
  //   is_student: false,
  //   date: 123,
  //   mates: [{
  //     name: "pow",
  //     age: 20,
  //     is_student: true
  //   }]
  // }"##,
  //   None,
  // )?;
  // println!("ctx===>{:?}", ctx);
  // let result = rof.render_code(
  //   r#"name:{%$.name%}|age:{%$.age%}|is_student:{%$.is_student%}{%$.date%}
  //   {%if($.mates)%}
  //     {%for(mate in $.mates)%}
  //       {%mate.name%}|{%mate.age%}|{%mate.is_student%}
  //     {%/for%}
  //   {%/if%}
  //   "#,
  //   ctx,
  // )?;
  let ctx = rof_ctx!({ a: 1, b: 2.0, "person": person });
  let mut buf = vec![];
  rof.render("./template/index.html", ctx, &mut buf)?;
  println!("render time:{:?}µs", start_time.elapsed().as_micros());
  println!("render result:{:?}", std::str::from_utf8(&buf).unwrap());
  Ok(())
}
