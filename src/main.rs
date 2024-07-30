use std::{cell::RefCell, collections::HashMap, rc::Rc};

use rof::{
  context::Context,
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
  // let mut ctx = Context::default();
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
  // println!("最终的ctx==>{:?}", ctx);

  let template = Rof::parse_code(
    r##"
    <div>
      {%b%}
    </div>
    {%if(a > 0)%}
      <span>a>0</span>
    {%elseif(a == 0)%}
      <span>a==0</span>  
    {%/if%}
    {%for(item in list)%}
      {%break%}
    {%/for%}
  "##,
  )?;
  println!("template:{:?}", template);
  let mut ctx = Context::default();
  let mut data = HashMap::new();
  data.insert(String::from("a"), RofValue::from(1));
  data.insert(String::from("b"), RofValue::from(2));
  ctx.set_data(Value::Object(data).into());
  let result = template.render(&mut ctx)?;
  println!("render result:{:?}", std::str::from_utf8(&result).unwrap());
  Ok(())
}
