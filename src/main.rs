use rof::lexer::tokenizer::Tokenizer;

fn main() {
	let mut tokenizer = Tokenizer::new();
	let _ = tokenizer.parse("'abc\\'def'");
	println!("{:?}", tokenizer);
}
