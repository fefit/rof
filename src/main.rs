use rof::{expr::Expr, types::GenResult};

fn main() -> GenResult<()> {
  let mut expr = Expr::default();
  let sen = r#""a".charCodeAt(0)"#;
  println!("sen:{}", sen);
  expr.parse(sen)?;
  println!("{:?}", expr);
  Ok(())
}
