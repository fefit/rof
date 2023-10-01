use crate::{
	constants::{
		INITIAL_RUNNER_POS, STAT_IDENTIFIER_IDX, STAT_NUMBER_IDX, STAT_OPERATOR_IDX, STAT_SPACE_IDX,
		STAT_STRING_IDX,
	},
	error::ParseExpError,
	types::{Byte, ByteList, GenResult, Vec2Indexs},
	utils::{is_identifier, is_identifier_beginning},
};
use anyhow::Ok;
use lazy_static::lazy_static;
use num_enum::{IntoPrimitive, TryFromPrimitive};
use std::fmt::Debug;

pub type StateRunnerHandle =
	Box<dyn for<'a, 'b> Fn(&'a mut Tokenizer, &[Byte]) -> GenResult<()> + Send + Sync>;
pub type OpStackPopHandle = Box<dyn Fn(&'static Operator) -> GenResult<bool> + Send + Sync>;
pub type Token = Box<dyn IToken + Send + Sync>;
pub trait IToken: Debug {
	fn set_end_idx(&mut self, end_idx: usize) {}
	fn add_content(&mut self, content: &[Byte], content_type: Option<u8>) -> GenResult<()> {
		Ok(())
	}
}

#[derive(Default, Debug)]
pub struct Operator {
	pub last: bool,
	pub rtl: bool,
	pub unary: bool,
	pub assign: bool,
	pub amiguity: bool,
	pub priority: u8,
	pub otype: OperatorType,
	pub symbols: ByteList,
}

#[derive(Default, Debug)]
pub enum OperatorType {
	#[default]
	Sequence,
	Addition,             // … + …
	Subtraction,          // … - …
	Multiplication,       // … * …
	Division,             // … / …
	Remainder,            // … % …
	Group,                // ( …
	ComputedMemberAccess, // [ …
	MemberAccess,         // … . …
	OptionalChaining,     // … ?. …
	PostfixIncrement,     // … ++
	PrefixIncrement,      // ++ …
	PostfixDecrement,     // … --
	PrefixDecrement,      // -- …
	LogicalNOT,           // ! …
	BitwiseNOT,           // ~ …
	UnaryPlus,            // + …
	UnaryNegation,        // - …
	Exponentiation,       // … ** …
	BitwiseLeftShift,     // … << …
	BitwiseRightShift,    // … >> …
	LessThan,             // … < …
	LessThanOrEqual,      // … <= …
	GreaterThan,          // … > …
	GreaterThanOrEqual,   // … >= …
	Equality,             // … == …
	Inequality,           // … != …
	StrictEquality,       //	… === …
	StrictInequality,     // … !== …
	BitwiseAND,           // … & …
	BitwiseXOR,           // … ^ …
	BitwiseOR,            //… | …
	LogicalAND,           // … && …
	LogicalOR,            // … || …
	NullishCoalescing,    // … ?? …
	Assign,               // … = …
	Conditional,          // … ? … : …
}

fn find_operator_index(byte: Byte) -> Option<usize> {
	for (idx, op) in OPERATORS.iter().enumerate() {
		if byte == op.symbols[0] {
			return Some(idx);
		}
	}
	None
}

lazy_static! {
	static ref OP_PAREN: Operator = {
		Operator {
			last: true,
			symbols: b"(".to_vec(),
			priority: 18,
			otype: OperatorType::Group,
			..Default::default()
		}
	};
	static ref OPERATORS: [Operator; 36] = {
		[
			Operator {
				last: true,
				symbols: b",".to_vec(),
				otype: OperatorType::Sequence,
				priority: 1,
				..Default::default()
			},
			Operator {
				last: true,
				symbols: b".".to_vec(),
				priority: 17,
				otype: OperatorType::MemberAccess,
				..Default::default()
			},

			Operator {
				last: true,
				symbols: b"[".to_vec(),
				priority: 17,
				otype: OperatorType::ComputedMemberAccess,
				..Default::default()
			},
			Operator {
				last: false,
				unary: true,
				amiguity: true,
				otype: OperatorType::UnaryPlus,
				symbols: b"+".to_vec(),
				priority: 14,
				..Default::default()
			},
			Operator {
				last: false,
				symbols: b"+".to_vec(),
				priority: 11,
				otype: OperatorType::Addition,
				..Default::default()
			},
			Operator {
				last: true,
				assign: true,
				unary: true,
				amiguity: true,
				symbols: b"++".to_vec(),
				priority: 14,
				otype: OperatorType::PrefixIncrement,
				..Default::default()
			},
			Operator {
				last: true,
				assign: true,
				unary: true,
				symbols: b"++".to_vec(),
				priority: 15,
				otype: OperatorType::PostfixIncrement,
				..Default::default()
			},
			Operator {
				last: false,
				unary: true,
				amiguity: true,
				otype: OperatorType::UnaryNegation,
				symbols: b"-".to_vec(),
				priority: 14,
				..Default::default()
			},
			Operator {
				last: false,
				symbols: b"-".to_vec(),
				priority: 11,
				otype: OperatorType::Subtraction,
				..Default::default()
			},
			Operator {
				last: true,
				assign: true,
				unary: true,
				amiguity: true,
				symbols: b"--".to_vec(),
				priority: 14,
				otype: OperatorType::PrefixDecrement,
				..Default::default()
			},
			Operator {
				last: true,
				assign: true,
				unary: true,
				symbols: b"--".to_vec(),
				priority: 15,
				otype: OperatorType::PostfixDecrement,
				..Default::default()
			},
			Operator {
				last: false,
				symbols: b"*".to_vec(),
				priority: 12,
				otype: OperatorType::Multiplication,
				..Default::default()
			},
			Operator {
				last: true,
				rtl: true,
				symbols: b"**".to_vec(),
				priority: 13,
				otype: OperatorType::Exponentiation,
				..Default::default()
			},
			Operator {
				last: true,
				symbols: b"/".to_vec(),
				priority: 12,
				otype: OperatorType::Division,
				..Default::default()
			},
			Operator {
				last: true,
				symbols: b"%".to_vec(),
				priority: 12,
				otype: OperatorType::Remainder,
				..Default::default()
			},
			Operator {
				last: false,
				symbols: b"!".to_vec(),
				unary: true,
				otype: OperatorType::LogicalNOT,
				priority: 14,
				..Default::default()
			},
			Operator {
				last: false,
				symbols: b"!=".to_vec(),
				priority: 8,
				otype: OperatorType::Inequality,
				..Default::default()
			},
			Operator {
				last: true,
				symbols: b"!==".to_vec(),
				priority: 8,
				otype: OperatorType::StrictInequality,
				..Default::default()
			},
			Operator {
				last: false,
				symbols: b"=".to_vec(),
				otype: OperatorType::Assign,
				priority: 2,
				..Default::default()
			},
			Operator {
				last: false,
				symbols: b"==".to_vec(),
				priority: 8,
				otype: OperatorType::Equality,
				..Default::default()
			},
			Operator {
				last: true,
				symbols: b"===".to_vec(),
				priority: 8,
				otype: OperatorType::StrictEquality,
				..Default::default()
			},
			Operator {
				last: false,
				symbols: b">".to_vec(),
				otype: OperatorType::GreaterThan,
				priority: 9,
				..Default::default()
			},
			Operator {
				last: true,
				symbols: b">>".to_vec(),
				priority: 10,
				otype: OperatorType::BitwiseRightShift,
				..Default::default()
			},
			Operator {
				last: true,
				symbols: b">=".to_vec(),
				priority: 9,
				otype: OperatorType::GreaterThanOrEqual,
				..Default::default()
			},
			// less than
			Operator {
				last: false,
				symbols: b"<".to_vec(),
				otype: OperatorType::LessThan,
				priority: 9,
				..Default::default()
			},
			Operator {
				last: true,
				symbols: b"<<".to_vec(),
				priority: 10,
				otype: OperatorType::BitwiseLeftShift,
				..Default::default()
			},
			Operator {
				last: true,
				symbols: b"<=".to_vec(),
				priority: 9,
				otype: OperatorType::LessThanOrEqual,
				..Default::default()
			},
			// bitwise not
			Operator {
				last: true,
				unary: true,
				symbols: b"~".to_vec(),
				otype: OperatorType::BitwiseNOT,
				priority: 14,
				..Default::default()
			},
			Operator {
				last: true,
				symbols: b"^".to_vec(),
				otype: OperatorType::BitwiseXOR,
				priority: 6,
				..Default::default()
			},
			// bitwise/logical or
			Operator {
				last: false,
				symbols: b"|".to_vec(),
				otype: OperatorType::BitwiseOR,
				priority: 5,
				..Default::default()
			},
			Operator {
				last: true,
				symbols: b"||".to_vec(),
				otype: OperatorType::LogicalOR,
				priority: 3,
				..Default::default()
			},
			// bitwise/logical and
			Operator {
				last: false,
				symbols: b"&".to_vec(),
				otype: OperatorType::BitwiseAND,
				priority: 7,
				..Default::default()
			},
			Operator {
				last: true,
				symbols: b"&&".to_vec(),
				otype: OperatorType::LogicalAND,
				priority: 4,
				..Default::default()
			},
			Operator {
				last: false,
				rtl: true,
				symbols: b"?".to_vec(),
				otype: OperatorType::Conditional,
				priority: 2,
				..Default::default()
			},
			Operator {
				last: false,
				symbols: b"?.".to_vec(),
				otype: OperatorType::OptionalChaining,
				priority: 17,
				..Default::default()
			},
			Operator {
				last: false,
				symbols: b"??".to_vec(),
				otype: OperatorType::NullishCoalescing,
				priority:3,
				..Default::default()
			},
		]
	};
	// sequence operator ,
	static ref SEQUENCE_OP_POP_HANDLE: OpStackPopHandle = {
		Box::new(|op: &Operator|{
			Ok(op.priority >= 1 && !matches!(op.otype, OperatorType::Group))
		})
	};
	// group operator )
	static ref GROUP_OP_POP_HANDLE: OpStackPopHandle = {
		Box::new(|op: &Operator|{
			Ok(!matches!(op.otype, OperatorType::Group))
		})
	};
	// computed member access operator ]
	static ref COMPUTED_OP_POP_HANDLE: OpStackPopHandle = {
		Box::new(|op: &Operator|{
			if matches!(op.otype, OperatorType::Group){
				return Err(ParseExpError::UnexpectedOperator(String::from("(")).into());
			}
			Ok(!matches!(op.otype, OperatorType::ComputedMemberAccess))
		})
	};
	// conditional operator :
	static ref CONDITIONAL_OP_POP_HANDLE: OpStackPopHandle = {
		Box::new(|op: &Operator|{
			if matches!(op.otype, OperatorType::Group){
				return Err(ParseExpError::UnexpectedOperator(String::from("(")).into());
			}
			Ok(!matches!(op.otype, OperatorType::Conditional))
		})
	};
	/** state machine */
	static ref STATE_MACHINE_HANDLES: [Vec<StateRunnerHandle>; 6] = {
		// !!keep the orders
		[
			// initial
			vec![
				// -- judge if is string
				Box::new(|tok: &mut Tokenizer, code: &[Byte]|{
					let byte = tok.cur_byte;
					let cur_idx = tok.cur_idx;
					if byte == b'"' || byte == b'\''{
						// string begin with quote
						let token = Box::new(StringToken{
							start_idx: cur_idx,
							end_idx: 0,
							quote: byte,
							content: vec![]
						});
						tok.mark_byte = byte;
						tok.mark_idx = cur_idx + 1;
						tok.set_new_token(token)?;
						tok.jump_string_match();
						// return ok
						Ok(())
					} else {
						// try next handle
						tok.move_next_match();
						tok.process_handle(code)
					}
				}),
				// -- judge if is whitespace
				Box::new(|tok: &mut Tokenizer, code: &[Byte]|{
					if tok.cur_byte.is_ascii_whitespace(){
						tok.set_new_token(Box::new(SpacesToken{
							start_idx: tok.cur_idx,
							content: vec![]
						}))?;
						tok.jump_space_match();
						Ok(())
					} else {
						// try next handle
						tok.move_next_match();
						tok.process_handle(code)
					}
				}),
				// -- judge if is number
				Box::new(|tok: &mut Tokenizer, code: &[Byte]|{
					let byte = tok.cur_byte;
					if matches!(byte, b'1'..=b'9'){
						let cur_idx = tok.cur_idx;
						tok.mark_idx = cur_idx;
						tok.mark_byte = NumberSegmentType::Integer as u8;
						tok.allow_bytes = b".eE".to_vec();
						tok.set_new_token(Box::new(NumberToken{
							start_idx: cur_idx,
							..Default::default()
						}))?;
						tok.jump_number_match();
					} else if byte == b'0'{
						tok.set_new_token(Box::new(NumberToken{
							start_idx: tok.cur_idx,
							..Default::default()
						}))?;
						tok.jump_match(STAT_NUMBER_IDX, 1);
					} else {
						// try next handle
						tok.move_next_match();
						tok.process_handle(code)?;
					}
					Ok(())
				}),
				// -- judge if is identifier
				Box::new(|tok: &mut Tokenizer, code: &[Byte]| {
					// match the identifier beginning
					if is_identifier_beginning(tok.cur_byte) {
						// jump to identifier match
						tok.set_new_token(Box::new(IdentifierToken{
							start_idx: tok.cur_idx,
							..Default::default()
						}))?;
						tok.jump_identifier_match();
						Ok(())
					} else {
						// try next handle
						tok.move_next_match();
						tok.process_handle(code)
					}
				}),
				// -- judge if is operator
				Box::new(|tok: &mut Tokenizer, code: &[Byte]| {
					// operators
					let cur_byte = tok.cur_byte;
					if cur_byte == b','{
						tok.add_sequence()
					} else if cur_byte == b'('{
						tok.open_group_op()
					} else if let Some(op_idx) = find_operator_index(cur_byte) {
						tok.mark_idx = tok.cur_idx;
						tok.cache_idx = Some(op_idx);
						tok.jump_operator_match();
						Ok(())
					} else if cur_byte == b')' {
						tok.close_group_op()
					} else if cur_byte == b']' {
						tok.close_computed_member_access_op()
					} else if cur_byte == b':' {
						tok.end_conditional_true_feature()
					} else {
						// try next handle
						tok.move_next_match();
						tok.process_handle(code)
					}
				}),
				// no token can be matched
				Box::new(|tok: &mut Tokenizer, _: &[Byte]| {
					Err(ParseExpError::UnrecognizedToken(String::from("")).into())
				})
			],
			// -- process string --
			vec![
				Box::new(|tok: &mut Tokenizer, code: &[Byte]|{
					if tok.cur_byte == tok.mark_byte{
						// @ end of the string
						let mark_idx = tok.mark_idx;
						let cur_idx = tok.cur_idx;
						// set token end index
						tok.set_token_end_idx(cur_idx+1);
						// add token content
						tok.add_content_to_token(code, mark_idx, cur_idx, None)?;
						// reset mark byte
						tok.mark_byte = b'\0';
						// set after oprand
						tok.after_operand = true;
						// initial match
						tok.jump_initial_match();
					} else if tok.cur_byte == b'\\'{
						// escape quote
						let mark_idx = tok.mark_idx;
						let cur_idx = tok.cur_idx;
						tok.add_content_to_token(code, mark_idx, cur_idx, None)?;
						tok.move_next_match();
						// set utf8 detect
						tok.cache_idx = None;
						tok.mark_idx = cur_idx + 1;
					}
					Ok(())
				}),
				Box::new(|tok: &mut Tokenizer, _: &[Byte]|{
					match tok.cache_idx{
						Some(idx) => {
							if idx == 1{
								// utf8 character end
								tok.jump_string_match();
							} else {
								// utf8 byte queue
								tok.cache_idx = Some(idx - 1);
							}
						}
						None => {
							if (tok.cur_byte >> 3) == 0b11110{
								// 4 bytes
								tok.cache_idx = Some(3);
							} else if (tok.cur_byte >> 4) == 0b1110 {
								// 3 bytes
								tok.cache_idx = Some(2);
							} else if (tok.cur_byte >> 5) == 0b110{
								// 2 bytes
								tok.cache_idx = Some(1);
							} else if tok.cur_byte >> 7 == 0{
								// ascii
								tok.jump_string_match();
							} else {
								// wrong utf8
								return Err(ParseExpError::WrontUtf8Character.into());
							}
						}
					};
					Ok(())
				}),
			],
			// -- process whitespace --
			vec![
				Box::new(|tok: &mut Tokenizer, code: &[Byte]|{
					// check if whitespace
					if tok.cur_byte.is_ascii_whitespace() {
						// just continue
						Ok(())
					} else {
						tok.add_content_to_token(code, tok.mark_idx, tok.cur_idx, None)?;
						tok.jump_initial_match();
						tok.process_handle(code)
					}
				})
			],
			// -- process numbers --
			vec![
				Box::new(|tok: &mut Tokenizer, code: &[Byte]|{
					let cur_byte = tok.cur_byte;
					if cur_byte.is_ascii_digit() {
						// just continue
					} else if tok.allow_bytes.contains(&cur_byte) {
						let mark_idx = tok.mark_idx;
						let cur_idx = tok.cur_idx;
						// set mark index
						tok.mark_idx = cur_idx + 1;
						// match byte
						match cur_byte {
							b'.' => {
								// float numbers
								tok.add_content_to_token(code, mark_idx, cur_idx, Some(tok.mark_byte))?;
								tok.mark_byte = NumberSegmentType::Float as u8;
								tok.allow_bytes = b"eE".to_vec();
							}
							b'e' | b'E' => {
								// exponent
								tok.add_content_to_token(code, mark_idx, cur_idx, Some(tok.mark_byte))?;
								tok.mark_byte = NumberSegmentType::Exponent as u8;
								tok.allow_bytes = b"-+".to_vec();
							}
							b'-' | b'+' => {
								// negative sign
								tok.add_content_to_token(code, cur_idx, cur_idx+1, Some(NumberSegmentType::ExponentSign as u8))?;
								tok.allow_bytes = vec![];
							}
							_ => unreachable!("unrecognized byte:{}", cur_byte)
						};
					} else {
						// end of number digit
						let cur_idx = tok.cur_idx;
						// set token end index
						tok.set_token_end_idx(cur_idx);
						// add content to token
						tok.add_content_to_token(code, tok.mark_idx, cur_idx, Some(tok.mark_byte))?;
						// reset mark byte and allow bytes
						tok.mark_byte = b'\0';
						tok.allow_bytes = vec![];
						// set after operand
						tok.after_operand = true;
						// jump to initial match
						tok.jump_initial_match();
						tok.process_handle(code)?;
					}
					Ok(())
				}),
				Box::new(|tok: &mut Tokenizer, code: &[Byte]|{
					let cur_idx = tok.cur_idx;
					// check if float number
					match tok.cur_byte{
						b'.' => {
							// float number
							tok.add_content_to_token(code, cur_idx - 1, cur_idx, Some(NumberSegmentType::Integer as u8))?;
							tok.mark_idx = cur_idx + 1;
							tok.mark_byte = NumberSegmentType::Float as u8;
							tok.allow_bytes = b"eE".to_vec();
							tok.jump_number_match();
						}
						b'x' | b'X' => {
							// hex number
							tok.mark_idx = cur_idx+1;
							tok.jump_match(STAT_NUMBER_IDX, 2);
						}
						b'b' | b'B' => {
							// binary number
							tok.mark_idx = cur_idx+1;
							tok.jump_match(STAT_NUMBER_IDX, 3);
						}
						b'o' | b'O' => {
							// octal number
							tok.mark_idx = cur_idx+1;
							tok.jump_match(STAT_NUMBER_IDX, 4);
						}
						_ => {
							// only number zero 0
							tok.add_content_to_token(code, cur_idx - 1, cur_idx, Some(NumberSegmentType::Integer as u8))?;
							tok.set_token_end_idx(cur_idx);
							// delegate match
							tok.jump_initial_match();
							tok.process_handle(code)?;
						}
					};
					Ok(())
				}),
				Box::new(|tok: &mut Tokenizer, code: &[Byte]|{
					// hex number
					if matches!(tok.cur_byte, b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F'){
						// just continue
						Ok(())
					} else {
						tok.add_radix_number(code, Some(NumberSegmentType::Hex as u8))
					}
				}),
				Box::new(|tok: &mut Tokenizer, code: &[Byte]|{
					// binary number
					let cur_byte = tok.cur_byte;
					if cur_byte == b'0' || cur_byte == b'1' {
						// just continue
						Ok(())
					} else {
						tok.add_radix_number(code, Some(NumberSegmentType::Binary as u8))
					}
				}),
				Box::new(|tok: &mut Tokenizer, code: &[Byte]|{
					// octal number
					if matches!(tok.cur_byte, b'0'..=b'7'){
						// just continue
						Ok(())
					} else {
						tok.add_radix_number(code, Some(NumberSegmentType::Octal as u8))
					}
				})
			],
			// identifier
			vec![
				Box::new(|tok: &mut Tokenizer, code: &[Byte]|{
					// if not identifier
					if is_identifier(tok.cur_byte) {
						// just continue
						Ok(())
					} else {
						// add identifier token
						tok.add_content_to_token(code, tok.mark_idx, tok.cur_idx, None)?;
						tok.jump_initial_match();
						tok.process_handle(code)
					}
				})
			],
			// operators
			vec![
				Box::new(|tok: &mut Tokenizer, code: &[Byte]|{
					let op_idx = tok.cache_idx.expect("operator index must exist");
					let cur_op = &OPERATORS[op_idx];
					if !cur_op.last {
						let cur_byte = tok.cur_byte;
						let mark_idx = tok.mark_idx;
						let cur_idx = tok.cur_idx;
						let len = cur_idx - mark_idx;
						let cur_op_symbols = &cur_op.symbols;
						let first_byte = cur_op_symbols[0];
						let has_same_prefix: Box<dyn Fn(&'static Operator) -> bool> = if len == 1 {
							Box::new(|_: &'_ Operator| true)
						} else {
							Box::new(|op: &'_ Operator| {
								cur_op_symbols[1..len] == op.symbols[1..len]
							})
						};
						for (idx, op) in OPERATORS[op_idx..].iter().enumerate(){
							let symbols = &op.symbols;
							// first byte must equal, if not, break the loop
							if symbols[0] != first_byte {
								break;
							}
							// symbols
							if symbols.len() > len && symbols[len] == cur_byte && (idx == 0 || has_same_prefix(op)){
								// if match the next operators
								if idx != 0 {
									tok.cache_idx = Some(op_idx + idx);
								}
								// just return
								return Ok(());
							}
						}
						// not found an operator match current byte
						if cur_op_symbols.len() != len {
							// the operator is not ended
							return Err(ParseExpError::UnmatchedOperator(String::from("")).into());
						}
					}
					tok.push_operator(cur_op)?;
					tok.jump_initial_match();
					tok.process_handle(code)
				})
			],
		]
	};
}

#[derive(Default, Debug)]
pub struct SpacesToken {
	pub start_idx: usize,
	pub content: ByteList,
}

impl IToken for SpacesToken {}
/**
 * IdentifierToken
 */
#[derive(Default, Debug)]
pub struct IdentifierToken {
	pub start_idx: usize,
	pub content: ByteList,
}

impl IToken for IdentifierToken {
	fn add_content(&mut self, content: &[Byte], _: Option<u8>) -> GenResult<()> {
		self.content.extend_from_slice(content);
		Ok(())
	}
}
/**
 * NumberToken
 */
#[derive(Debug)]
pub enum RadixNumber {
	Binary,
	Octal,
	Hex,
}

#[derive(Debug, Default)]
pub struct NormalNumber {
	pub decimal: Option<ByteList>,
	pub exponent: Option<(bool, ByteList)>,
}

#[derive(Default, Debug)]
pub enum NumberTyped {
	#[default]
	Integer,
	Normal(NormalNumber),
	Radix(RadixNumber),
}

#[derive(Default, IntoPrimitive, TryFromPrimitive)]
#[repr(u8)]
pub enum NumberSegmentType {
	#[default]
	Integer = 1,
	Float = 1 << 1,
	ExponentSign = 1 << 2,
	Exponent = 1 << 3,
	Binary = 1 << 4,
	Octal = 1 << 5,
	Hex = 1 << 6,
}

impl NumberSegmentType {
	pub fn error(&self) -> GenResult<()> {
		use NumberSegmentType::*;
		let err = match self {
			Float => {
				ParseExpError::InvalidNumberDigits(String::from("no valid digits found for number decimal"))
			}
			Exponent => ParseExpError::InvalidNumberDigits(String::from(
				"no valid digits found for number exponent",
			)),
			Binary => {
				ParseExpError::InvalidNumberDigits(String::from("no valid digits found for binary number"))
			}
			Hex => {
				ParseExpError::InvalidNumberDigits(String::from("no valid digits found for hex number"))
			}
			Octal => {
				ParseExpError::InvalidNumberDigits(String::from("no valid digits found for octal number"))
			}
			Integer | ExponentSign => unreachable!(),
		};
		Err(err.into())
	}
}

#[derive(Debug, Default)]
pub struct NumberToken {
	pub start_idx: usize,
	pub end_idx: usize,
	pub negative: bool,
	pub int: ByteList,
	pub typed: NumberTyped,
}

impl IToken for NumberToken {
	fn add_content(&mut self, content: &[Byte], content_type: Option<u8>) -> GenResult<()> {
		let content_type = content_type.unwrap();
		let seg_type = NumberSegmentType::try_from(content_type).expect("wrong content_type");
		if content.is_empty() {
			// wrong number
			return seg_type.error();
		}
		match seg_type {
			NumberSegmentType::Integer => {
				self.int.extend_from_slice(content);
			}
			NumberSegmentType::Float => {
				self.typed = NumberTyped::Normal(NormalNumber {
					decimal: Some(content.to_vec()),
					exponent: None,
				});
			}
			NumberSegmentType::ExponentSign => match &mut self.typed {
				NumberTyped::Integer => {
					self.typed = NumberTyped::Normal(NormalNumber {
						decimal: None,
						exponent: Some((content[0] == b'-', vec![])),
					});
				}
				NumberTyped::Normal(number) => {
					number.exponent = Some((content[0] == b'-', vec![]));
				}
				_ => unreachable!(""),
			},
			NumberSegmentType::Exponent => match &mut self.typed {
				NumberTyped::Integer => {
					// no float & no sign
					self.typed = NumberTyped::Normal(NormalNumber {
						decimal: None,
						exponent: Some((false, content.to_vec())),
					});
				}
				NumberTyped::Normal(number) => {
					number.exponent = Some((
						number.exponent.as_ref().map(|exp| exp.0).unwrap_or(false),
						content.to_vec(),
					));
				}
				_ => unreachable!(),
			},
			NumberSegmentType::Hex => {
				self.int.extend_from_slice(content);
				self.typed = NumberTyped::Radix(RadixNumber::Hex);
			}
			NumberSegmentType::Binary => {
				self.int.extend_from_slice(content);
				self.typed = NumberTyped::Radix(RadixNumber::Binary);
			}
			NumberSegmentType::Octal => {
				self.int.extend_from_slice(content);
				self.typed = NumberTyped::Radix(RadixNumber::Octal);
			}
		};
		Ok(())
	}
}

/**
 * StringToken
 */
#[derive(Default, Debug)]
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
	fn add_content(&mut self, content: &[Byte], _: Option<u8>) -> GenResult<()> {
		self.content.extend_from_slice(content);
		Ok(())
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
#[derive(Debug)]
pub struct Tokenizer {
	pub after_operand: bool,
	pub mark_idx: usize,
	pub cur_idx: usize,
	pub cache_idx: Option<usize>,
	pub mark_byte: Byte,
	pub cur_byte: Byte,
	pub allow_bytes: ByteList,
	pub stat_pos: Vec2Indexs,
	pub cur_token: Token,
	pub queue: Vec<Token>,
	pub op_stack: Vec<&'static Operator>,
}

impl Default for Tokenizer {
	fn default() -> Self {
		Tokenizer {
			after_operand: false,
			cur_idx: 0,
			mark_idx: 0,
			cache_idx: None,
			cur_byte: b'\0',
			mark_byte: b'\0',
			allow_bytes: vec![],
			stat_pos: INITIAL_RUNNER_POS,
			cur_token: Box::<SpacesToken>::default(),
			queue: vec![],
			op_stack: vec![],
		}
	}
}

impl Tokenizer {
	#[inline]
	fn jump_match(&mut self, type_idx: usize, inner_idx: usize) {
		self.stat_pos = (type_idx, inner_idx);
	}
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
		self.queue.push(prev_token);
		Ok(())
	}
	// add content to token
	#[inline]
	fn add_content_to_token(
		&mut self,
		code: &[Byte],
		start_idx: usize,
		end_idx: usize,
		content_type: Option<u8>,
	) -> GenResult<()> {
		let content = if start_idx != end_idx {
			&code[start_idx..end_idx]
		} else {
			&[]
		};
		self.cur_token.add_content(content, content_type)
	}
	#[inline]
	fn add_radix_number(&mut self, code: &[Byte], radix: Option<u8>) -> GenResult<()> {
		let cur_idx = self.cur_idx;
		self.add_content_to_token(code, self.mark_idx, cur_idx, radix)?;
		self.set_token_end_idx(cur_idx);
		// set after operand
		self.after_operand = true;
		// start initial match
		self.jump_initial_match();
		self.process_handle(code)
	}
	// set token end index
	#[inline]
	fn set_token_end_idx(&mut self, end_idx: usize) {
		self.cur_token.set_end_idx(end_idx);
	}
	// process current byte
	#[inline]
	fn process_handle(&mut self, code: &[Byte]) -> GenResult<()> {
		let (type_idx, inner_idx) = self.stat_pos;
		let handle = &STATE_MACHINE_HANDLES[type_idx][inner_idx];
		handle(self, code)?;
		Ok(())
	}

	#[inline]
	fn add_sequence(&mut self) -> GenResult<()> {
		let _ = self.pop_op_stack_eles(&SEQUENCE_OP_POP_HANDLE, false)?;
		self.after_operand = false;
		Ok(())
	}

	#[inline]
	fn open_group_op(&mut self) -> GenResult<()> {
		self.op_stack.push(&OP_PAREN);
		self.after_operand = false;
		Ok(())
	}

	#[inline]
	fn close_computed_member_access_op(&mut self) -> GenResult<()> {
		if !self.pop_op_stack_eles(&COMPUTED_OP_POP_HANDLE, true)? {
			return Err(ParseExpError::UnmatchedOperator(String::from("]")).into());
		}
		self.after_operand = true;
		Ok(())
	}

	#[inline]
	fn close_group_op(&mut self) -> GenResult<()> {
		if !self.pop_op_stack_eles(&GROUP_OP_POP_HANDLE, true)? {
			return Err(ParseExpError::UnmatchedOperator(String::from(")")).into());
		}
		self.after_operand = true;
		Ok(())
	}

	#[inline]
	fn end_conditional_true_feature(&mut self) -> GenResult<()> {
		if !self.pop_op_stack_eles(&CONDITIONAL_OP_POP_HANDLE, true)? {
			return Err(ParseExpError::UnmatchedOperator(String::from("?")).into());
		}
		self.after_operand = false;
		Ok(())
	}

	#[inline]
	fn pop_op_stack_eles(
		&mut self,
		pop_handle: &OpStackPopHandle,
		pop_stop: bool,
	) -> GenResult<bool> {
		let total = self.op_stack.len();
		let mut last_index = total;
		let mut found = false;
		while last_index != 0 {
			last_index -= 1;
			let last_op = self.op_stack[last_index];
			let need_pop = pop_handle(last_op)?;
			if need_pop {
				self.add_op_to_output(last_op)?;
				self.op_stack.pop();
			} else {
				found = true;
				if pop_stop {
					self.add_op_to_output(last_op)?;
					self.op_stack.pop();
				}
				break;
			}
		}
		Ok(found)
	}

	#[inline]
	fn push_operator(&mut self, mut op: &'static Operator) -> GenResult<()> {
		let op_idx = self.cache_idx.expect("");
		let op_stack = &mut self.op_stack;
		if self.after_operand {
			// fix amibiguous operator
			// ** unary plus -> addition
			// ** prefix increment -> postfix increment
			// ** the same for '-' & '--'
			if op.amiguity {
				op = &OPERATORS[op_idx + 1];
			}
			// after operand should binary operator
			if op.unary {
				if matches!(
					op.otype,
					OperatorType::PostfixIncrement | OperatorType::PostfixDecrement
				) {
					// only ++ and -- are allowed
					// but continuous mixed ++/-- are not allowed
					if let Some(last_op) = op_stack.last() {
						if matches!(
							last_op.otype,
							OperatorType::PostfixIncrement
								| OperatorType::PostfixDecrement
								| OperatorType::PrefixIncrement
								| OperatorType::PrefixDecrement
						) {
							return Err(ParseExpError::UnexpectedOperator(String::from("")).into());
						}
					}
				} else {
					// wrong unary operators
					return Err(ParseExpError::UnexpectedOperator(String::from("")).into());
				}
			} else {
				// binary operator
				self.after_operand = false;
			}
		} else {
			// after binary operator, only allow unary operators
			if !op.unary {
				return Err(ParseExpError::UnexpectedOperator(String::from("")).into());
			}
		}
		let cur_priority = op.priority;
		let pop_handle: OpStackPopHandle = if op.rtl {
			Box::new(move |op| Ok(op.priority > cur_priority))
		} else {
			Box::new(move |op| Ok(op.priority >= cur_priority))
		};
		// pop operators
		let _ = self.pop_op_stack_eles(&pop_handle, false)?;
		// add current operator
		self.op_stack.push(op);
		// return
		Ok(())
	}

	#[inline]
	fn add_op_to_output(&mut self, op: &Operator) -> GenResult<()> {
		Ok(())
	}
	/**
	 * new tokenizer instance
	 */
	pub fn new() -> Self {
		Tokenizer::default()
	}
	/**
		* parse
	 **/
	pub fn parse<C: AsRef<[Byte]>>(&mut self, code: C) -> GenResult<()> {
		let ref_code = code.as_ref();
		for (idx, &byte) in ref_code.iter().enumerate() {
			self.cur_byte = byte;
			self.cur_idx = idx;
			self.process_handle(ref_code)?;
		}
		Ok(())
	}
}
