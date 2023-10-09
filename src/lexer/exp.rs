use super::tokenizer::Operator;

/**
 * Identifier
 */
#[derive(Debug)]
pub struct Identifier {
	pub value: String,
}

/**
 * String literal
 */
#[derive(Debug)]
pub struct StringLiteral {
	pub value: String,
}

/**
 * Number literal
 */
#[derive(Debug)]
pub struct NumberLiteral {
	pub is_int: bool,
	pub value: f64,
}

/**
 * Boolean literal
 */
#[derive(Debug)]
pub struct BooleanLiteral {
	pub value: bool,
}

/**
 * Keyword
 */
#[derive(Debug)]
pub enum Keyword {
	Null,
	Undefined,
	Break,
	Continue,
}

/**
 * Array or object visitor
 */
#[derive(Debug)]
pub struct MemberVisitor {
	pub object: Exp,
	pub key: Exp,
}

/**
 * Object visitor
 */
#[derive(Debug)]
pub struct ObjectVisitor {
	pub object: Exp,
	pub key: String,
}

/**
 * FunctionCall
 */
#[derive(Debug)]
pub struct FunctionCall {
	pub name: Exp,
	pub args: Vec<Exp>,
}

/**
 *
 */
#[derive(Debug)]
pub enum TypedExp {
	Ident(Identifier),
	String(StringLiteral),
	Number(NumberLiteral),
	Bool(BooleanLiteral),
	Keyword(Keyword),
	Exp(Exp),
}

#[derive(Debug)]
pub struct Exp {
	pub op: &'static Operator,
	pub left: Box<TypedExp>,
	pub right: Option<Box<TypedExp>>,
	pub cond: Option<Box<TypedExp>>,
}
