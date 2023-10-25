use rof::{lexer::tokenizer::Tokenizer, types::GenResult};

fn main() -> GenResult<()> {
	let mut tokenizer = Tokenizer::new();
	tokenizer.parse("11.567 + dent * a()")?;
	println!("{:?}", tokenizer);
	Ok(())
}
