use crate::{
  context::{value::Value, Context},
  types::{Byte, CowByteList},
  utils::byte_to_number,
};

use super::{
  op::Operator,
  token::{EscapeCharacter, StringToken, TemplateStringToken},
};

/**
 * Identifier
 */
#[derive(Debug)]
pub struct Identifier<'s> {
  pub value: CowByteList<'s>,
  pub start_idx: usize,
  pub end_idx: usize,
}

/**
 * String literal
 */
pub type StringLiteral<'s> = StringToken<'s>;

// impl<'s> From<StringLiteral<'s>> for Value {
//   fn from(value: StringLiteral<'s>) -> Self {}
// }
/**
 * Template string literal
 */
pub type TemplateStringLiteral<'s> = TemplateStringToken<'s>;

/**
 * Number literal
 */
#[derive(Debug)]
pub struct NumberLiteral {
  pub value: NumberValue,
  pub start_idx: usize,
  pub end_idx: usize,
}
#[derive(Debug)]
pub enum NumberValue {
  Int(i64),
  Float(f64),
}
/**
 * Boolean literal
 */
#[derive(Debug)]
pub struct BooleanLiteral {
  pub value: bool,
  pub start_idx: usize,
  pub end_idx: usize,
}

/**
 * Keyword
 */
#[derive(Debug)]
pub enum KeywordType {
  Null,
  Undefined,
  Break,
  Continue,
  PipeTopic,
  Other(&'static Vec<Byte>),
}

#[derive(Debug)]
pub struct Keyword {
  pub r#type: KeywordType,
  pub start_idx: usize,
  pub end_idx: usize,
}

/**
 * Array or object visitor
 */
#[derive(Debug)]
pub struct MemberVisitor<'s> {
  pub object: Box<TypedExpr<'s>>,
  pub key: Box<TypedExpr<'s>>,
}

/**
 * Object visitor
 */
#[derive(Debug)]
pub struct ObjectVisitor<'s> {
  pub optional: bool,
  pub object: Box<TypedExpr<'s>>,
  pub key: Box<TypedExpr<'s>>,
}

/**
 * FunctionCall
 */
#[derive(Debug)]
pub struct FunctionCall<'s> {
  pub name: Box<TypedExpr<'s>>,
  pub args: Vec<TypedExpr<'s>>,
}

#[derive(Debug)]
pub struct ExpressionGroups<'s> {
  pub groups: Vec<TypedExpr<'s>>,
}

#[derive(Debug)]
pub struct BinaryExpression<'s> {
  pub op: &'static Operator,
  pub left: Box<TypedExpr<'s>>,
  pub right: Box<TypedExpr<'s>>,
}

#[derive(Debug)]
pub struct Assignment<'s> {
  pub op: &'static Operator,
  pub left: Box<TypedExpr<'s>>,
  pub right: Box<TypedExpr<'s>>,
}

#[derive(Debug)]
pub struct UnaryExpression<'s> {
  pub op: &'static Operator,
  pub right: Box<TypedExpr<'s>>,
}

#[derive(Debug)]
pub struct ConditionalExpression<'s> {
  pub op: &'static Operator,
  pub left: Box<TypedExpr<'s>>,
  pub right: Box<TypedExpr<'s>>,
  pub cond: Box<TypedExpr<'s>>,
}

#[derive(Debug)]
pub enum Expression<'s> {
  Binary(BinaryExpression<'s>),
  Unary(UnaryExpression<'s>),
  Cond(ConditionalExpression<'s>),
}

/**
 *
 */
#[derive(Debug)]
pub enum TypedExpr<'s> {
  Ident(Identifier<'s>),
  String(StringLiteral<'s>),
  TemplateString(TemplateStringLiteral<'s>),
  Number(NumberLiteral),
  Bool(BooleanLiteral),
  Keyword(Keyword),
  Assign(Assignment<'s>),
  Fn(FunctionCall<'s>),
  Object(ObjectVisitor<'s>),
  Member(MemberVisitor<'s>),
  Expr(Expression<'s>),
  Groups(ExpressionGroups<'s>),
}

impl<'s> TypedExpr<'s> {
  pub fn start_index(&self) -> usize {
    use TypedExpr::*;
    match self {
      Ident(ident) => ident.start_idx,
      String(str_lit) => str_lit.start_idx,
      TemplateString(tmp_str_lit) => tmp_str_lit.start_idx,
      Number(num) => num.start_idx,
      Bool(boolean) => boolean.start_idx,
      Keyword(kw) => kw.start_idx,
      Assign(assign) => assign.left.start_index(),
      Fn(fn_call) => fn_call.name.start_index(),
      Object(obj) => obj.object.start_index(),
      Member(member) => member.object.start_index(),
      Expr(expr) => match expr {
        Expression::Binary(bin) => bin.left.start_index(),
        Expression::Unary(unary) => unary.right.start_index(),
        Expression::Cond(cond) => cond.left.start_index(),
      },
      Groups(gs) => gs.groups[0].start_index(),
    }
  }
}

pub type ExprExecHandle = Box<dyn FnMut(&mut Context) -> Value>;

impl<'s> From<TypedExpr<'s>> for ExprExecHandle {
  fn from(typed_expr: TypedExpr<'s>) -> Self {
    match typed_expr {
      TypedExpr::Bool(bl) => Box::new(move |_: &mut Context| Value::Bool(bl.value)),
      TypedExpr::Number(num_lit) => match num_lit.value {
        NumberValue::Float(num) => Box::new(move |_: &mut Context| Value::Float(num)),
        NumberValue::Int(num) => Box::new(move |_: &mut Context| Value::Int(num)),
      },
      TypedExpr::String(str_lit) => {
        let mut cur_str = String::from("");
        for (esc_type, bytes) in &str_lit.segments {
          match esc_type {
            EscapeCharacter::None => {
              cur_str.push_str(std::str::from_utf8(bytes).unwrap());
            }
            EscapeCharacter::Char => {
              let ch = match bytes[0] {
                b'n' => '\n',
                b'r' => '\r',
                b't' => '\t',
                b'0' => '\0',
                b'v' => '\u{000b}',
                b'f' => '\u{000c}',
                b'b' => '\u{0008}',
                _ => unreachable!(),
              };
              cur_str.push(ch);
            }
            EscapeCharacter::Hex => {
              let ch = (bytes[0] << 4) + bytes[1];
              cur_str.push(ch as char);
            }
            EscapeCharacter::Unicode | EscapeCharacter::AwareUnicode => {
              let mut ch: u32 = 0;
              let mut sl = bytes.len() - 1;
              for &byte in bytes.iter() {
                let v = byte_to_number(byte) as u32;
                ch += v << sl;
                sl -= 1;
              }
              cur_str.push(char::from_u32(ch).unwrap());
            }
          };
        }
        Box::new(move |_: &mut Context| Value::String(cur_str.clone()))
      }
      _ => Box::new(|_: &mut Context| Value::Undefined),
    }
  }
}
