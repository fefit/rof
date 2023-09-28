use rof::{lexer::tokenizer::Tokenizer, types::GenResult};

fn main() -> GenResult<()> {
	let mut tokenizer = Tokenizer::new();
	tokenizer.parse("0xaf ++++ 123 ** 5 ")?;
	println!("{:?}", tokenizer);
	Ok(())
}
