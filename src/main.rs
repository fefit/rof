use std::{
  cell::RefCell,
  collections::{BTreeMap, HashMap},
  rc::Rc,
  time::Instant,
};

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
  let start_time = Instant::now();
  let template = Rof::parse_code(
    r##"
    <div>
      {%b%}
    </div>
    {%if(a > 0)%}
      <span>a>0</span>
    {%elseif(a == 0)%}
      <span>a==0</span>  
    {%else%}
      just a < 0
    {%/if%}
    {%test_a = "haha"%}
    {%for((item, key, index) in list)%}
      abcdef=>{%item%}=>{%key%}=>{%index%}
      {%if(index >= 1)%}
        ~~~~index > 1
        {%break%}
        古代诗歌深刻理解
      {%else%}
        @@index not > 1
      {%/if%}
      两个出现
    {%/for%}
    {%for(ch in list.detail)%}
      char:{%ch%}
      {%test_a%}
    {%/for%}
  "##,
  )?;
  let mut ctx = Context::default();
  let mut data = BTreeMap::new();
  let mut list = BTreeMap::new();
  list.insert(String::from("id"), RofValue::from(1));
  list.insert(String::from("name"), RofValue::from("great"));
  list.insert(String::from("detail"), RofValue::from("埃戈士铠甲"));
  data.insert(String::from("a"), RofValue::from(-1));
  data.insert(String::from("b"), RofValue::from(2));
  data.insert(String::from("list"), Value::Object(list).into());
  ctx.set_data(Value::Object(data).into());
  let result = template.render(&mut ctx)?;
  println!("render time:{:?}微妙", start_time.elapsed().as_micros());
  println!("render result:{:?}", std::str::from_utf8(&result).unwrap());
  Ok(())
}
