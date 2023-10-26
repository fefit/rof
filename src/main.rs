use rof::{lexer::tokenizer::Tokenizer, types::GenResult};

fn main() -> GenResult<()> {
	let mut tokenizer = Tokenizer::new();
	tokenizer.parse("11.5_6_7e-1_2 + 0xa_f + dent * a()")?;
	println!("{:?}", tokenizer);
	Ok(())
}
