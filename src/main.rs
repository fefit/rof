use rof::{expr::Expr, types::GenResult};

fn main() -> GenResult<()> {
	let mut expr = Expr::new();
	expr.parse("11.5_6_7e-32 + 0xa_f + dent * a()")?;
	println!("{:?}", expr);
	Ok(())
}
