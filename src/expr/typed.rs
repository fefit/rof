use std::{convert::TryFrom, fmt::Display, ops::Deref};

use anyhow::Error;

use crate::{
  types::{CodeRange, CowByteList},
  value::{ContextValueExecutor, RofStr},
};

use super::{
  op::{Operator, OperatorType},
  token::{Array, StringToken, TemplateStringToken},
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

impl<'s> Display for Identifier<'s> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", std::str::from_utf8(&self.value).unwrap())
  }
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

impl Display for NumberLiteral {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self.value {
      NumberValue::Int(int) => write!(f, "{}", int),
      NumberValue::Float(float) => write!(f, "{}", float),
    }
  }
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

impl Display for BooleanLiteral {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", if self.value { "true" } else { "false" })
  }
}
/**
 * Keyword
 */
#[derive(Debug, Clone, Copy)]
pub enum KeywordType {
  Null,
  Undefined,
  Break,
  Continue,
  If,
  Elseif,
  Else,
  For,
  Include,
  PipeTopic,
}

impl Display for KeywordType {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    let value = match self {
      KeywordType::Break => "break",
      KeywordType::Undefined => "undefined",
      KeywordType::Null => "null",
      KeywordType::Continue => "continue",
      KeywordType::If => "if",
      KeywordType::Elseif => "elseif",
      KeywordType::Else => "else",
      KeywordType::For => "for",
      KeywordType::Include => "include",
      KeywordType::PipeTopic => "%",
    };
    write!(f, "{}", value)
  }
}
#[derive(Debug)]
pub struct Keyword {
  pub r#type: KeywordType,
  pub start_idx: usize,
  pub end_idx: usize,
}

impl Keyword {
  pub fn is_nullish(&self) -> bool {
    matches!(self.r#type, KeywordType::Null | KeywordType::Undefined)
  }
  pub fn must_fn(&self) -> bool {
    matches!(
      self.r#type,
      KeywordType::If | KeywordType::Elseif | KeywordType::For | KeywordType::Include
    )
  }
  pub fn must_alone(&self) -> bool {
    matches!(
      self.r#type,
      KeywordType::Break | KeywordType::Continue | KeywordType::Else
    )
  }
}

impl Display for Keyword {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.r#type)
  }
}
/**
 * Array or object visitor
 */
#[derive(Debug)]
pub struct MemberVisitor<'s> {
  pub optional: bool,
  pub end_idx: usize,
  pub object: Box<TypedExpr<'s>>,
  pub key: Box<TypedExpr<'s>>,
}

/**
 * Object visitor
 */
#[derive(Debug)]
pub struct ObjectVisitor<'s> {
  pub optional: bool,
  pub end_idx: usize,
  pub object: Box<TypedExpr<'s>>,
  pub key: String,
}

/**
 * FunctionCall
 */
#[derive(Debug)]
pub struct FunctionCall<'s> {
  pub optional: bool,
  pub anonymous: bool,
  pub end_idx: usize,
  pub name: Box<TypedExpr<'s>>,
  pub args: Vec<TypedExpr<'s>>,
}

#[derive(Debug)]
pub struct ExpressionGroups<'s> {
  pub start_idx: usize,
  pub end_idx: usize,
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
  pub start_idx: usize,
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

#[derive(Debug)]
pub struct Object<'s> {
  pub start_idx: usize,
  pub end_idx: usize,
  pub fields: Vec<(TypedExpr<'s>, TypedExpr<'s>)>,
}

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
  ObjectVisitor(ObjectVisitor<'s>),
  MemberVisitor(MemberVisitor<'s>),
  Object(Object<'s>),
  Array(Array<'s>),
  Expr(Expression<'s>),
  Groups(ExpressionGroups<'s>),
}

impl<'s> TypedExpr<'s> {
  pub fn get_start_index(&self) -> usize {
    use TypedExpr::*;
    match self {
      Ident(ident) => ident.start_idx,
      String(str_lit) => str_lit.start_idx,
      TemplateString(tmp_str_lit) => tmp_str_lit.start_idx,
      Number(num) => num.start_idx,
      Bool(bl) => bl.start_idx,
      Keyword(kw) => kw.start_idx,
      Assign(assign) => assign.left.get_start_index(),
      Fn(fn_call) => fn_call.name.get_start_index(),
      ObjectVisitor(obj_vis) => obj_vis.object.get_start_index(),
      MemberVisitor(mem_vis) => mem_vis.object.get_start_index(),
      Expr(expr) => match expr {
        Expression::Binary(bin) => bin.left.get_start_index(),
        Expression::Unary(unary) => unary.start_idx,
        Expression::Cond(cond) => cond.cond.get_start_index(),
      },
      Groups(gs) => gs.start_idx,
      Object(obj) => obj.start_idx,
      Array(arr) => arr.start_idx,
    }
  }
  pub fn get_end_index(&self) -> usize {
    use TypedExpr::*;
    match self {
      Ident(ident) => ident.end_idx,
      String(str_lit) => str_lit.end_idx,
      TemplateString(tmp_str_lit) => tmp_str_lit.end_idx,
      Number(num) => num.end_idx,
      Bool(bl) => bl.end_idx,
      Keyword(kw) => kw.end_idx,
      Assign(assign) => assign.right.get_end_index(),
      Fn(fn_call) => fn_call.end_idx,
      ObjectVisitor(obj_vis) => obj_vis.end_idx,
      MemberVisitor(mem_vis) => mem_vis.end_idx,
      Expr(expr) => match expr {
        Expression::Binary(bin) => bin.right.get_end_index(),
        Expression::Unary(unary) => unary.right.get_end_index(),
        Expression::Cond(cond) => cond.right.get_end_index(),
      },
      Groups(gs) => gs.end_idx,
      Object(obj) => obj.end_idx,
      Array(arr) => arr.end_idx,
    }
  }
  pub fn get_pos(&self) -> CodeRange {
    (self.get_start_index(), self.get_end_index())
  }
  pub fn is_valid_for_in(&self) -> bool {
    if let TypedExpr::Expr(Expression::Binary(binary_expr)) = &self {
      if matches!(binary_expr.op.otype, OperatorType::ForIn) {
        match binary_expr.left.deref() {
          TypedExpr::Ident(_) => {
            return true;
          }
          TypedExpr::Groups(group_expr) => {
            let groups = &group_expr.groups;
            let count = groups.len();
            return (count == 2 || count == 3)
              && groups
                .iter()
                .all(|group_item| matches!(group_item, TypedExpr::Ident(_)));
          }
          _ => {}
        };
      }
    }
    false
  }
  pub fn is_data_literal(&self) -> bool {
    match self {
      TypedExpr::String(_) | TypedExpr::Number(_) | TypedExpr::Bool(_) => true,
      TypedExpr::Keyword(kw) => kw.is_nullish(),
      TypedExpr::Array(arr) => arr.items.iter().all(Self::is_data_literal),
      TypedExpr::Object(obj) => obj.fields.iter().all(|(key, value)| {
        matches!(
          key,
          TypedExpr::Ident(_)
            | TypedExpr::String(_)
            | TypedExpr::Number(_)
            | TypedExpr::Bool(_)
        ) && value.is_data_literal()
      }),
      TypedExpr::Groups(groups) => {
        groups.groups.len() == 1 && groups.groups[0].is_data_literal()
      }
      _ => false,
    }
  }
}

pub(crate) fn ident_to_str(ident: &Identifier<'_>) -> RofStr {
  RofStr::from(std::str::from_utf8(&ident.value).unwrap())
}

impl<'s> TryFrom<TypedExpr<'s>> for ContextValueExecutor {
  type Error = Error;
  fn try_from(typed_expr: TypedExpr<'s>) -> Result<Self, Self::Error> {
    crate::expr::code::compile_typed(typed_expr)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn displays_and_for_in_guard() {
    for kw in [
      KeywordType::Null,
      KeywordType::Undefined,
      KeywordType::Break,
      KeywordType::Continue,
      KeywordType::If,
      KeywordType::Elseif,
      KeywordType::Else,
      KeywordType::For,
      KeywordType::Include,
      KeywordType::PipeTopic,
    ] {
      let _ = format!("{}", kw);
      let k = Keyword {
        r#type: kw,
        start_idx: 0,
        end_idx: 1,
      };
      let _ = k.is_nullish();
      let _ = k.must_fn();
      let _ = k.must_alone();
    }
    let num = NumberLiteral {
      value: NumberValue::Float(1.5),
      start_idx: 0,
      end_idx: 3,
    };
    assert_eq!(format!("{}", num), "1.5");
    let ident = TypedExpr::Ident(Identifier {
      value: std::borrow::Cow::Borrowed(&b"v"[..]),
      start_idx: 0,
      end_idx: 1,
    });
    assert!(!ident.is_valid_for_in());
    let num = TypedExpr::Number(NumberLiteral {
      value: NumberValue::Int(1),
      start_idx: 0,
      end_idx: 1,
    });
    let for_in = TypedExpr::Expr(Expression::Binary(BinaryExpression {
      op: &crate::expr::op::OP_IN,
      left: Box::new(num),
      right: Box::new(ident),
    }));
    assert!(!for_in.is_valid_for_in());
    let mut expr = crate::expr::Expr::new();
    expr.parse("{a:1, b:[true, null, 'x']}").unwrap();
    assert!(expr.typed().unwrap().is_data_literal());
    let mut expr = crate::expr::Expr::new();
    expr.parse("1+1").unwrap();
    assert!(!expr.typed().unwrap().is_data_literal());
    let mut expr = crate::expr::Expr::new();
    expr.parse("foo()").unwrap();
    assert!(!expr.typed().unwrap().is_data_literal());
  }
}
