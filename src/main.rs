use rof::{expr::Expr, types::GenResult};

fn main() -> GenResult<()> {
  let mut expr = Expr::default();
  let sen = "(1,2,3) + 4 * a[1,2,3]";
  println!("sen:{}", sen);
  expr.parse(sen)?;
  println!("{:?}", expr);
  Ok(())
}
