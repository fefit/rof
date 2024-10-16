use std::{
  collections::BTreeMap,
  convert::TryFrom,
  fmt::Display,
  io::Write,
  ops::{Deref, DerefMut},
  sync::Arc,
};

use anyhow::Error;

use crate::{
  context::RofContext,
  error::RuntimeError,
  func::builtin::ROF_BUILTIN_FUNCS,
  types::{CodeRange, CowByteList, GenResult},
  value::{
    impls::{BitNot, Pow, StrictEq, StrictNotEq, ToNumber, UnaryPlus, Ushr},
    ContextValue, ContextValueExecutor, ExecutorHandle, Function, RofValue, Value,
  },
};

use super::{
  op::{Operator, OperatorType},
  token::{set_escape_bytes_value, Array, StringToken, TemplateStringToken},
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
}

enum TemplateStringSegment {
  Raw(String),
  Dynamic(ContextValueExecutor),
}

impl<'s> TryFrom<TypedExpr<'s>> for ContextValueExecutor {
  type Error = Error;
  fn try_from(typed_expr: TypedExpr<'s>) -> Result<Self, Self::Error> {
    let value_executor: ContextValueExecutor = match typed_expr {
      TypedExpr::Bool(bl) => (RofValue::from(bl.value), (bl.start_idx, bl.end_idx)).into(),
      TypedExpr::Number(num_lit) => {
        let value = match num_lit.value {
          NumberValue::Float(num) => Value::Float(num),
          NumberValue::Int(num) => Value::Int(num),
        };
        (RofValue::from(value), (num_lit.start_idx, num_lit.end_idx)).into()
      }
      TypedExpr::String(str_lit) => {
        let mut cur_str = String::from("");
        for escape_bytes in &str_lit.segments {
          set_escape_bytes_value(&mut cur_str, escape_bytes);
        }
        (
          RofValue::from(cur_str),
          (str_lit.start_idx, str_lit.end_idx),
        )
          .into()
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
        (
          (Box::new(
            move |ctx: &mut RofContext, output: &mut dyn Write| -> GenResult<RofValue> {
              let mut result = String::new();
              for seg in &str_executors {
                match seg {
                  TemplateStringSegment::Raw(str) => result.push_str(str),
                  TemplateStringSegment::Dynamic(executor) => {
                    result.push_str(&executor.exec(ctx, output)?.to_string())
                  }
                };
              }
              Ok(RofValue::from(result))
            },
          ) as ExecutorHandle),
          (tmpl_str.start_idx, tmpl_str.end_idx),
        )
          .into()
      }
      TypedExpr::Keyword(kw) => {
        let ctx_value: ContextValue = match kw.r#type {
          KeywordType::Undefined => RofValue::undefined().into(),
          KeywordType::Null => RofValue::null().into(),
          KeywordType::PipeTopic => (Box::new(
            |ctx: &mut RofContext, _: &mut dyn Write| -> GenResult<RofValue> {
              Ok(ctx.pipe.clone())
            },
          ) as ExecutorHandle)
            .into(),
          kw_type => (Box::new(
            move |_: &mut RofContext, _: &mut dyn Write| -> GenResult<RofValue> {
              Ok(Value::Keyword(kw_type.clone()).into())
            },
          ) as ExecutorHandle)
            .into(),
        };
        (ctx_value, (kw.start_idx, kw.end_idx)).into()
      }
      TypedExpr::Assign(assign) => {
        let location = (assign.left.get_start_index(), assign.right.get_end_index());
        match &assign.left.deref() {
          TypedExpr::Ident(ident) => {
            let right_executor = ContextValueExecutor::try_from(*assign.right)?;
            let name = ident.to_string();
            (
              (Box::new(
                move |ctx: &mut RofContext, output: &mut dyn Write| -> GenResult<RofValue> {
                  let value = right_executor.exec(ctx, output)?;
                  ctx.set(&name, value.clone());
                  Ok(value)
                },
              ) as ExecutorHandle),
              location,
            )
              .into()
          }
          _ => {
            let left_executor = ContextValueExecutor::try_from(*assign.left)?;
            let right_executor = ContextValueExecutor::try_from(*assign.right)?;
            (
              (Box::new(
                move |ctx: &mut RofContext, output: &mut dyn Write| -> GenResult<RofValue> {
                  let left_value = left_executor.exec(ctx, output)?;
                  let new_value = right_executor
                    .exec(ctx, output)?
                    .inner_value
                    .lock()
                    .unwrap()
                    .clone();
                  (*left_value.inner_value.lock().unwrap()) = new_value;
                  Ok(left_value)
                },
              ) as ExecutorHandle),
              location,
            )
              .into()
          }
        }
      }
      TypedExpr::Groups(group_exprs) => {
        let executors = group_exprs
          .groups
          .into_iter()
          .map(|expr| ContextValueExecutor::try_from(expr).unwrap())
          .collect::<Vec<ContextValueExecutor>>();
        (
          (Box::new(
            move |ctx: &mut RofContext, output: &mut dyn Write| -> GenResult<RofValue> {
              let mut value = RofValue::undefined();
              for executor in executors.iter() {
                value = executor.exec(ctx, output)?;
              }
              Ok(value)
            },
          ) as ExecutorHandle),
          (group_exprs.start_idx, group_exprs.end_idx),
        )
          .into()
      }
      TypedExpr::MemberVisitor(mem_vis) => {
        let location = (mem_vis.object.get_start_index(), mem_vis.end_idx);
        let obj_executor = ContextValueExecutor::try_from(*mem_vis.object)?;
        let key_executor = ContextValueExecutor::try_from(*mem_vis.key)?;
        let is_optional = mem_vis.optional;
        (
          (Box::new(
            move |ctx: &mut RofContext, output: &mut dyn Write| -> GenResult<RofValue> {
              let obj = obj_executor.exec(ctx, output)?;
              let key = key_executor.exec(ctx, output)?;
              let is_assign = ctx.get_assign();
              let value = if is_optional {
                if obj.is_nullish() {
                  RofValue::undefined()
                } else {
                  obj.get(&key, ctx).unwrap_or(RofValue::undefined())
                }
              } else {
                // not optional
                if is_assign {
                  // null/undefined
                  if obj.is_nullish() {
                    return Err(
                      RuntimeError::SetPropertyNullish(obj_executor.get_pos(), obj.to_string())
                        .into(),
                    );
                  }
                  match obj.get(&key, ctx) {
                    Some(value) => value,
                    None => {
                      let value = RofValue::undefined();
                      obj.set_property(&key, &value)?;
                      value
                    }
                  }
                } else {
                  if obj.is_nullish() {
                    return Err(
                      RuntimeError::GetPropertyNullish(obj_executor.get_pos(), obj.to_string())
                        .into(),
                    );
                  }
                  obj.get(&key, ctx).unwrap_or_else(RofValue::undefined)
                }
              };
              Ok(value)
            },
          ) as ExecutorHandle),
          location,
        )
          .into()
      }
      TypedExpr::Ident(ident) => {
        let name = std::str::from_utf8(&ident.value).unwrap().to_string();
        let code_range = (ident.start_idx, ident.end_idx);
        (
          (Box::new(
            move |ctx: &mut RofContext, _: &mut dyn Write| -> GenResult<RofValue> {
              ctx.set_position(code_range);
              if let Some(value) = ctx.get(&name) {
                Ok(value)
              } else {
                Err(RuntimeError::UndefinedVariable(code_range, name.clone()).into())
              }
            },
          ) as ExecutorHandle),
          code_range,
        )
          .into()
      }
      TypedExpr::ObjectVisitor(obj_vis) => {
        let end_idx = obj_vis.end_idx;
        let location = (obj_vis.object.get_start_index(), end_idx);
        let key_start_idx = end_idx - obj_vis.key.len();
        let obj_executor = ContextValueExecutor::try_from(*obj_vis.object)?;
        let mut key = RofValue::from(obj_vis.key);
        key.location = (key_start_idx, end_idx);
        let is_optional = obj_vis.optional;
        (
          (Box::new(
            move |ctx: &mut RofContext, output: &mut dyn Write| -> GenResult<RofValue> {
              let obj = obj_executor.exec(ctx, output)?;
              let is_assign = ctx.get_assign();
              let value = if is_optional {
                if obj.is_nullish() {
                  RofValue::undefined()
                } else {
                  obj.get(&key, ctx).unwrap_or(RofValue::undefined())
                }
              } else {
                // not optional
                if is_assign {
                  // null/undefined
                  if obj.is_nullish() {
                    return Err(
                      RuntimeError::SetPropertyNullish(obj_executor.get_pos(), obj.to_string())
                        .into(),
                    );
                  }
                  match obj.get(&key, ctx) {
                    Some(value) => value,
                    None => {
                      let value = RofValue::undefined();
                      obj.set_property(&key, &value)?;
                      value
                    }
                  }
                } else {
                  if obj.is_nullish() {
                    return Err(
                      RuntimeError::GetPropertyNullish(obj_executor.get_pos(), obj.to_string())
                        .into(),
                    );
                  }
                  obj.get(&key, ctx).unwrap_or_else(RofValue::undefined)
                }
              };
              Ok(value)
            },
          ) as ExecutorHandle),
          location,
        )
          .into()
      }
      TypedExpr::Fn(mut fn_call) => {
        let location = (fn_call.name.get_start_index(), fn_call.end_idx);
        if fn_call.anonymous {
          let value_executor = ContextValueExecutor::try_from(fn_call.args.pop().unwrap())?;
          let fn_args = fn_call.args;
          let mut params = Vec::with_capacity(fn_args.len());
          for arg in &fn_args {
            if let TypedExpr::Ident(ident) = arg {
              params.push(ident.to_string());
            } else {
              // shoulde be validate before the convert
              panic!("anonymous parameter should be identifier");
            }
          }
          (
            RofValue::from(Value::Function(Function {
              this: None,
              handle: Arc::new(move |_, mut args, ctx, output| {
                ctx.push_scope();
                for name in &params {
                  if args.is_empty() {
                    ctx.set(name, RofValue::from(Value::Undefined));
                  } else {
                    ctx.set(name, args.remove(0));
                  }
                }
                let result = value_executor.exec(ctx, output);
                ctx.pop_scope();
                result
              }),
            })),
            location,
          )
            .into()
        } else {
          let name_executor = ContextValueExecutor::try_from(*fn_call.name)?;
          let args_len = fn_call.args.len();
          let mut arg_executors = Vec::with_capacity(args_len);
          for cur_arg in fn_call.args {
            arg_executors.push(ContextValueExecutor::try_from(cur_arg)?);
          }
          let is_optional = fn_call.optional;
          (
            (Box::new(
              move |ctx: &mut RofContext, output: &mut dyn Write| -> GenResult<RofValue> {
                let name = name_executor.exec(ctx, output)?;
                if is_optional && name.is_nullish() {
                  return Ok(RofValue::undefined());
                }
                let get_runtime_args =
                  |ctx: &mut RofContext, output: &mut dyn Write| -> GenResult<Vec<RofValue>> {
                    let mut runtime_args = Vec::with_capacity(args_len);
                    for executor in &arg_executors {
                      runtime_args.push(executor.exec(ctx, output)?);
                    }
                    Ok(runtime_args)
                  };
                // check if is function
                if let Some(cur_fn) = name.as_fn() {
                  let args = get_runtime_args(ctx, output)?;
                  return cur_fn.exec(args, ctx, output);
                }
                // builtin functions
                if let Value::Keyword(kt) = name.inner_value.lock().unwrap().deref() {
                  let opt_fn_name = match kt {
                    KeywordType::If => Some("if"),
                    KeywordType::Elseif => Some("elseif"),
                    KeywordType::Else => Some("else"),
                    KeywordType::For => Some("for"),
                    KeywordType::Include => Some("include"),
                    _ => None,
                  };
                  if let Some(fn_name) = opt_fn_name {
                    let args = get_runtime_args(ctx, output)?;
                    ctx.set_position(name_executor.get_pos());
                    return ROF_BUILTIN_FUNCS.with_borrow(|fns| {
                      let cur_fn = fns.get(fn_name).unwrap();
                      cur_fn(&None, args, ctx, output)
                    });
                  }
                }
                Err(RuntimeError::CallNonFunction(name_executor.get_pos(), name.to_string()).into())
              },
            ) as ExecutorHandle),
            location,
          )
            .into()
        }
      }
      TypedExpr::Expr(expr) => {
        match expr {
          Expression::Binary(binary_expr) => {
            let op = binary_expr.op;
            let location = (
              binary_expr.left.get_start_index(),
              binary_expr.right.get_end_index(),
            );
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
              (
                (Box::new(
                  move |ctx: &mut RofContext, output: &mut dyn Write| -> GenResult<RofValue> {
                    let mut result = args.to_vec();
                    result.push(right_executor.exec(ctx, output)?);
                    Ok(RofValue::from(Value::Array(result)))
                  },
                ) as ExecutorHandle),
                location,
              )
                .into()
            } else {
              let left_executor = ContextValueExecutor::try_from(*binary_expr.left)?;
              let right_executor = ContextValueExecutor::try_from(*binary_expr.right)?;
              (
                (Box::new(
                  move |ctx: &mut RofContext, output: &mut dyn Write| -> GenResult<RofValue> {
                    let l = left_executor.exec(ctx, output)?;
                    // && or || or ?? need stop the execution
                    let value = if matches!(op.otype, OperatorType::LogicAnd) {
                      if l.is_true() {
                        right_executor.exec(ctx, output)?
                      } else {
                        l
                      }
                    } else if matches!(op.otype, OperatorType::LogicOr) {
                      if l.is_false() {
                        right_executor.exec(ctx, output)?
                      } else {
                        l
                      }
                    } else if matches!(op.otype, OperatorType::NullishCoalescing) {
                      if l.is_nullish() {
                        right_executor.exec(ctx, output)?
                      } else {
                        l
                      }
                    } else if matches!(op.otype, OperatorType::Pipeline) {
                      // pipeline need set the value first
                      // then replace the '%' to left execution result lazy
                      ctx.set_pipe(l);
                      right_executor.exec(ctx, output)?
                    } else {
                      let r = right_executor.exec(ctx, output)?;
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
                          (*l.inner_value.lock().unwrap()) = r.inner_value.lock().unwrap().clone();
                          l
                        }
                        _ => unreachable!("not supported operator:{:?}", op),
                      }
                    };
                    Ok(value)
                  },
                ) as ExecutorHandle),
                location,
              )
                .into()
            }
          }
          Expression::Unary(unary_expr) => {
            let op = unary_expr.op;
            let location = (unary_expr.start_idx, unary_expr.right.get_end_index());
            let right_executor = ContextValueExecutor::try_from(*unary_expr.right)?;
            (
              (Box::new(
                move |ctx: &mut RofContext, output: &mut dyn Write| -> GenResult<RofValue> {
                  let value = right_executor.exec(ctx, output)?;
                  let value = match op.otype {
                    OperatorType::UnaryNegation => -value,
                    OperatorType::LogicNot => !value,
                    OperatorType::BitNot => value.bitnot(),
                    OperatorType::PrefixIncrement => {
                      let value = value.to_number();
                      return match value.inner_value.lock().unwrap().deref_mut() {
                        Value::Int(a) => {
                          *a += 1;
                          Ok((*a).into())
                        }
                        Value::Float(a) => {
                          *a += 1.0;
                          Ok((*a).into())
                        }
                        _ => {
                          unreachable!(
                            "the rof value's to_number method must return a number value"
                          )
                        }
                      };
                    }
                    OperatorType::PrefixDecrement => {
                      let value = value.to_number();
                      return match value.inner_value.lock().unwrap().deref_mut() {
                        Value::Int(a) => {
                          *a -= 1;
                          Ok((*a).into())
                        }
                        Value::Float(a) => {
                          *a -= 1.0;
                          Ok((*a).into())
                        }
                        _ => {
                          unreachable!(
                            "the rof value's to_number method must return a number value"
                          )
                        }
                      };
                    }
                    OperatorType::PostfixIncrement => {
                      let value = value.to_number();
                      return match value.inner_value.lock().unwrap().deref_mut() {
                        Value::Int(a) => {
                          let value = (*a).into();
                          *a += 1;
                          Ok(value)
                        }
                        Value::Float(a) => {
                          let value = (*a).into();
                          *a += 1.0;
                          Ok(value)
                        }
                        _ => {
                          unreachable!(
                            "the rof value's to_number method must return a number value"
                          )
                        }
                      };
                    }
                    OperatorType::PostfixDecrement => {
                      let value = value.to_number();
                      return match value.inner_value.lock().unwrap().deref_mut() {
                        Value::Int(a) => {
                          let value = (*a).into();
                          *a -= 1;
                          Ok(value)
                        }
                        Value::Float(a) => {
                          let value = (*a).into();
                          *a -= 1.0;
                          Ok(value)
                        }
                        _ => {
                          unreachable!(
                            "the rof value's to_number method must return a number value"
                          )
                        }
                      };
                    }
                    OperatorType::UnaryPlus => value.unary_plus(),
                    _ => unreachable!(),
                  };
                  Ok(value)
                },
              ) as ExecutorHandle),
              location,
            )
              .into()
          }
          Expression::Cond(cond_expr) => {
            let location = (
              cond_expr.cond.get_start_index(),
              cond_expr.right.get_end_index(),
            );
            let cond_executor = ContextValueExecutor::try_from(*cond_expr.cond)?;
            let left_executor = ContextValueExecutor::try_from(*cond_expr.left)?;
            let right_executor = ContextValueExecutor::try_from(*cond_expr.right)?;
            (
              (Box::new(
                move |ctx: &mut RofContext, output: &mut dyn Write| -> GenResult<RofValue> {
                  let cond_value = cond_executor.exec(ctx, output)?;
                  if cond_value.is_true() {
                    left_executor.exec(ctx, output)
                  } else {
                    right_executor.exec(ctx, output)
                  }
                },
              ) as ExecutorHandle),
              location,
            )
              .into()
          }
        }
      }
      TypedExpr::Object(obj) => {
        let mut obj_kvs: Vec<(ContextValueExecutor, ContextValueExecutor)> = vec![];
        for (key, value) in obj.fields {
          obj_kvs.push((
            ContextValueExecutor::try_from(key)?,
            ContextValueExecutor::try_from(value)?,
          ));
        }
        (
          (Box::new(
            move |ctx: &mut RofContext, output: &mut dyn Write| -> GenResult<RofValue> {
              let mut map = BTreeMap::new();
              for (key_executor, value_executor) in &obj_kvs {
                map.insert(
                  key_executor.exec(ctx, output)?.to_string(),
                  value_executor.exec(ctx, output)?,
                );
              }
              Ok(RofValue::from(Value::Object(map)))
            },
          ) as ExecutorHandle),
          (obj.start_idx, obj.end_idx),
        )
          .into()
      }
      TypedExpr::Array(arr) => {
        let items = arr.items;
        let count = items.len();
        let mut arr_executors = Vec::with_capacity(count);
        for typed_expr in items {
          arr_executors.push(ContextValueExecutor::try_from(typed_expr)?);
        }
        (
          (Box::new(
            move |ctx: &mut RofContext, output: &mut dyn Write| -> GenResult<RofValue> {
              let mut items = Vec::with_capacity(count);
              for executor in &arr_executors {
                items.push(executor.exec(ctx, output)?);
              }
              Ok(RofValue::from(Value::Array(items)))
            },
          ) as ExecutorHandle),
          (arr.start_idx, arr.end_idx),
        )
          .into()
      }
    };
    Ok(value_executor)
  }
}
