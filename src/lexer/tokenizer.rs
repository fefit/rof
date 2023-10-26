use crate::{
	constants::{
		INITIAL_RUNNER_POS, NUM_EXIST_DOT, NUM_EXIST_EXP, STAT_IDENTIFIER_IDX, STAT_NUMBER_IDX,
		STAT_OPERATOR_IDX, STAT_SPACE_IDX, STAT_STRING_IDX,
	},
	error::ParseExpError,
	types::{Byte, ByteList, CowByteList, GenResult, Vec2Indexs},
	utils::{digits_to_number, is_identifier, is_identifier_beginning},
};
use anyhow::Ok;
use lazy_static::lazy_static;
use num_enum::{IntoPrimitive, TryFromPrimitive};
use std::{borrow::Cow, fmt::Debug};

use super::exp::{Identifier, NumberLiteral, StringLiteral, TypedExp};

pub type StateRunnerHandle =
	Box<dyn for<'s> Fn(&mut Tokenizer, &'s [Byte], &mut Token<'s>) -> GenResult<()> + Send + Sync>;
pub type OpStackPopHandle = Box<dyn Fn(&'static Operator) -> GenResult<bool> + Send + Sync>;
pub type Token<'s> = Box<dyn IToken<'s>>;
pub trait IToken<'s>: Debug + 's {
	fn set_end_idx(&mut self, _end_idx: usize) {}
	fn is_space(&self) -> bool {
		false
	}
	fn add_content(&mut self, _content: &'s [Byte], _content_type: Option<u8>) -> GenResult<()> {
		Ok(())
	}
	fn typed(&self) -> TypedExp;
}

const OP_COLON_PRIORITY: u8 = 2;

#[derive(Default, Debug)]
pub struct Operator {
	pub last: bool,
	pub rtl: bool,
	pub unary: bool,
	pub assign: bool,
	pub amiguity: bool,
	pub pair: bool,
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
	FunctionCall,         // (…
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
	Conditional,          // … ? …
	Colon,                // … ? … : …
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
	static ref GLOBAL_EMPTY_BYTES: ByteList = {
		vec![]
	};
	static ref OP_PAREN_FNCALL: Operator = {
		Operator {
			last: true,
			pair: true,
			symbols: b"(".to_vec(),
			priority: 18,
			otype: OperatorType::Group,
			..Default::default()
		}
	};
	static ref OP_PAREN_GROUP: Operator = {
		Operator {
			last: true,
			pair: true,
			symbols: b"(".to_vec(),
			priority: 17,
			otype: OperatorType::FunctionCall,
			..Default::default()
		}
	};
	static ref OP_COLON: Operator = {
		Operator {
			last: true,
			rtl: true,
			symbols: b":".to_vec(),
			otype: OperatorType::Colon,
			priority: OP_COLON_PRIORITY,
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
				pair: true,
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
				last: true,
				symbols: b"?.".to_vec(),
				otype: OperatorType::OptionalChaining,
				priority: 17,
				..Default::default()
			},
			Operator {
				last: true,
				symbols: b"??".to_vec(),
				otype: OperatorType::NullishCoalescing,
				priority:3,
				..Default::default()
			},

		]
	};
	// ')' group operator
	static ref OP_RIGHT_PAREN_POP_HANDLE: OpStackPopHandle = {
		Box::new(|op: &Operator|{
			// find matched operator
			if op.symbols[0] == b'('{
				return Ok(false);
			}
			// unmatched pair
			if op.pair {
				return Err(ParseExpError::UnexpectedOperator(String::from("")).into());
			}
			// pop all operators
			Ok(true)
		})
	};
	// ']' computed member access operator
	static ref OP_RIGHT_SQUARE_BRACKET_POP_HANDLE: OpStackPopHandle = {
		Box::new(|op: &Operator|{
			// find matched operator
			if matches!(op.otype, OperatorType::ComputedMemberAccess){
				return Ok(false);
			}
			// unmatched pair
			if op.pair {
				return Err(ParseExpError::UnexpectedOperator(String::from("")).into());
			}
			// pop all operators
			Ok(!matches!(op.otype, OperatorType::ComputedMemberAccess))
		})
	};
	// ':' conditional operator
	static ref OP_COLON_POP_HANDLE: OpStackPopHandle = {
		Box::new(|op: &Operator|{
			// find the match operator
			if matches!(op.otype, OperatorType::Conditional){
				return Ok(false);
			}
			// unmatched pair
			if op.pair {
				return Err(ParseExpError::UnexpectedOperator(String::from("")).into());
			}
			// until operator's priority less than or equal
			Ok(op.priority > OP_COLON_PRIORITY)
		})
	};
	/** state machine */
	static ref STATE_MACHINE_HANDLES: [Vec<StateRunnerHandle>; 6] = {
		// !!keep the orders
		[
			// initial
			vec![
				// -- judge if is string
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token|{
					let byte = tok.cur_byte;
					let cur_idx = tok.cur_idx;
					if byte == b'"' || byte == b'\''{
						// string begin with quote
						let new_token = Box::new(StringToken{
							start_idx: cur_idx,
							end_idx: 0,
							quote: byte,
							content: Cow::Borrowed(&GLOBAL_EMPTY_BYTES)
						});
						tok.mark_byte = byte;
						tok.mark_idx = cur_idx + 1;
						tok.after_operand = true;
						tok.set_new_token(token, new_token)?;
						tok.jump_string_match();
						// return ok
						Ok(())
					} else {
						// try next handle
						tok.move_next_match();
						tok.process_handle(code, token)
					}
				}),
				// -- judge if is whitespace
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token|{
					if tok.cur_byte.is_ascii_whitespace(){
						tok.set_new_token(token, Box::new(SpacesToken{
							start_idx: tok.cur_idx,
							content: Cow::Borrowed(&code[0..0])
						}))?;
						tok.jump_space_match();
						Ok(())
					} else {
						// try next handle
						tok.move_next_match();
						tok.process_handle(code, token)
					}
				}),
				// -- judge if is number
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token|{
					let byte = tok.cur_byte;
					if matches!(byte, b'1'..=b'9'){
						let cur_idx = tok.cur_idx;
						tok.mark_idx = cur_idx;
						tok.mark_byte = NumberSegmentType::Integer as u8;
						// set after oprand
						tok.after_operand = true;
						tok.set_new_token(token, Box::new(NumberToken{
							start_idx: cur_idx,
							..Default::default()
						}))?;
						tok.jump_number_match();
					} else if byte == b'0'{
						tok.set_new_token(token, Box::new(NumberToken{
							start_idx: tok.cur_idx,
							..Default::default()
						}))?;
						tok.after_operand = true;
						tok.jump_match(STAT_NUMBER_IDX, 1);
					} else {
						// try next handle
						tok.move_next_match();
						tok.process_handle(code, token)?;
					}
					Ok(())
				}),
				// -- judge if is identifier
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token| {
					// match the identifier beginning
					if is_identifier_beginning(tok.cur_byte) {
						let cur_idx = tok.cur_idx;
						tok.mark_idx = cur_idx;
						tok.after_operand = true;
						// jump to identifier match
						tok.set_new_token(token, Box::new(IdentifierToken{
							start_idx: cur_idx,
							..Default::default()
						}))?;
						tok.jump_identifier_match();
						Ok(())
					} else {
						// try next handle
						tok.move_next_match();
						tok.process_handle(code, token)
					}
				}),
				// -- judge if is operator
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token| {
					// operators
					let cur_byte = tok.cur_byte;
					if cur_byte == b'('{
						tok.add_op_left_round_bracket()
					} else if let Some(op_idx) = find_operator_index(cur_byte) {
						tok.mark_idx = tok.cur_idx;
						tok.cache_idx = Some(op_idx);
						tok.jump_operator_match();
						Ok(())
					} else if cur_byte == b')' {
						tok.add_op_right_round_bracket()
					} else if cur_byte == b']' {
						tok.add_op_right_square_bracket()
					} else if cur_byte == b':' {
						tok.add_op_colon()
					} else {
						// try next handle
						tok.move_next_match();
						tok.process_handle(code, token)
					}
				}),
				// no token can be matched
				Box::new(|tok: &mut Tokenizer, _, _| {
					Err(ParseExpError::UnrecognizedToken(format!("{}", tok.cur_byte)).into())
				})
			],
			// -- process string --
			vec![
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token|{
					if tok.cur_byte == tok.mark_byte{
						// @ end of the string
						let mark_idx = tok.mark_idx;
						let cur_idx = tok.cur_idx;
						// set token end index
						token.set_end_idx(cur_idx+1);
						// add token content
						tok.add_content_to_token(code, token, mark_idx, cur_idx, None)?;
						// reset mark byte
						tok.mark_byte = b'\0';
						// initial match
						tok.jump_initial_match();
					} else if tok.cur_byte == b'\\'{
						// escape quote
						let mark_idx = tok.mark_idx;
						let cur_idx = tok.cur_idx;
						tok.add_content_to_token(code, token, mark_idx, cur_idx, None)?;
						tok.move_next_match();
						// set utf8 detect
						tok.cache_idx = None;
						tok.mark_idx = cur_idx + 1;
					}
					Ok(())
				}),
				Box::new(|tok: &mut Tokenizer, _, _|{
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
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token|{
					// check if whitespace
					if tok.cur_byte.is_ascii_whitespace() {
						// just continue
						Ok(())
					} else {
						tok.add_content_to_token(code, token, tok.mark_idx, tok.cur_idx, None)?;
						tok.jump_initial_match();
						tok.process_handle(code, token)
					}
				})
			],
			// -- process numbers --
			vec![
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token|{
					let cur_byte = tok.cur_byte;
					let cur_stat = tok.stat;
					if cur_byte.is_ascii_digit() {
						// continue when byte is digit
					} else {
						let mark_idx = tok.mark_idx;
						let cur_idx = tok.cur_idx;
						// match byte
						match cur_byte {
							b'_' => {
								// jump to must digit
								tok.jump_match(STAT_NUMBER_IDX, 2);
							}
							b'.' if (cur_stat & NUM_EXIST_DOT) == 0   => {
								// float numbers
								tok.add_content_to_token(code, token, mark_idx, cur_idx, Some(tok.mark_byte))?;
								tok.mark_byte = NumberSegmentType::Float as u8;
								// set mark index
								tok.mark_idx = cur_idx + 1;
								// set can not be dot again
								tok.stat = cur_stat | NUM_EXIST_DOT;
								// jump to must digit
								tok.jump_match(STAT_NUMBER_IDX, 2);
							}
							b'e' | b'E' if (cur_stat & NUM_EXIST_EXP) == 0 => {
								// exponent
								tok.add_content_to_token(code, token, mark_idx, cur_idx, Some(tok.mark_byte))?;
								tok.mark_byte = NumberSegmentType::Exponent as u8;
								// set mark index
								tok.mark_idx = cur_idx + 1;
								// set can not be exponent again
								tok.stat = cur_stat | NUM_EXIST_EXP;
								// jump to exponent match
								tok.jump_match(STAT_NUMBER_IDX, 3);
							}
							_ => {
								// set token end index
								token.set_end_idx(cur_idx);
								// add content to token
								tok.add_content_to_token(code, token, mark_idx, cur_idx, Some(tok.mark_byte))?;
								// reset mark byte and allow bytes
								tok.mark_byte = b'\0';
								// jump to initial match
								tok.jump_initial_match();
								tok.process_handle(code, token)?;
							}
						};
					}
					Ok(())
				}),
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token|{
					let cur_idx = tok.cur_idx;
					// check if float number
					match tok.cur_byte{
						b'.' => {
							// float number
							tok.add_content_to_token(code, token, cur_idx - 1, cur_idx, Some(NumberSegmentType::Integer as u8))?;
							tok.mark_idx = cur_idx + 1;
							tok.mark_byte = NumberSegmentType::Float as u8;
							// set can not be dot again
							tok.stat |= NUM_EXIST_DOT;
							// must digit number
							tok.jump_match(STAT_NUMBER_IDX, 2);
						}
						b'x' | b'X' => {
							// hex number
							tok.mark_idx = cur_idx+1;
							tok.stat = 1;
							tok.jump_match(STAT_NUMBER_IDX, 4);
						}
						b'b' | b'B' => {
							// binary number
							tok.mark_idx = cur_idx+1;
							tok.stat = 1;
							tok.jump_match(STAT_NUMBER_IDX, 5);
						}
						b'o' | b'O' => {
							// octal number
							tok.mark_idx = cur_idx+1;
							tok.stat = 1;
							tok.jump_match(STAT_NUMBER_IDX, 6);
						}
						b'e' | b'E' => {
							// exponent
							tok.mark_idx = cur_idx+1;
							tok.mark_byte = NumberSegmentType::Exponent as u8;
							// set can not be exponent/dot again
							tok.stat |= NUM_EXIST_DOT | NUM_EXIST_EXP;
							// jump to exponent match
							tok.jump_match(STAT_NUMBER_IDX, 3);
						}
						_ => {
							// only number zero 0
							tok.add_content_to_token(code, token, cur_idx - 1, cur_idx, Some(NumberSegmentType::Integer as u8))?;
							token.set_end_idx(cur_idx);
							// delegate match
							tok.jump_initial_match();
							tok.process_handle(code, token)?;
						}
					};
					Ok(())
				}),
				// must digit number
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token|{
					// digit
					if tok.cur_byte.is_ascii_digit() {
						// continue number match
						tok.jump_number_match();
						// return
						Ok(())
					} else {
						// return error when not digit
						return Err(ParseExpError::UnrecognizedToken(String::from("")).into());
					}
				}),
				// exponent sign
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token|{
					// digit
					if tok.cur_byte.is_ascii_digit() {
						// continue number match
						tok.jump_number_match();
						// return
						Ok(())
					} else {
						// sign
						if matches!(tok.cur_byte, b'-' | b'+') {
							let cur_idx = tok.cur_idx;
							let next_idx = cur_idx + 1;
							// exponent sign
							tok.add_content_to_token(code, token, cur_idx, next_idx, Some(NumberSegmentType::ExponentSign as u8))?;
							// update mark index
							tok.mark_idx = next_idx;
							// jump to must digit
							tok.jump_match(STAT_NUMBER_IDX, 2);
							// return
							return Ok(());
						}
						return Err(ParseExpError::UnrecognizedToken(String::from("")).into());
					}
				}),
				// hex number parsing
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token|{
					// hex number
					if matches!(tok.cur_byte, b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F'){
						// set tok.stat
						tok.stat = 0;
						Ok(())
					} else if tok.stat == 0 {
						if tok.cur_byte == b'_'{
							tok.stat = 1;
							Ok(())
						} else {
							tok.add_radix_number(code, token, Some(NumberSegmentType::Hex as u8))
						}
					} else {
						Err(ParseExpError::UnrecognizedToken(String::from("_")).into())
					}
				}),
				// binary number parsing
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token|{
					// binary number
					let cur_byte = tok.cur_byte;
					if cur_byte == b'0' || cur_byte == b'1' {
						tok.stat = 0;
						// just continue
						Ok(())
					} else if tok.stat == 0 {
						if tok.cur_byte == b'_'{
							tok.stat = 1;
							Ok(())
						} else {
							tok.add_radix_number(code, token, Some(NumberSegmentType::Binary as u8))
						}
					} else {
						Err(ParseExpError::UnrecognizedToken(String::from("_")).into())
					}
				}),
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token|{
					// octal number
					if matches!(tok.cur_byte, b'0'..=b'7'){
						tok.stat = 0;
						// just continue
						Ok(())
					} else if tok.stat == 0 {
						if tok.cur_byte == b'_'{
							tok.stat = 1;
							Ok(())
						} else {
							tok.add_radix_number(code, token, Some(NumberSegmentType::Binary as u8))
						}
					} else {
						Err(ParseExpError::UnrecognizedToken(String::from("_")).into())
					}
				})
			],
			// identifier
			vec![
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token|{
					// if not identifier
					if is_identifier(tok.cur_byte) {
						// just continue
						Ok(())
					} else {
						// add identifier token
						tok.add_content_to_token(code, token, tok.mark_idx, tok.cur_idx, None)?;
						tok.jump_initial_match();
						tok.process_handle(code, token)
					}
				})
			],
			// operators
			vec![
				Box::new(|tok: &mut Tokenizer, code: &[Byte], token: &mut Token|{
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
					tok.process_handle(code, token)
				})
			],
		]
	};
}

#[derive(Debug)]
pub struct OperatorToken {
	pub start_idx: usize,
	pub op: &'static Operator,
}

impl OperatorToken {
	fn new(op: &'static Operator, end_idx: usize) -> Self {
		OperatorToken {
			start_idx: end_idx - op.symbols.len(),
			op,
		}
	}
}

impl<'s> IToken<'s> for OperatorToken {
	fn typed(&self) -> TypedExp {
		unreachable!("space token should not appear in expression")
	}
}

#[derive(Default, Debug)]
pub struct SpacesToken<'s> {
	pub start_idx: usize,
	pub content: CowByteList<'s>,
}

impl<'s> IToken<'s> for SpacesToken<'s> {
	fn typed(&self) -> TypedExp {
		unreachable!("space token should not appear in expression")
	}
	fn is_space(&self) -> bool {
		true
	}
}

/**
 * IdentifierToken
 */
#[derive(Default, Debug)]
pub struct IdentifierToken<'s> {
	pub start_idx: usize,
	pub content: CowByteList<'s>,
}

impl<'s> IToken<'s> for IdentifierToken<'s> {
	fn add_content(&mut self, content: &'s [Byte], _: Option<u8>) -> GenResult<()> {
		self.content = Cow::Borrowed(content);
		Ok(())
	}
	fn typed(&self) -> TypedExp {
		TypedExp::Ident(Identifier {
			value: std::str::from_utf8(&self.content).unwrap().to_string(),
		})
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

impl RadixNumber {
	fn radix(&self) -> u64 {
		match self {
			RadixNumber::Binary => 2,
			RadixNumber::Hex => 16,
			RadixNumber::Octal => 8,
		}
	}
}

#[derive(Debug, Default)]
pub struct NormalNumber<'s> {
	pub decimal: Option<CowByteList<'s>>,
	pub exponent: Option<(bool, CowByteList<'s>)>,
}

#[derive(Default, Debug)]
pub enum NumberEnum<'s> {
	#[default]
	Integer,
	Normal(NormalNumber<'s>),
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
pub struct NumberToken<'s> {
	pub start_idx: usize,
	pub end_idx: usize,
	pub int: CowByteList<'s>,
	pub r#type: NumberEnum<'s>,
}

impl<'s> IToken<'s> for NumberToken<'s> {
	fn add_content(&mut self, content: &'s [Byte], content_type: Option<u8>) -> GenResult<()> {
		let content_type = content_type.unwrap();
		let seg_type = NumberSegmentType::try_from(content_type).expect("wrong content_type");
		if content.is_empty() {
			// wrong number
			return seg_type.error();
		}
		match seg_type {
			NumberSegmentType::Integer => {
				self.int = Cow::Borrowed(content);
			}
			NumberSegmentType::Float => {
				self.r#type = NumberEnum::Normal(NormalNumber {
					decimal: Some(Cow::Borrowed(content)),
					exponent: None,
				});
			}
			NumberSegmentType::ExponentSign => match &mut self.r#type {
				NumberEnum::Integer => {
					self.r#type = NumberEnum::Normal(NormalNumber {
						decimal: None,
						exponent: Some((content[0] == b'-', Cow::Borrowed(&GLOBAL_EMPTY_BYTES))),
					});
				}
				NumberEnum::Normal(number) => {
					number.exponent = Some((content[0] == b'-', Cow::Borrowed(&GLOBAL_EMPTY_BYTES)));
				}
				_ => unreachable!(""),
			},
			NumberSegmentType::Exponent => match &mut self.r#type {
				NumberEnum::Integer => {
					// no float & no sign
					self.r#type = NumberEnum::Normal(NormalNumber {
						decimal: None,
						exponent: Some((false, Cow::Borrowed(content))),
					});
				}
				NumberEnum::Normal(number) => {
					number.exponent = Some((
						number.exponent.as_ref().map(|exp| exp.0).unwrap_or(false),
						Cow::Borrowed(content),
					));
				}
				_ => unreachable!(),
			},
			NumberSegmentType::Hex => {
				self.int = Cow::Borrowed(content);
				self.r#type = NumberEnum::Radix(RadixNumber::Hex);
			}
			NumberSegmentType::Binary => {
				self.int = Cow::Borrowed(content);
				self.r#type = NumberEnum::Radix(RadixNumber::Binary);
			}
			NumberSegmentType::Octal => {
				self.int = Cow::Borrowed(content);
				self.r#type = NumberEnum::Radix(RadixNumber::Octal);
			}
		};
		Ok(())
	}
	fn typed(&self) -> TypedExp {
		let (is_int, value) = match &self.r#type {
			NumberEnum::Radix(radix) => {
				let value = digits_to_number(&self.int, radix.radix()).0 as f64;
				(true, value)
			}
			NumberEnum::Integer => {
				let value = digits_to_number(&self.int, 10).0 as f64;
				(true, value)
			}
			NumberEnum::Normal(num) => {
				let mut value = digits_to_number(&self.int, 10).0 as f64;
				let mut is_int = true;
				// decimal
				if let Some(dc) = &num.decimal {
					is_int = false;
					let (decimal, exp) = digits_to_number(dc, 10);
					value += decimal as f64 / u64::pow(10, exp) as f64;
				}
				// exponent
				if let Some((negative, ep)) = &num.exponent {
					let exponent = digits_to_number(ep, 10).0 as u32;
					let negative = *negative;
					if negative && is_int {
						is_int = false;
					}
					if negative {
						value /= u64::pow(10, exponent) as f64;
					} else {
						value *= u64::pow(10, exponent) as f64;
					}
				}
				(is_int, value)
			}
		};
		TypedExp::Number(NumberLiteral { is_int, value })
	}
}

/**
 * StringToken
 */
#[derive(Default, Debug)]
pub struct StringToken<'s> {
	pub start_idx: usize,
	pub end_idx: usize,
	pub quote: Byte,
	pub content: CowByteList<'s>,
}

impl<'s> IToken<'s> for StringToken<'s> {
	fn set_end_idx(&mut self, end_idx: usize) {
		self.end_idx = end_idx;
	}
	fn add_content(&mut self, content: &'s [Byte], _: Option<u8>) -> GenResult<()> {
		self.content = Cow::Borrowed(content);
		Ok(())
	}
	fn typed(&self) -> TypedExp {
		let value = std::str::from_utf8(&self.content).unwrap().to_string();
		TypedExp::String(StringLiteral { value })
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
	pub stat: u8,
	pub mark_idx: usize,
	pub cur_idx: usize,
	pub cache_idx: Option<usize>,
	pub mark_byte: Byte,
	pub cur_byte: Byte,
	pub proc_pos: Vec2Indexs,
	pub queue: Vec<TypedExp>,
	pub op_token_stack: Vec<OperatorToken>,
}

impl Default for Tokenizer {
	fn default() -> Self {
		Tokenizer {
			after_operand: false,
			stat: 0,
			cur_idx: 0,
			mark_idx: 0,
			cache_idx: None,
			cur_byte: b'\0',
			mark_byte: b'\0',
			proc_pos: INITIAL_RUNNER_POS,
			queue: vec![],
			op_token_stack: vec![],
		}
	}
}

impl Tokenizer {
	#[inline]
	fn jump_match(&mut self, type_idx: usize, inner_idx: usize) {
		self.proc_pos = (type_idx, inner_idx);
	}

	// match initial
	#[inline]
	fn jump_initial_match(&mut self) {
		self.proc_pos = INITIAL_RUNNER_POS;
	}

	// match identifier
	#[inline]
	fn jump_identifier_match(&mut self) {
		self.proc_pos = (STAT_IDENTIFIER_IDX, 0);
	}

	// match number
	#[inline]
	fn jump_number_match(&mut self) {
		self.proc_pos = (STAT_NUMBER_IDX, 0);
	}

	// match string
	#[inline]
	fn jump_string_match(&mut self) {
		self.proc_pos = (STAT_STRING_IDX, 0);
	}

	// match operators
	#[inline]
	fn jump_operator_match(&mut self) {
		self.proc_pos = (STAT_OPERATOR_IDX, 0);
	}

	// match spaces
	#[inline]
	fn jump_space_match(&mut self) {
		self.proc_pos = (STAT_SPACE_IDX, 0);
	}

	// match next handle
	#[inline]
	fn move_next_match(&mut self) {
		self.proc_pos.1 += 1;
	}

	// set new token
	#[inline]
	fn set_new_token<'s>(
		&mut self,
		prev_token: &mut Token<'s>,
		new_token: Token<'s>,
	) -> GenResult<()> {
		// use new token replace previous token
		let prev_token = std::mem::replace(prev_token, new_token);
		// push previous token to queue
		self.add_to_queue(prev_token)
	}

	// add token to queue
	#[inline]
	fn add_to_queue(&mut self, prev_token: Token) -> GenResult<()> {
		if !prev_token.is_space() {
			self.queue.push(prev_token.typed());
		}
		Ok(())
	}

	// add content to token
	#[inline]
	fn add_content_to_token<'s>(
		&mut self,
		code: &'s [Byte],
		token: &mut Token<'s>,
		start_idx: usize,
		end_idx: usize,
		content_type: Option<u8>,
	) -> GenResult<()> {
		let content = if start_idx != end_idx {
			&code[start_idx..end_idx]
		} else {
			&[]
		};
		token.add_content(content, content_type)
	}

	// add radix number
	#[inline]
	fn add_radix_number<'s>(
		&mut self,
		code: &'s [Byte],
		token: &mut Token<'s>,
		radix: Option<u8>,
	) -> GenResult<()> {
		let cur_idx = self.cur_idx;
		self.add_content_to_token(code, token, self.mark_idx, cur_idx, radix)?;
		token.set_end_idx(cur_idx);
		// start initial match
		self.jump_initial_match();
		self.process_handle(code, token)
	}

	// process current byte
	#[inline]
	fn process_handle<'s>(&mut self, code: &'s [Byte], token: &mut Token<'s>) -> GenResult<()> {
		let (type_idx, inner_idx) = self.proc_pos;
		let handle = &STATE_MACHINE_HANDLES[type_idx][inner_idx];
		handle(self, code, token)?;
		Ok(())
	}

	#[inline]
	fn add_op_left_round_bracket(&mut self) -> GenResult<()> {
		let op: &'static Operator = if self.after_operand {
			// should be function call
			&OP_PAREN_FNCALL
		} else {
			&OP_PAREN_GROUP
		};
		self
			.op_token_stack
			.push(OperatorToken::new(op, self.cur_idx));
		self.after_operand = false;
		self.jump_initial_match();
		Ok(())
	}

	#[inline]
	fn add_op_right_square_bracket(&mut self) -> GenResult<()> {
		if !self.pop_op_stack_eles(&OP_RIGHT_SQUARE_BRACKET_POP_HANDLE, true)? {
			return Err(ParseExpError::UnmatchedOperator(String::from("]")).into());
		}
		self.after_operand = true;
		self.jump_initial_match();
		Ok(())
	}

	#[inline]
	fn add_op_right_round_bracket(&mut self) -> GenResult<()> {
		if !self.pop_op_stack_eles(&OP_RIGHT_PAREN_POP_HANDLE, true)? {
			return Err(ParseExpError::UnmatchedOperator(String::from(")")).into());
		}
		self.after_operand = true;
		self.jump_initial_match();
		Ok(())
	}

	#[inline]
	fn add_op_colon(&mut self) -> GenResult<()> {
		if !self.pop_op_stack_eles(&OP_COLON_POP_HANDLE, false)? {
			return Err(ParseExpError::UnmatchedOperator(String::from(":")).into());
		}
		self.after_operand = false;
		self.jump_initial_match();
		Ok(())
	}

	#[inline]
	fn pop_op_stack_eles(
		&mut self,
		pop_handle: &OpStackPopHandle,
		pop_stop: bool,
	) -> GenResult<bool> {
		let mut found = false;
		while let Some(op_token) = self.op_token_stack.last() {
			let need_pop = pop_handle(op_token.op)?;
			if need_pop {
				let op_token = self.op_token_stack.pop().unwrap();
				self.add_op_to_output(op_token)?;
			} else {
				if pop_stop {
					let op_token = self.op_token_stack.pop().unwrap();
					self.add_op_to_output(op_token)?;
				}
				found = true;
				break;
			}
		}
		Ok(found)
	}

	#[inline]
	fn push_operator(&mut self, mut op: &'static Operator) -> GenResult<()> {
		let op_idx = self.cache_idx.expect("operator index must set");
		let op_token_stack = &mut self.op_token_stack;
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
					if let Some(last_op) = op_token_stack.last() {
						if matches!(
							last_op.op.otype,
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
			Box::new(move |op| {
				// stop when meet pair op
				if op.pair {
					return Ok(false);
				}
				// pop operator which's priority greater than
				Ok(op.priority > cur_priority)
			})
		} else {
			Box::new(move |op| {
				// stop when meet pair op
				if op.pair {
					return Ok(false);
				}
				// pop operator which's priority greater than or equal
				Ok(op.priority >= cur_priority)
			})
		};
		// pop operators
		let _ = self.pop_op_stack_eles(&pop_handle, false)?;
		let cur_idx = self.cur_idx;
		// add current operator
		self.op_token_stack.push(OperatorToken::new(
			op,
			if op.last { cur_idx + 1 } else { cur_idx },
		));
		// return
		Ok(())
	}

	#[inline]
	fn add_op_to_output(&mut self, op_token: OperatorToken) -> GenResult<()> {
		let op = op_token.op;
		if op.unary {}
		Ok(())
	}
	///
	pub fn new() -> Self {
		Tokenizer::default()
	}
	/// parse
	pub fn parse<C: AsRef<[Byte]>>(&mut self, code: C) -> GenResult<()> {
		let ref_code = code.as_ref();
		let mut token = Box::<SpacesToken<'_>>::default() as Token;
		for (idx, &byte) in ref_code.iter().enumerate() {
			self.cur_byte = byte;
			self.cur_idx = idx;
			self.process_handle(ref_code, &mut token)?;
		}
		// check if last token is space token
		// if true, nothing need to do
		// otherwise, add a space to make parsing end
		if !token.is_space() {
			self.cur_byte = b' ';
			self.cur_idx += 1;
			self.process_handle(ref_code, &mut token)?;
		}
		// pop all operators
		while let Some(op_token) = self.op_token_stack.pop() {}
		Ok(())
	}
}
