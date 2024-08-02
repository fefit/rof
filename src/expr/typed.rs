use std::{
  cell::{Ref, RefCell},
  collections::{BTreeMap, HashMap},
  ops::{Deref, DerefMut},
  rc::Rc,
  sync::Arc,
};

use anyhow::Error;

use crate::{
  context::Context,
  error::ExprExecError,
  expr::token::IToken,
  func::builtin::ROF_BUILTIN_FUNCS,
  types::{Byte, CowByteList},
  utils::byte_to_number,
  value::{
    impls::{BitNot, Pow, StrictEq, StrictNotEq, ToNumber, UnaryPlus, Ushr},
    ContextValueExecutor, ExecutorHandle, Function, RofValue, Value,
  },
};

use super::{
  op::{Operator, OperatorType},
  token::{
    set_escape_bytes_value, Array, EscapeCharacter, ObjectToken, StringToken, TemplateStringToken,
  },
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

impl<'s> ToString for Identifier<'s> {
  fn to_string(&self) -> String {
    std::str::from_utf8(&self.value).unwrap().to_string()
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

impl ToString for NumberLiteral {
  fn to_string(&self) -> String {
    self.value.to_string()
  }
}

#[derive(Debug)]
pub enum NumberValue {
  Int(i64),
  Float(f64),
}

impl ToString for NumberValue {
  fn to_string(&self) -> String {
    match self {
      NumberValue::Int(int) => int.to_string(),
      NumberValue::Float(float) => float.to_string(),
    }
  }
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

impl ToString for BooleanLiteral {
  fn to_string(&self) -> String {
    String::from(if self.value { "true" } else { "false" })
  }
}
/**
 * Keyword
 */
#[derive(Debug, Clone)]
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

impl ToString for KeywordType {
  fn to_string(&self) -> String {
    let value = match self {
      KeywordType::Break => "break",
      KeywordType::Undefined => "undefined",
      KeywordType::Null => "null",
      KeywordType::Break => "break",
      KeywordType::Continue => "continue",
      KeywordType::If => "if",
      KeywordType::Elseif => "elseif",
      KeywordType::Else => "else",
      KeywordType::For => "for",
      KeywordType::Include => "include",
      KeywordType::PipeTopic => unimplemented!(""),
    };
    String::from(value)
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

impl ToString for Keyword {
  fn to_string(&self) -> String {
    self.r#type.to_string()
  }
}
/**
 * Array or object visitor
 */
#[derive(Debug)]
pub struct MemberVisitor<'s> {
  pub optional: bool,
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
  pub key: String,
}

/**
 * FunctionCall
 */
#[derive(Debug)]
pub struct FunctionCall<'s> {
  pub optional: bool,
  pub anonymous: bool,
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

#[derive(Debug)]
pub struct Object<'s> {
  pub start_idx: usize,
  pub end_idx: usize,
  pub fields: Vec<(TypedExpr<'s>, TypedExpr<'s>)>,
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
  ObjectVisitor(ObjectVisitor<'s>),
  MemberVisitor(MemberVisitor<'s>),
  Object(Object<'s>),
  Array(Array<'s>),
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
      ObjectVisitor(obj_vis) => obj_vis.object.start_index(),
      MemberVisitor(mem_vis) => mem_vis.object.start_index(),
      Expr(expr) => match expr {
        Expression::Binary(bin) => bin.left.start_index(),
        Expression::Unary(unary) => unary.right.start_index(),
        Expression::Cond(cond) => cond.left.start_index(),
      },
      Groups(gs) => gs.groups[0].start_index(),
      Object(obj) => obj.start_idx,
      Array(arr) => arr.start_index(),
    }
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
}

enum TemplateStringSegment {
  Raw(String),
  Dynamic(ContextValueExecutor),
}

impl<'s> TryFrom<TypedExpr<'s>> for ContextValueExecutor {
  type Error = Error;
  fn try_from(typed_expr: TypedExpr<'s>) -> Result<Self, Self::Error> {
    let value_executor: ContextValueExecutor = match typed_expr {
      TypedExpr::Bool(bl) => RofValue::from(bl.value).into(),
      TypedExpr::Number(num_lit) => {
        let value = match num_lit.value {
          NumberValue::Float(num) => Value::Float(num),
          NumberValue::Int(num) => Value::Int(num),
        };
        let value: RofValue = value.into();
        value.into()
      }
      TypedExpr::String(str_lit) => {
        let mut cur_str = String::from("");
        for escape_bytes in &str_lit.segments {
          set_escape_bytes_value(&mut cur_str, escape_bytes);
        }
        let value = RofValue::from(cur_str);
        value.into()
      }
      TypedExpr::TemplateString(mut tmpl_str) => {
        let mut str_executors: Vec<TemplateStringSegment> =
          Vec::with_capacity(tmpl_str.exprs.len());
        let mut cur_str = String::from("");
        let mut expr_in_str_index = tmpl_str.get_expr_index(0);
        for (index, escape_bytes) in tmpl_str.segments.iter().enumerate() {
          if expr_in_str_index.is_some() && expr_in_str_index.unwrap() == index {
            if !cur_str.is_empty() {
              str_executors.push(TemplateStringSegment::Raw(cur_str));
              cur_str = String::from("");
            }
            let expr = tmpl_str.exprs.remove(0).1;
            str_executors.push(TemplateStringSegment::Dynamic(
              ContextValueExecutor::try_from(expr)?,
            ));
            expr_in_str_index = tmpl_str.get_expr_index(0);
          }
          set_escape_bytes_value(&mut cur_str, escape_bytes);
        }
        // the left raw string
        if !cur_str.is_empty() {
          str_executors.push(TemplateStringSegment::Raw(cur_str));
        }
        // the left expr
        if expr_in_str_index.is_some() {
          for (_, expr) in tmpl_str.exprs {
            str_executors.push(TemplateStringSegment::Dynamic(
              ContextValueExecutor::try_from(expr)?,
            ));
          }
        }
        (Box::new(move |ctx: &mut Context| {
          let result = str_executors
            .iter()
            .map(|seg| match seg {
              TemplateStringSegment::Raw(str) => str.clone(),
              TemplateStringSegment::Dynamic(executor) => executor.exec(ctx).to_string(),
            })
            .collect::<String>();
          RofValue::from(result)
        }) as ExecutorHandle)
          .into()
      }
      TypedExpr::Keyword(kw) => match kw.r#type {
        KeywordType::Undefined => {
          (Box::new(|_: &mut Context| Value::Undefined.into()) as ExecutorHandle).into()
        }
        KeywordType::Null => {
          (Box::new(|_: &mut Context| Value::Null.into()) as ExecutorHandle).into()
        }
        KeywordType::PipeTopic => {
          (Box::new(|ctx: &mut Context| ctx.pipe.clone()) as ExecutorHandle).into()
        }
        kw_type => (Box::new(move |_: &mut Context| Value::Keyword(kw_type.clone()).into())
          as ExecutorHandle)
          .into(),
      },
      TypedExpr::Assign(assign) => {
        if let TypedExpr::Ident(ident) = &assign.left.deref() {
          let right_executor = ContextValueExecutor::try_from(*assign.right)?;
          let name = ident.to_string();
          (Box::new(move |ctx: &mut Context| {
            let value = right_executor.exec(ctx).borrow().clone().into();
            ctx.set(&name, value);
            Value::String(String::from("")).into()
          }) as ExecutorHandle)
            .into()
        } else {
          let left_executor = ContextValueExecutor::try_from(*assign.left)?;
          let right_executor = ContextValueExecutor::try_from(*assign.right)?;
          (Box::new(move |ctx: &mut Context| {
            let left_value = left_executor.exec(ctx);
            (*left_value.borrow_mut()) = right_executor.exec(ctx).borrow().clone();
            left_value
          }) as ExecutorHandle)
            .into()
        }
      }
      TypedExpr::Groups(group_exprs) => {
        let executors = group_exprs
          .groups
          .into_iter()
          .map(|expr| ContextValueExecutor::try_from(expr).unwrap())
          .collect::<Vec<ContextValueExecutor>>();
        (Box::new(move |ctx: &mut Context| {
          let mut value = Value::Undefined.into();
          for executor in executors.iter() {
            value = executor.exec(ctx);
          }
          value
        }) as ExecutorHandle)
          .into()
      }
      TypedExpr::MemberVisitor(mem_vis) => {
        let obj_executor = ContextValueExecutor::try_from(*mem_vis.object)?;
        let key_executor = ContextValueExecutor::try_from(*mem_vis.key)?;
        let is_optional = mem_vis.optional;
        (Box::new(move |ctx: &mut Context| {
          let obj = obj_executor.exec(ctx);
          let key = key_executor.exec(ctx);
          if is_optional {
            if obj.is_nullish() {
              Value::Undefined.into()
            } else {
              let value = obj.get(&key);
              value.unwrap_or(Value::Undefined.into())
            }
          } else {
            obj.get(&key).unwrap()
          }
        }) as ExecutorHandle)
          .into()
      }
      TypedExpr::Ident(ident) => {
        let name = std::str::from_utf8(&ident.value).unwrap().to_string();
        (Box::new(move |ctx: &mut Context| {
          if let Some(value) = ctx.get(&name) {
            value
          } else {
            Value::Undefined.into()
          }
        }) as ExecutorHandle)
          .into()
      }
      TypedExpr::ObjectVisitor(obj_vis) => {
        let obj_executor = ContextValueExecutor::try_from(*obj_vis.object)?;
        let key = RofValue::from(obj_vis.key);
        let is_optional = obj_vis.optional;
        (Box::new(move |ctx: &mut Context| {
          let obj = obj_executor.exec(ctx);
          if is_optional {
            if obj.is_nullish() {
              Value::Undefined.into()
            } else {
              obj.get(&key).unwrap_or(Value::Undefined.into())
            }
          } else {
            obj.get(&key).unwrap()
          }
        }) as ExecutorHandle)
          .into()
      }
      TypedExpr::Fn(mut fn_call) => {
        if fn_call.anonymous {
          let value_executor = ContextValueExecutor::try_from(fn_call.args.pop().unwrap())?;
          let params = fn_call
            .args
            .iter()
            .map(|typed_expr| {
              if let TypedExpr::Ident(ident) = typed_expr {
                return ident.to_string();
              }
              panic!("function parameters must be identifier");
            })
            .collect::<Vec<String>>();
          RofValue::from(Value::Function(Function {
            this: None,
            handle: Rc::new(
              move |_: &Option<RofValue>, mut args: Vec<RofValue>, ctx: &mut Context| {
                ctx.push_scope();
                for name in &params {
                  if args.is_empty() {
                    ctx.set(name, RofValue::from(Value::Undefined));
                  } else {
                    ctx.set(name, args.remove(0));
                  }
                }
                let result = value_executor.exec(ctx);
                ctx.pop_scope();
                result
              },
            ),
          }))
          .into()
        } else {
          let name_executor = ContextValueExecutor::try_from(*fn_call.name)?;
          let arg_executors = fn_call
            .args
            .into_iter()
            .map(|cur_arg| ContextValueExecutor::try_from(cur_arg).unwrap())
            .collect::<Vec<ContextValueExecutor>>();
          let is_optional = fn_call.optional;
          (Box::new(move |ctx: &mut Context| {
            let name = name_executor.exec(ctx);
            if is_optional && name.is_nullish() {
              return Value::Undefined.into();
            }
            let get_runtime_args = |ctx: &mut Context| -> Vec<RofValue> {
              arg_executors
                .iter()
                .map(|executor| executor.exec(ctx))
                .collect::<Vec<RofValue>>()
            };
            // check if is function
            if let Some(cur_fn) = name.as_fn() {
              let args = get_runtime_args(ctx);
              return cur_fn.exec(args, ctx);
            }
            // builtin functions
            if let Value::Keyword(kt) = name.borrow().deref() {
              let maybe_fn_name = match kt {
                KeywordType::If => Some("if"),
                KeywordType::Elseif => Some("elseif"),
                KeywordType::Else => Some("else"),
                KeywordType::For => Some("for"),
                KeywordType::Include => Some("include"),
                _ => None,
              };
              if let Some(fn_name) = maybe_fn_name {
                return ROF_BUILTIN_FUNCS.with(|fns| {
                  let cur_fn = fns.get(fn_name).unwrap();
                  let args = get_runtime_args(ctx);
                  cur_fn(&None, args, ctx)
                });
              }
            }
            panic!("{:?} is not a function", name);
          }) as ExecutorHandle)
            .into()
        }
      }
      TypedExpr::Expr(expr) => match expr {
        Expression::Binary(binary_expr) => {
          let op = binary_expr.op;
          if matches!(op.otype, OperatorType::ForIn) {
            let right_executor = ContextValueExecutor::try_from(*binary_expr.right)?;
            let mut args: Vec<RofValue> = vec![];
            match binary_expr.left.deref() {
              TypedExpr::Ident(ident) => {
                args.push(RofValue::from(ident.to_string()));
              }
              TypedExpr::Groups(group_expr) => {
                for group_item in &group_expr.groups {
                  if let TypedExpr::Ident(ident) = group_item {
                    args.push(RofValue::from(ident.to_string()));
                  }
                }
              }
              _ => {}
            };
            (Box::new(move |ctx: &mut Context| {
              let mut result = args.to_vec();
              result.push(right_executor.exec(ctx));
              RofValue::from(Value::Array(result))
            }) as ExecutorHandle)
              .into()
          } else {
            let left_executor = ContextValueExecutor::try_from(*binary_expr.left)?;
            let right_executor = ContextValueExecutor::try_from(*binary_expr.right)?;
            (Box::new(move |ctx: &mut Context| {
              let l = left_executor.exec(ctx);
              // && or || or ?? need stop the execution
              if matches!(op.otype, OperatorType::LogicAnd) {
                if l.is_true() {
                  right_executor.exec(ctx)
                } else {
                  l
                }
              } else if matches!(op.otype, OperatorType::LogicOr) {
                if l.is_false() {
                  right_executor.exec(ctx)
                } else {
                  l
                }
              } else if matches!(op.otype, OperatorType::NullishCoalescing) {
                if l.is_nullish() {
                  right_executor.exec(ctx)
                } else {
                  l
                }
              } else if matches!(op.otype, OperatorType::Pipeline) {
                // pipeline need set the value first
                // then replace the '%' to left execution result lazy
                ctx.set_pipe(l);
                right_executor.exec(ctx)
              } else {
                let r = right_executor.exec(ctx);
                match op.otype {
                  OperatorType::Addition => l + r,
                  OperatorType::Subtraction => l - r,
                  OperatorType::Multiplication => l * r,
                  OperatorType::Division => l / r,
                  OperatorType::Remainder => l % r,
                  OperatorType::Exponentiation => l.pow(r),
                  OperatorType::Equality => (l == r).into(),
                  OperatorType::Inequality => (l != r).into(),
                  OperatorType::GreaterThan => (l > r).into(),
                  OperatorType::GreaterThanOrEqual => (l >= r).into(),
                  OperatorType::LessThan => (l < r).into(),
                  OperatorType::LessThanOrEqual => (l <= r).into(),
                  OperatorType::BitAnd => l & r,
                  OperatorType::BitOr => l | r,
                  OperatorType::BitXor => l ^ r,
                  OperatorType::BitwiseLeftShift => l << r,
                  OperatorType::BitwiseRightShift => l >> r,
                  OperatorType::BitwiseUnsignRightShift => l.ushr(r),
                  OperatorType::StrictEquality => l.strict_eq(&r).into(),
                  OperatorType::StrictInequality => l.strict_not_eq(&r).into(),
                  OperatorType::Assign => {
                    (*l.borrow_mut()) = r.borrow().clone();
                    l
                  }
                  _ => unreachable!("not supported operator:{:?}", op),
                }
              }
            }) as ExecutorHandle)
              .into()
          }
        }
        Expression::Unary(unary_expr) => {
          let op = unary_expr.op;
          let right_executor = ContextValueExecutor::try_from(*unary_expr.right)?;
          (Box::new(move |ctx: &mut Context| {
            let v = right_executor.exec(ctx);
            match op.otype {
              OperatorType::UnaryNegation => -v,
              OperatorType::LogicNot => !v,
              OperatorType::BitNot => v.bitnot(),
              OperatorType::PrefixIncrement => {
                let v = v.to_number();
                return match v.borrow_mut().deref_mut() {
                  Value::Int(a) => {
                    *a += 1;
                    (*a).into()
                  }
                  Value::Float(a) => {
                    *a += 1.0;
                    (*a).into()
                  }
                  _ => unreachable!(""),
                };
              }
              OperatorType::PrefixDecrement => {
                let v = v.to_number();
                return match v.borrow_mut().deref_mut() {
                  Value::Int(a) => {
                    *a -= 1;
                    (*a).into()
                  }
                  Value::Float(a) => {
                    *a -= 1.0;
                    (*a).into()
                  }
                  _ => unreachable!(""),
                };
              }
              OperatorType::PostfixIncrement => {
                let v = v.to_number();
                return match v.borrow_mut().deref_mut() {
                  Value::Int(a) => {
                    let v = (*a).into();
                    *a += 1;
                    v
                  }
                  Value::Float(a) => {
                    let v = (*a).into();
                    *a += 1.0;
                    v
                  }
                  _ => unreachable!(""),
                };
              }
              OperatorType::PostfixDecrement => {
                let v = v.to_number();
                return match v.borrow_mut().deref_mut() {
                  Value::Int(a) => {
                    let v = (*a).into();
                    *a -= 1;
                    v
                  }
                  Value::Float(a) => {
                    let v = (*a).into();
                    *a -= 1.0;
                    v
                  }
                  _ => unreachable!(""),
                };
              }
              OperatorType::UnaryPlus => v.unary_plus(),
              _ => unreachable!(),
            }
          }) as ExecutorHandle)
            .into()
        }
        Expression::Cond(cond_expr) => {
          let cond_executor = ContextValueExecutor::try_from(*cond_expr.cond)?;
          let left_executor = ContextValueExecutor::try_from(*cond_expr.left)?;
          let right_executor = ContextValueExecutor::try_from(*cond_expr.right)?;
          (Box::new(move |ctx: &mut Context| {
            let cond_value = cond_executor.exec(ctx);
            if cond_value.is_true() {
              left_executor.exec(ctx)
            } else {
              right_executor.exec(ctx)
            }
          }) as ExecutorHandle)
            .into()
        }
      },
      TypedExpr::Object(obj) => {
        let obj = obj
          .fields
          .into_iter()
          .map(|(key, value)| {
            (
              ContextValueExecutor::try_from(key).unwrap(),
              ContextValueExecutor::try_from(value).unwrap(),
            )
          })
          .collect::<Vec<(ContextValueExecutor, ContextValueExecutor)>>();
        (Box::new(move |ctx: &mut Context| {
          let mut map = BTreeMap::new();
          for (key_executor, value_executor) in &obj {
            map.insert(key_executor.exec(ctx).to_string(), value_executor.exec(ctx));
          }
          RofValue::from(Value::Object(map))
        }) as ExecutorHandle)
          .into()
      }
      TypedExpr::Array(arr) => {
        let arr = arr
          .items
          .into_iter()
          .map(|typed_expr| ContextValueExecutor::try_from(typed_expr).unwrap())
          .collect::<Vec<ContextValueExecutor>>();
        (Box::new(move |ctx: &mut Context| {
          let items = arr
            .iter()
            .map(|executor| executor.exec(ctx))
            .collect::<Vec<RofValue>>();
          RofValue::from(Value::Array(items))
        }) as ExecutorHandle)
          .into()
      }
    };
    Ok(value_executor)
  }
}
