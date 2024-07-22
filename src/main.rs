use rof::{
  context::{value::Value, Context},
  expr::Expr,
  types::GenResult,
};

fn main() -> GenResult<()> {
  let mut expr = Expr::default();
  let sen = r#""a\x62\u{be30}zdef""#;
  println!("sen:{}", sen);
  expr.parse(sen)?;
  println!("expr:{:?}", expr);
  let value = Value::from(expr.queue.remove(0));
  let mut ctx = Context::default();
  println!("{:?}", value);
  Ok(())
}
