use rof::{lexer::tokenizer::Tokenizer, types::GenResult};

fn main() -> GenResult<()> {
	let mut tokenizer = Tokenizer::new();
	tokenizer.parse("0xaf ++ + dent * a() ")?;
	println!("{:?}", tokenizer);
	Ok(())
}
