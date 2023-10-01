/**
 * Identifier
 */
pub struct Identifier {
	pub name: String,
}

/**
 *
 */
pub struct Number {}

/**
 * Boolean
 */
pub struct Boolean {
	pub value: bool,
}

/**
 * Keyword
 */
pub enum Keyword {
	Null,
	Undefined,
	Break,
	Continue,
}

/**
 * Array or object visitor
 */
pub struct MemberVisitor {
	pub object: Exp,
	pub key: Exp,
}

/**
 * Object visitor
 */
pub struct ObjectVisitor {
	pub object: Exp,
	pub key: String,
}

/**
 * FunctionCall
 */
pub struct FunctionCall {
	pub name: String,
	pub args: Vec<Exp>,
}

pub enum ExpTypedData {
	Function(FunctionCall),
	Object(ObjectVisitor),
	Member(MemberVisitor),
	Ident(Identifier),
	Bool(Boolean),
	Keyword(Keyword),
}
pub enum Exp {}
