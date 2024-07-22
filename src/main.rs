use rof::{
  context::Context,
  expr::{typed::ExprExecHandle, Expr},
  types::GenResult,
};

fn main() -> GenResult<()> {
  let mut expr = Expr::default();
  let sen = r#""a\xff\u{be30}zdef""#;
  println!("sen:{}", sen);
  expr.parse(sen)?;
  println!("expr:{:?}", expr);
  let mut handle = ExprExecHandle::from(expr.queue.remove(0));
  let mut ctx = Context::default();
  println!("{:?}", handle(&mut ctx));
  Ok(())
}
