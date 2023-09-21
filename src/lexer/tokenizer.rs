use std::error::Error;

use crate::types::{Byte, ByteList};
use lazy_static::lazy_static;
pub type RunnerIndex = (usize, usize);
const INIT_RUNNER_INDEX: RunnerIndex = (0, 0);
pub type ByteRunner =
	Box<dyn for<'a> Fn(Byte, &'a mut Tokenizer) -> Result<RunnerIndex, Box<dyn Error>> + Send + Sync>;
lazy_static! {
	static ref STATE_MACHINE: [Vec<ByteRunner>; 1] = {
		let state_machine: [Vec<ByteRunner>; 1] = [vec![]];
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
