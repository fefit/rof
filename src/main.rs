use rof::{expr::Expr, types::GenResult};

fn main() -> GenResult<()> {
  let mut expr = Expr::default();
  let sen = "a+ 1 / 2-d + `abc${d+2}`";
  println!("sen:{}", sen);
  expr.parse(sen)?;
  println!("{:?}", expr);
  Ok(())
}
