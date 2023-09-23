use std::error::Error;

use crate::types::{Byte, ByteList};
use lazy_static::lazy_static;
pub type RunnerIndex = (usize, usize);
const INIT_RUNNER_INDEX: RunnerIndex = (0, 0);
pub type ByteRunner =
	Box<dyn for<'a> Fn(Byte, &'a mut Tokenizer) -> Result<RunnerIndex, Box<dyn Error>> + Send + Sync>;

#[derive(Default)]
pub struct Op {
	pub last: bool,
	pub ltr: bool,
	pub priority: u32,
	pub symbols: ByteList,
}

lazy_static! {
	static ref OPERATORS: [Op; 1] = {
		let ops: [Op; 1] = [Op {
			last: false,
			symbols: vec![b'-'],
			priority: 1,
			..Default::default()
		}];
		ops
	};
	static ref STATE_MACHINE: [Vec<ByteRunner>; 1] = {
		let state_machine: [Vec<ByteRunner>; 1] =
			[vec![Box::new(|byte: Byte, tok: &mut Tokenizer| {
				if matches!(byte, b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$') {}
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
pub struct OpToken {}

/**
 * Tokenizer
 */
pub struct Tokenizer {}

impl Tokenizer {}
