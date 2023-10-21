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
	pub object: TypedExp,
	pub key: TypedExp,
}

/**
 * Object visitor
 */
#[derive(Debug)]
pub struct ObjectVisitor {
	pub object: TypedExp,
	pub key: String,
}

/**
 * FunctionCall
 */
#[derive(Debug)]
pub struct FunctionCall {
	pub name: Expression,
	pub args: Vec<TypedExp>,
}

#[derive(Debug)]
pub struct ExpressionGroups {
	pub groups: Vec<TypedExp>,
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
	Exp(Expression),
	Groups(ExpressionGroups),
}

#[derive(Debug)]
pub enum Expression {
	Binary(BinaryExpression),
	Unary(UnaryExpression),
	Cond(ConditionalExpression),
}

#[derive(Debug)]
pub struct BinaryExpression {
	pub op: &'static Operator,
	pub left: Box<TypedExp>,
	pub right: Box<TypedExp>,
}

#[derive(Debug)]
pub struct UnaryExpression {
	pub op: &'static Operator,
	pub right: Box<TypedExp>,
}

#[derive(Debug)]
pub struct ConditionalExpression {
	pub op: &'static Operator,
	pub left: Box<TypedExp>,
	pub right: Box<TypedExp>,
	pub cond: Box<TypedExp>,
}
