use crate::{
	constants::{
		INITIAL_RUNNER_POS, STAT_IDENTIFIER_IDX, STAT_NUMBER_IDX, STAT_OPERATOR_IDX, STAT_SPACE_IDX,
		STAT_STRING_IDX,
	},
	types::{Byte, ByteList, GenResult, Vec2Indexs},
	utils::{is_identifier, is_identifier_beginning},
};
use lazy_static::lazy_static;

pub type StateRunnerHandle =
	Box<dyn for<'a, 'b> Fn(&'a mut Tokenizer, &[Byte]) -> GenResult<()> + Send + Sync>;
pub type Token = Box<dyn IToken + Send + Sync>;
#[derive(Default)]
pub struct Operator {
	pub last: bool,
	pub rtl: bool,
	pub unary: bool,
	pub priority: u32,
	pub symbols: ByteList,
}

lazy_static! {
	static ref OPERATORS: [Operator; 2] = {
		[Operator {
			last: false,
			symbols: b"!".to_vec(),
			unary: true,
			priority: 14,
			..Default::default()
		},Operator {
			last: true,
			symbols: b"!=".to_vec(),
			priority: 1,
			..Default::default()
		}]
	};
	/** + ++ */
	static ref ADD_OP: Operator = {
		Operator {
			last: false,
			priority: 11,
			symbols: b"+".to_vec(),
			..Default::default()
		}
	};
	static ref UNARY_PLUS_OP: Operator = {
		Operator {
			last: true,
			priority: 14,
			symbols: b"+".to_vec(),
			..Default::default()
		}
	};
	static ref PREFIX_INC_OP: Operator = {
		Operator {
			last: true,
			priority: 14,
			symbols: b"++".to_vec(),
			..Default::default()
		}
	};
	static ref POSTFIX_INC_OP: Operator = {
		Operator {
			last: true,
			priority: 15,
			symbols: b"++".to_vec(),
			..Default::default()
		}
	};
	/** - -- */
	static ref SUB_OP: Operator = {
		Operator {
			last: false,
			priority: 11,
			symbols: b"-".to_vec(),
			..Default::default()
		}
	};
	static ref UNARY_NEGA_OP: Operator = {
		Operator {
			last: true,
			priority: 14,
			symbols: b"-".to_vec(),
			..Default::default()
		}
	};
	static ref PREFIX_DEC_OP: Operator = {
		Operator {
			last: true,
			priority: 14,
			symbols: b"--".to_vec(),
			..Default::default()
		}
	};
	static ref POSTFIX_DEC_OP: Operator = {
		Operator {
			last: true,
			priority: 15,
			symbols: b"--".to_vec(),
			..Default::default()
		}
	};
	/** nullish */
	static ref NULLISH_OP: Operator = {
		Operator{
			last: true,
			priority: 2,
			symbols: b"??".to_vec(),
			..Default::default()
		}
	};
	/** optional chaining */
	static ref OPT_CHAIN_OP: Operator = {
		Operator{
			last: true,
			priority: 17,
			symbols: b"?.".to_vec(),
			..Default::default()
		}
	};
	static ref STATE_MACHINE_HANDLES: [Vec<StateRunnerHandle>; 6] = {
		// !!keep the orders
		[
			// initial
			vec![
				// -- judge if is string
				Box::new(|tok: &mut Tokenizer, _: &[Byte]|{
					let byte = tok.cur_byte;
					if byte == b'"' || byte == b'\''{
						let token = Box::new(StringToken{
							start_idx: tok.cur_idx,
							end_idx: 0,
							quote: byte,
							content: vec![]
						});
						tok.mark_byte = byte;
						tok.set_new_token(token)?;
						tok.jump_string_match();
					}
					Ok(())
				}),
				// -- judge if is whitespace
				Box::new(|tok: &mut Tokenizer, _: &[Byte]|{

					Ok(())
				}),
				// -- judge if is number
				Box::new(|tok: &mut Tokenizer, _: &[Byte]|{

					Ok(())
				}),
				// -- judge if is identifier
				Box::new(|tok: &mut Tokenizer, code: &[Byte]| {
					// match the identifier beginning
					if is_identifier_beginning(tok.cur_byte) {
						// jump to identifier match
						tok.jump_identifier_match();
					} else {
						// move to next judge stat
						tok.move_next_match();
						// retry process
						tok.process_handle(code)?;
					}
					Ok(())
				}),
			],
			// string
			vec![
				Box::new(|tok: &mut Tokenizer, code: &[Byte]|{
					if tok.cur_byte == tok.mark_byte{
						// the string is end
						tok.cur_token.set_end_idx(tok.cur_idx);

					} else if tok.cur_byte == b'\\'{
						// escape quote
						let cur_idx = tok.cur_idx;
						tok.utf8_idx = None;
						tok.mark_idx = cur_idx + 1;
						tok.cur_token.add_content(&code[tok.mark_idx..tok.cur_idx]);
						tok.move_next_match();
					}
					Ok(())
				}),
				Box::new(|tok: &mut Tokenizer, _: &[Byte]|{
					match tok.utf8_idx{
						Some(idx) => {
							if idx != 1{
								tok.utf8_idx = Some(idx - 1);
							} else {
								// utf8 character end
							}
						}
						None => {
							if (tok.cur_byte >> 3) == 0b11110{
								// 4 bytes
								tok.utf8_idx = Some(3);
							} else if (tok.cur_byte >> 4) == 0b1110 {
								// 3 bytes
								tok.utf8_idx = Some(2);
							} else if (tok.cur_byte >> 5) == 0b110{
								// 2 bytes
								tok.utf8_idx = Some(1);

							} else if tok.cur_byte >> 7 == 0{
								// ascii
							} else {
								// wrong utf8
							}
						}
					};
					Ok(())
				}),
			],
			// whitespace
			vec![],
			// numbers
			vec![],
			// identifier
			vec![
				Box::new(|tok: &mut Tokenizer, _: &[Byte]|{
					// if not identifier
					if !is_identifier(tok.cur_byte){
						//
					}
					Ok(())
				})
			],
			// operators
			vec![],
		]
	};
}

pub trait IToken {
	fn set_end_idx(&mut self, end_idx: usize);
	fn add_content(&mut self, content: &[Byte]);
}
pub struct SpacesToken(ByteList);
/**
 * IdentifierToken
 */
pub struct IdentifierToken {
	pub start_idx: usize,
	pub content: ByteList,
}
/**
 * NumberToken
 */
pub struct NumberToken {
	pub int: ByteList,
	pub negative: Option<Byte>,
	pub decimal: Option<ByteList>,
	pub exponent: Option<(ByteList, Option<Byte>)>,
}

/**
 * StringToken
 */
pub struct StringToken {
	pub start_idx: usize,
	pub end_idx: usize,
	pub quote: Byte,
	pub content: ByteList,
}

impl IToken for StringToken {
	fn set_end_idx(&mut self, end_idx: usize) {
		self.end_idx = end_idx;
	}
	fn add_content(&mut self, content: &[Byte]) {
		self.content.extend_from_slice(content);
	}
}
/**
 * OpToken
 */
pub struct OpToken {
	pub op: &'static Operator,
	pub unary: bool,
}

/**
 * Tokenizer
 */
pub struct Tokenizer {
	pub cur_idx: usize,
	pub mark_idx: usize,
	pub utf8_idx: Option<usize>,
	pub cur_byte: Byte,
	pub mark_byte: Byte,
	pub stat_pos: Vec2Indexs,
	pub cur_token: Token,
	pub queue: Vec<Token>,
}

impl Tokenizer {
	// match initial
	#[inline]
	fn jump_initial_match(&mut self) {
		self.stat_pos = INITIAL_RUNNER_POS;
	}
	// match identifier
	#[inline]
	fn jump_identifier_match(&mut self) {
		self.stat_pos = (STAT_IDENTIFIER_IDX, 0);
	}
	// match number
	#[inline]
	fn jump_number_match(&mut self) {
		self.stat_pos = (STAT_NUMBER_IDX, 0);
	}
	// match string
	#[inline]
	fn jump_string_match(&mut self) {
		self.stat_pos = (STAT_STRING_IDX, 0);
	}
	// match operators
	#[inline]
	fn jump_operator_match(&mut self) {
		self.stat_pos = (STAT_OPERATOR_IDX, 0);
	}
	// match spaces
	#[inline]
	fn jump_space_match(&mut self) {
		self.stat_pos = (STAT_SPACE_IDX, 0);
	}
	// match next handle
	#[inline]
	fn move_next_match(&mut self) {
		self.stat_pos.1 += 1;
	}
	// set new token
	#[inline]
	fn set_new_token(&mut self, token: Token) -> GenResult<()> {
		// use new token replace previous token
		let prev_token = std::mem::replace(&mut self.cur_token, token);
		// push previous token to queue
		self.add_to_queue(prev_token)
	}
	// add token to queue
	#[inline]
	fn add_to_queue(&mut self, prev_token: Token) -> GenResult<()> {
		Ok(())
	}
	// add content to token
	#[inline]
	fn add_content_to_token(&mut self, code: &[Byte]) {}
	//
	#[inline]
	fn process_handle(&mut self, code: &[Byte]) -> GenResult<()> {
		let (type_idx, inner_idx) = self.stat_pos;
		let handle = &STATE_MACHINE_HANDLES[type_idx][inner_idx];
		handle(self, code)?;
		Ok(())
	}
	/**
		* parse
	 **/
	pub fn parse(&mut self, code: &[Byte]) -> GenResult<()> {
		for (idx, &byte) in code.iter().enumerate() {
			self.cur_byte = byte;
			self.cur_idx = idx;
			self.process_handle(code)?;
		}
		Ok(())
	}
}
