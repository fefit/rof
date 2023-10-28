use rof::{expr::Expr, types::GenResult};

fn main() -> GenResult<()> {
  let mut expr = Expr::new();
  let sen = "11.5_6_7e-32 + 'abcd\\'def' + 0xa_f + dent * a()";
  println!("sen:{}", sen);
  expr.parse(sen)?;
  println!("{:?}", expr);
  Ok(())
}
