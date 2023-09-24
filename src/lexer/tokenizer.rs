use std::error::Error;

use crate::types::{Byte, ByteList};
use lazy_static::lazy_static;
pub type RunnerIndex = (usize, usize);
const INIT_RUNNER_INDEX: RunnerIndex = (0, 0);
pub type ByteRunner =
	Box<dyn for<'a> Fn(Byte, &'a mut Tokenizer) -> Result<RunnerIndex, Box<dyn Error>> + Send + Sync>;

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
	static ref STATE_MACHINE: [Vec<ByteRunner>; 1] = {
		let state_machine: [Vec<ByteRunner>; 1] =
			[vec![Box::new(|byte: Byte, tok: &mut Tokenizer| {
				if matches!(byte, b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$') {
					//
				}
				return Ok(INIT_RUNNER_INDEX);
			})]];
		state_machine
	};
}

pub trait IToken {}

pub struct StateData {
	pub index: usize,
}
pub trait ITraitState {}
pub struct SpacesToken(ByteList);
/**
 * IdentifierToken
 */
pub struct IdentifierToken(ByteList);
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
	pub quote: Byte,
	pub content: ByteList,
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
pub struct Tokenizer {}

impl Tokenizer {}
