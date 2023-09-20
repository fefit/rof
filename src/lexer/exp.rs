pub enum Token {
    Operator(Op),
    String(String),
    Float(f64),
    Int(i64),
}
pub struct Op {}

/**
 * Identifier
 */
pub struct Identifier {
    pub name: String,
}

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

pub enum Exp {}
