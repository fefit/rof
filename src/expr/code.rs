use std::{cell::Cell, io::Write, ops::Deref, sync::Arc};

thread_local! {
  static EMIT_DEPTH: Cell<u16> = const { Cell::new(0) };
}

use crate::{
  error::RuntimeError,
  expr::{
    op::OperatorType,
    token::set_escape_bytes_value,
    typed::{ident_to_str, Assignment, Expression, KeywordType, NumberValue, TypedExpr},
  },
  func::builtin::builtin_funcs,
  types::{CodeRange, GenResult},
  value::{
    impls::{BitNot, Pow, StrictEq, StrictNotEq, TypeOf, UnaryPlus, Ushr},
    ConstValue, ContextValue, ContextValueExecutor, Function, RofStr, RofValue, Value,
  },
};

#[derive(Clone)]
pub(crate) enum InterpPart {
  Raw(RofStr),
  Code(Arc<[ExprOp]>),
}

#[derive(Clone)]
pub(crate) enum ExprOp {
  Const(ConstValue),
  Ident(RofStr),
  Root,
  Pipe,
  Keyword(KeywordType),
  GetAttr {
    key: RofStr,
    optional: bool,
    key_range: CodeRange,
  },
  GetRootAttr {
    key: RofStr,
    optional: bool,
    key_range: CodeRange,
  },
  GetItem {
    optional: bool,
    obj_pos: CodeRange,
  },
  Call {
    argc: u16,
    optional: bool,
    name_pos: CodeRange,
  },
  MakeArray(u16),
  MakeObject(u16),
  Interp(Arc<[InterpPart]>),
  Add,
  Sub,
  Mul,
  Div,
  Rem,
  Pow,
  Eq,
  Ne,
  Gt,
  Ge,
  Lt,
  Le,
  StrictEq,
  StrictNe,
  BitAnd,
  BitOr,
  BitXor,
  Shl,
  Shr,
  Ushr,
  Assign,
  AssignIdent(RofStr),
  BeginAssign,
  EndAssign,
  BumpIdent {
    name: RofStr,
    delta: i8,
    prefix: bool,
  },
  Bump {
    delta: i8,
    prefix: bool,
  },
  Neg,
  Not,
  BitNot,
  Plus,
  Jump(u32),
  JumpIfFalsePop(u32),
  JumpIfFalseKeep(u32),
  JumpIfTrueKeep(u32),
  JumpIfNotNullish(u32),
  SetPipe,
  Pop,
  MakeFn {
    params: Arc<[RofStr]>,
    body: Arc<[ExprOp]>,
  },
}

pub(crate) fn tape_may_assign(ops: &[ExprOp]) -> bool {
  ops.iter().any(|op| match op {
    ExprOp::Assign
    | ExprOp::AssignIdent(_)
    | ExprOp::BeginAssign
    | ExprOp::BumpIdent { .. }
    | ExprOp::Bump { .. } => true,
    ExprOp::Interp(parts) => parts.iter().any(|part| match part {
      InterpPart::Code(code) => tape_may_assign(code),
      InterpPart::Raw(_) => false,
    }),
    ExprOp::MakeFn { body, .. } => tape_may_assign(body),
    _ => false,
  })
}

pub(crate) fn tape_has_include(ops: &[ExprOp]) -> bool {
  ops.iter().any(|op| match op {
    ExprOp::Keyword(KeywordType::Include) => true,
    ExprOp::Interp(parts) => parts.iter().any(|part| match part {
      InterpPart::Code(code) => tape_has_include(code),
      InterpPart::Raw(_) => false,
    }),
    ExprOp::MakeFn { body, .. } => tape_has_include(body),
    _ => false,
  })
}

pub(crate) fn compile_typed(expr: TypedExpr<'_>) -> GenResult<ContextValueExecutor> {
  let location = expr.get_pos();
  if let TypedExpr::Expr(Expression::Binary(bin)) = &expr {
    if matches!(bin.op.otype, OperatorType::ForIn) {
      return compile_for_in(expr, location);
    }
  }
  let mut ops = Vec::new();
  emit(&mut ops, expr)?;
  Ok(simplify(ops, location))
}

fn compile_for_in(
  expr: TypedExpr<'_>,
  location: CodeRange,
) -> GenResult<ContextValueExecutor> {
  let TypedExpr::Expr(Expression::Binary(bin)) = expr else {
    return compile_typed(expr);
  };
  let mut names: Vec<RofStr> = Vec::new();
  match *bin.left {
    TypedExpr::Ident(ident) => names.push(ident_to_str(&ident)),
    TypedExpr::Groups(group_expr) => {
      for group_item in group_expr.groups {
        if let TypedExpr::Ident(ident) = group_item {
          names.push(ident_to_str(&ident));
        }
      }
    }
    _ => {}
  }
  let target = compile_typed(*bin.right)?;
  Ok(
    (
      ContextValue::ForIn {
        names: Arc::from(names),
        target: Box::new(target),
      },
      location,
    )
      .into(),
  )
}

fn simplify(mut ops: Vec<ExprOp>, location: CodeRange) -> ContextValueExecutor {
  let value = if let Some(path) = fold_path(&ops, location) {
    path
  } else if ops.len() == 1 {
    match ops.pop().unwrap() {
      ExprOp::Const(c) => ContextValue::Const(c),
      ExprOp::Ident(n) => ContextValue::Ident(n),
      ExprOp::Root => ContextValue::Root,
      ExprOp::Pipe => ContextValue::Pipe,
      ExprOp::Keyword(k) => ContextValue::Keyword(k),
      other => ContextValue::Tape(Arc::from([other])),
    }
  } else if ops.is_empty() {
    ContextValue::Const(ConstValue::Undefined)
  } else {
    ContextValue::Tape(Arc::from(ops))
  };
  (value, location).into()
}

fn fold_path(ops: &[ExprOp], location: CodeRange) -> Option<ContextValue> {
  if ops.is_empty() {
    return None;
  }
  let mut keys: Vec<(RofStr, bool, CodeRange)> = Vec::new();
  let mut i = ops.len();
  while i > 0 {
    if let ExprOp::GetAttr {
      key,
      optional,
      key_range,
    } = &ops[i - 1]
    {
      keys.push((key.clone(), *optional, *key_range));
      i -= 1;
    } else {
      break;
    }
  }
  keys.reverse();
  if i != 1 {
    return None;
  }
  let base_optional = match &ops[0] {
    ExprOp::GetRootAttr { optional, .. } => *optional,
    _ => false,
  };
  if base_optional || keys.iter().any(|(_, optional, _)| *optional) {
    return None;
  }
  let mut object = match &ops[0] {
    ExprOp::Ident(n) => {
      if keys.is_empty() {
        return None;
      }
      ContextValue::Ident(n.clone())
    }
    ExprOp::Root => {
      if keys.is_empty() {
        return None;
      }
      let (key, optional, key_range) = keys.remove(0);
      ContextValue::RootField {
        key,
        optional,
        key_range,
      }
    }
    ExprOp::GetRootAttr {
      key,
      optional,
      key_range,
    } => ContextValue::RootField {
      key: key.clone(),
      optional: *optional,
      key_range: *key_range,
    },
    _ => return None,
  };
  for (key, optional, key_range) in keys {
    object = ContextValue::Field {
      object: Box::new((object, location).into()),
      key,
      optional,
      key_range,
    };
  }
  Some(object)
}

fn emit(ops: &mut Vec<ExprOp>, expr: TypedExpr<'_>) -> GenResult<()> {
  struct DepthGuard;
  impl Drop for DepthGuard {
    fn drop(&mut self) {
      EMIT_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
    }
  }
  let too_deep = EMIT_DEPTH.with(|d| {
    let n = d.get();
    if n >= 32 {
      true
    } else {
      d.set(n + 1);
      false
    }
  });
  if too_deep {
    return Err(
      RuntimeError::UnexpectedValue((0, 0), String::from("expression nested too deeply")).into(),
    );
  }
  let _guard = DepthGuard;
  match expr {
    TypedExpr::Bool(bl) => ops.push(ExprOp::Const(ConstValue::Bool(bl.value))),
    TypedExpr::Number(num) => ops.push(ExprOp::Const(match num.value {
      NumberValue::Float(n) => ConstValue::Float(n),
      NumberValue::Int(n) => ConstValue::Int(n),
    })),
    TypedExpr::String(str_lit) => {
      let mut cur = String::new();
      for escape_bytes in &str_lit.segments {
        set_escape_bytes_value(&mut cur, escape_bytes);
      }
      ops.push(ExprOp::Const(ConstValue::String(RofStr::from(cur))));
    }
    TypedExpr::TemplateString(mut tmpl_str) => {
      let mut parts: Vec<InterpPart> = Vec::new();
      let mut cur = String::new();
      let mut expr_in_str_index = tmpl_str.get_expr_index(0);
      for (index, escape_bytes) in tmpl_str.segments.iter().enumerate() {
        if expr_in_str_index == Some(index) {
          if !cur.is_empty() {
            parts.push(InterpPart::Raw(RofStr::from(std::mem::take(&mut cur))));
          }
          let nested = tmpl_str.exprs.remove(0).1;
          parts.push(InterpPart::Code(emit_tape(nested)?));
          expr_in_str_index = tmpl_str.get_expr_index(0);
        }
        set_escape_bytes_value(&mut cur, escape_bytes);
      }
      if !cur.is_empty() {
        parts.push(InterpPart::Raw(RofStr::from(cur)));
      }
      for (_, nested) in tmpl_str.exprs {
        parts.push(InterpPart::Code(emit_tape(nested)?));
      }
      ops.push(ExprOp::Interp(Arc::from(parts)));
    }
    TypedExpr::Keyword(kw) => match kw.r#type {
      KeywordType::Undefined => ops.push(ExprOp::Const(ConstValue::Undefined)),
      KeywordType::Null => ops.push(ExprOp::Const(ConstValue::Null)),
      KeywordType::PipeTopic => ops.push(ExprOp::Pipe),
      other => ops.push(ExprOp::Keyword(other)),
    },
    TypedExpr::Ident(ident) => {
      if ident.value.as_ref() == b"$" {
        ops.push(ExprOp::Root);
      } else if ident.value.as_ref() == b"Infinity" {
        ops.push(ExprOp::Const(ConstValue::Float(f64::INFINITY)));
      } else if ident.value.as_ref() == b"NaN" {
        ops.push(ExprOp::Const(ConstValue::Float(<f64>::NAN)));
      } else {
        ops.push(ExprOp::Ident(ident_to_str(&ident)));
      }
    }
    TypedExpr::Assign(Assignment { left, right, .. }) => match *left {
      TypedExpr::Ident(ident) => {
        emit(ops, *right)?;
        ops.push(ExprOp::AssignIdent(ident_to_str(&ident)));
      }
      left => {
        ops.push(ExprOp::BeginAssign);
        emit(ops, left)?;
        ops.push(ExprOp::EndAssign);
        emit(ops, *right)?;
        ops.push(ExprOp::Assign);
      }
    },
    TypedExpr::Groups(group_exprs) => {
      let total = group_exprs.groups.len();
      for (i, group) in group_exprs.groups.into_iter().enumerate() {
        emit(ops, group)?;
        if i + 1 < total {
          ops.push(ExprOp::Pop);
        }
      }
    }
    TypedExpr::MemberVisitor(mem_vis) => {
      let obj_pos = mem_vis.object.get_pos();
      emit(ops, *mem_vis.object)?;
      emit(ops, *mem_vis.key)?;
      ops.push(ExprOp::GetItem {
        optional: mem_vis.optional,
        obj_pos,
      });
    }
    TypedExpr::ObjectVisitor(obj_vis) => {
      let end_idx = obj_vis.end_idx;
      let key_range = (end_idx - obj_vis.key.len(), end_idx);
      let key = RofStr::from(obj_vis.key.as_str());
      let optional = obj_vis.optional;
      match *obj_vis.object {
        TypedExpr::Ident(ident) if ident.value.as_ref() == b"$" => {
          ops.push(ExprOp::GetRootAttr {
            key,
            optional,
            key_range,
          });
        }
        object => {
          emit(ops, object)?;
          ops.push(ExprOp::GetAttr {
            key,
            optional,
            key_range,
          });
        }
      }
    }
    TypedExpr::Fn(mut fn_call) => {
      if fn_call.anonymous {
        let body = emit_tape(fn_call.args.pop().unwrap())?;
        let mut params = Vec::with_capacity(fn_call.args.len());
        for arg in fn_call.args {
          if let TypedExpr::Ident(ident) = arg {
            params.push(ident_to_str(&ident));
          } else {
            panic!("anonymous parameter should be identifier");
          }
        }
        ops.push(ExprOp::MakeFn {
          params: Arc::from(params),
          body,
        });
      } else {
        let name_pos = fn_call.name.get_pos();
        let argc = fn_call.args.len() as u16;
        emit(ops, *fn_call.name)?;
        for arg in fn_call.args {
          emit(ops, arg)?;
        }
        ops.push(ExprOp::Call {
          argc,
          optional: fn_call.optional,
          name_pos,
        });
      }
    }
    TypedExpr::Expr(Expression::Binary(bin)) => {
      let otype = bin.op.otype;
      match otype {
        OperatorType::LogicAnd => {
          emit(ops, *bin.left)?;
          let j = ops.len();
          ops.push(ExprOp::JumpIfFalseKeep(0));
          emit(ops, *bin.right)?;
          let to = ops.len() as u32;
          patch_jump(ops, j, to);
        }
        OperatorType::LogicOr => {
          emit(ops, *bin.left)?;
          let j = ops.len();
          ops.push(ExprOp::JumpIfTrueKeep(0));
          emit(ops, *bin.right)?;
          let to = ops.len() as u32;
          patch_jump(ops, j, to);
        }
        OperatorType::NullishCoalescing => {
          emit(ops, *bin.left)?;
          let j = ops.len();
          ops.push(ExprOp::JumpIfNotNullish(0));
          emit(ops, *bin.right)?;
          let to = ops.len() as u32;
          patch_jump(ops, j, to);
        }
        OperatorType::Pipeline => {
          emit(ops, *bin.left)?;
          ops.push(ExprOp::SetPipe);
          emit(ops, *bin.right)?;
        }
        OperatorType::ForIn => {
          let mut n = 0u16;
          match *bin.left {
            TypedExpr::Ident(ident) => {
              ops.push(ExprOp::Const(ConstValue::String(ident_to_str(&ident))));
              n = 1;
            }
            TypedExpr::Groups(group_expr) => {
              for group_item in group_expr.groups {
                if let TypedExpr::Ident(ident) = group_item {
                  ops.push(ExprOp::Const(ConstValue::String(ident_to_str(&ident))));
                  n += 1;
                }
              }
            }
            left => emit(ops, left)?,
          }
          emit(ops, *bin.right)?;
          ops.push(ExprOp::MakeArray(n + 1));
        }
        _ => {
          emit(ops, *bin.left)?;
          emit(ops, *bin.right)?;
          ops.push(bin_op(otype));
        }
      }
    }
    TypedExpr::Expr(Expression::Unary(unary)) => {
      let otype = unary.op.otype;
      let is_bump = matches!(
        otype,
        OperatorType::PrefixIncrement
          | OperatorType::PrefixDecrement
          | OperatorType::PostfixIncrement
          | OperatorType::PostfixDecrement
      );
      if is_bump {
        let delta: i8 = match otype {
          OperatorType::PrefixIncrement | OperatorType::PostfixIncrement => 1,
          _ => -1,
        };
        let prefix = matches!(
          otype,
          OperatorType::PrefixIncrement | OperatorType::PrefixDecrement
        );
        match *unary.right {
          TypedExpr::Ident(ident) => ops.push(ExprOp::BumpIdent {
            name: ident_to_str(&ident),
            delta,
            prefix,
          }),
          right => {
            ops.push(ExprOp::BeginAssign);
            emit(ops, right)?;
            ops.push(ExprOp::EndAssign);
            ops.push(ExprOp::Bump { delta, prefix });
          }
        }
      } else {
        emit(ops, *unary.right)?;
        ops.push(match otype {
          OperatorType::UnaryNegation => ExprOp::Neg,
          OperatorType::LogicNot => ExprOp::Not,
          OperatorType::BitNot => ExprOp::BitNot,
          _ => ExprOp::Plus,
        });
      }
    }
    TypedExpr::Expr(Expression::Cond(cond)) => {
      emit(ops, *cond.cond)?;
      let j_else = ops.len();
      ops.push(ExprOp::JumpIfFalsePop(0));
      emit(ops, *cond.left)?;
      let j_end = ops.len();
      ops.push(ExprOp::Jump(0));
      let else_ip = ops.len() as u32;
      patch_jump(ops, j_else, else_ip);
      emit(ops, *cond.right)?;
      let end_ip = ops.len() as u32;
      patch_jump(ops, j_end, end_ip);
    }
    TypedExpr::Object(obj) => {
      let n = obj.fields.len() as u16;
      for (key, value) in obj.fields {
        emit(ops, key)?;
        emit(ops, value)?;
      }
      ops.push(ExprOp::MakeObject(n));
    }
    TypedExpr::Array(arr) => {
      let n = arr.items.len() as u16;
      for item in arr.items {
        emit(ops, item)?;
      }
      ops.push(ExprOp::MakeArray(n));
    }
  }
  Ok(())
}

fn emit_tape(expr: TypedExpr<'_>) -> GenResult<Arc<[ExprOp]>> {
  let mut ops = Vec::new();
  emit(&mut ops, expr)?;
  Ok(Arc::from(ops))
}

fn bin_op(otype: OperatorType) -> ExprOp {
  match otype {
    OperatorType::Addition => ExprOp::Add,
    OperatorType::Subtraction => ExprOp::Sub,
    OperatorType::Multiplication => ExprOp::Mul,
    OperatorType::Division => ExprOp::Div,
    OperatorType::Remainder => ExprOp::Rem,
    OperatorType::Exponentiation => ExprOp::Pow,
    OperatorType::Equality => ExprOp::Eq,
    OperatorType::Inequality => ExprOp::Ne,
    OperatorType::GreaterThan => ExprOp::Gt,
    OperatorType::GreaterThanOrEqual => ExprOp::Ge,
    OperatorType::LessThan => ExprOp::Lt,
    OperatorType::LessThanOrEqual => ExprOp::Le,
    OperatorType::BitAnd => ExprOp::BitAnd,
    OperatorType::BitOr => ExprOp::BitOr,
    OperatorType::BitXor => ExprOp::BitXor,
    OperatorType::BitwiseLeftShift => ExprOp::Shl,
    OperatorType::BitwiseRightShift => ExprOp::Shr,
    OperatorType::BitwiseUnsignRightShift => ExprOp::Ushr,
    OperatorType::StrictEquality => ExprOp::StrictEq,
    OperatorType::StrictInequality => ExprOp::StrictNe,
    OperatorType::Assign => ExprOp::Assign,
    _ => unreachable!("not supported operator:{:?}", otype),
  }
}

fn patch_jump(ops: &mut [ExprOp], idx: usize, to: u32) {
  match &mut ops[idx] {
    ExprOp::Jump(slot)
    | ExprOp::JumpIfFalsePop(slot)
    | ExprOp::JumpIfFalseKeep(slot)
    | ExprOp::JumpIfTrueKeep(slot)
    | ExprOp::JumpIfNotNullish(slot) => *slot = to,
    _ => unreachable!("patch non-jump"),
  }
}

fn pop(stack: &mut Vec<RofValue>) -> RofValue {
  stack.pop().expect("expression stack underflow")
}

pub(crate) fn exec_tape(
  ops: &[ExprOp],
  ctx: &mut crate::context::RofContext,
  output: &mut dyn Write,
) -> GenResult<RofValue> {
  let mut stack: Vec<RofValue> = Vec::with_capacity(8);
  let mut ip = 0usize;
  while ip < ops.len() {
    match &ops[ip] {
      ExprOp::Const(c) => stack.push(RofValue::from(c.clone())),
      ExprOp::Ident(name) => {
        if let Some(value) = ctx.get(name.as_str()) {
          stack.push(value);
        } else {
          return Err(
            RuntimeError::UndefinedVariable(*ctx.get_position(), name.to_string()).into(),
          );
        }
      }
      ExprOp::Root => stack.push(ctx.data.clone()),
      ExprOp::Pipe => stack.push(ctx.pipe.clone()),
      ExprOp::Keyword(kw) => stack.push(RofValue::from(Value::Keyword(*kw))),
      ExprOp::GetAttr {
        key,
        optional,
        key_range,
      } => {
        ctx.set_position(*key_range);
        let obj = pop(&mut stack);
        let is_assign = ctx.get_assign();
        let obj_pos = obj.location;
        stack.push(obj.access_prop(key, *optional, is_assign, obj_pos, ctx)?);
      }
      ExprOp::GetRootAttr {
        key,
        optional,
        key_range,
      } => {
        ctx.set_position(*key_range);
        let is_assign = ctx.get_assign();
        let data = ctx.data.clone();
        stack.push(data.access_prop(key, *optional, is_assign, *key_range, ctx)?);
      }
      ExprOp::GetItem { optional, obj_pos } => {
        let key = pop(&mut stack);
        let obj = pop(&mut stack);
        let is_assign = ctx.get_assign();
        let value = if *optional {
          if obj.is_nullish() {
            RofValue::undefined()
          } else {
            obj.get(&key, ctx).unwrap_or_else(RofValue::undefined)
          }
        } else if is_assign {
          if obj.is_nullish() {
            return Err(
              RuntimeError::SetPropertyNullish(*obj_pos, String::from(obj.type_of())).into(),
            );
          }
          if let Some(value) = obj.get(&key, ctx) {
            if value.is_fn() {
              value
            } else {
              obj.share_property(&key)?
            }
          } else {
            obj.share_property(&key)?
          }
        } else if obj.is_nullish() {
          RofValue::undefined()
        } else {
          obj.get(&key, ctx).unwrap_or_else(RofValue::undefined)
        };
        stack.push(value);
      }
      ExprOp::Call {
        argc,
        optional,
        name_pos,
      } => {
        let argc = *argc as usize;
        let mut args = Vec::with_capacity(argc);
        for _ in 0..argc {
          args.push(pop(&mut stack));
        }
        args.reverse();
        let name = pop(&mut stack);
        if *optional && name.is_nullish() {
          stack.push(RofValue::undefined());
          ip += 1;
          continue;
        }
        if let Some(cur_fn) = name.as_fn() {
          stack.push(cur_fn.exec(args, ctx, output)?);
          ip += 1;
          continue;
        }
        let builtin = match name.borrow().deref() {
          Value::Keyword(KeywordType::If) => Some("if"),
          Value::Keyword(KeywordType::Elseif) => Some("elseif"),
          Value::Keyword(KeywordType::Else) => Some("else"),
          Value::Keyword(KeywordType::For) => Some("for"),
          Value::Keyword(KeywordType::Include) => Some("include"),
          _ => None,
        };
        if let Some(fn_name) = builtin {
          ctx.set_position(*name_pos);
          let cur_fn = builtin_funcs()
            .get(fn_name)
            .cloned()
            .expect("builtin function must exist");
          stack.push(cur_fn(&None, args, ctx, output)?);
        } else {
          return Err(
            RuntimeError::CallNonFunction(*name_pos, String::from(name.type_of())).into(),
          );
        }
      }
      ExprOp::MakeArray(n) => {
        let n = *n as usize;
        let mut items = Vec::with_capacity(n);
        for _ in 0..n {
          items.push(pop(&mut stack));
        }
        items.reverse();
        stack.push(RofValue::from(items));
      }
      ExprOp::MakeObject(n) => {
        let n = *n as usize;
        let mut pairs = Vec::with_capacity(n);
        for _ in 0..n {
          let value = pop(&mut stack);
          let key = pop(&mut stack);
          pairs.push((key, value));
        }
        let mut map = crate::value::RofObject::with_capacity(n);
        for (key, value) in pairs.into_iter().rev() {
          map.insert(key.to_key(), value);
        }
        stack.push(RofValue::from(Value::Object(map)));
      }
      ExprOp::Interp(parts) => {
        let cap: usize = parts
          .iter()
          .map(|p| match p {
            InterpPart::Raw(s) => s.len(),
            InterpPart::Code(_) => 8,
          })
          .sum();
        let mut result = String::with_capacity(cap);
        for part in parts.iter() {
          match part {
            InterpPart::Raw(s) => result.push_str(s.as_str()),
            InterpPart::Code(code) => {
              exec_tape(code, ctx, output)?.append_to(&mut result);
            }
          }
        }
        stack.push(RofValue::from(result));
      }
      ExprOp::Add => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push(l + r);
      }
      ExprOp::Sub => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push(l - r);
      }
      ExprOp::Mul => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push(l * r);
      }
      ExprOp::Div => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push(l / r);
      }
      ExprOp::Rem => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push(l % r);
      }
      ExprOp::Pow => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push(l.pow(r));
      }
      ExprOp::Eq => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push((l == r).into());
      }
      ExprOp::Ne => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push((l != r).into());
      }
      ExprOp::Gt => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push((l > r).into());
      }
      ExprOp::Ge => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push((l >= r).into());
      }
      ExprOp::Lt => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push((l < r).into());
      }
      ExprOp::Le => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push((l <= r).into());
      }
      ExprOp::StrictEq => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push(l.strict_eq(&r).into());
      }
      ExprOp::StrictNe => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push(l.strict_not_eq(&r).into());
      }
      ExprOp::BitAnd => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push(l & r);
      }
      ExprOp::BitOr => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push(l | r);
      }
      ExprOp::BitXor => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push(l ^ r);
      }
      ExprOp::Shl => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push(l << r);
      }
      ExprOp::Shr => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push(l >> r);
      }
      ExprOp::Ushr => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        stack.push(l.ushr(r));
      }
      ExprOp::Assign => {
        let r = pop(&mut stack);
        let l = pop(&mut stack);
        l.assign_from(&r);
        stack.push(l);
      }
      ExprOp::AssignIdent(name) => {
        let value = stack.last().cloned().unwrap_or_else(RofValue::undefined);
        ctx.set_key(name.clone(), value);
      }
      ExprOp::BeginAssign => ctx.set_assign(true),
      ExprOp::EndAssign => ctx.set_assign(false),
      ExprOp::BumpIdent {
        name,
        delta,
        prefix,
      } => {
        let cur = ctx.get(name.as_str()).ok_or_else(|| {
          RuntimeError::UndefinedVariable(*ctx.get_position(), name.to_string())
        })?;
        let (old, new) = cur.bump_number(*delta as i64);
        ctx.set_key(name.clone(), new.clone());
        stack.push(if *prefix { new } else { old });
      }
      ExprOp::Bump { delta, prefix } => {
        let value = pop(&mut stack);
        let (old, new) = value.bump_number(*delta as i64);
        value.assign_from(&new);
        stack.push(if *prefix { new } else { old });
      }
      ExprOp::Neg => {
        let v = pop(&mut stack);
        stack.push(-v);
      }
      ExprOp::Not => {
        let v = pop(&mut stack);
        stack.push(!v);
      }
      ExprOp::BitNot => {
        let v = pop(&mut stack);
        stack.push(v.bitnot());
      }
      ExprOp::Plus => {
        let v = pop(&mut stack);
        stack.push(v.unary_plus());
      }
      ExprOp::Jump(to) => {
        ip = *to as usize;
        continue;
      }
      ExprOp::JumpIfFalsePop(to) => {
        let c = pop(&mut stack);
        if !c.is_true() {
          ip = *to as usize;
          continue;
        }
      }
      ExprOp::JumpIfFalseKeep(to) => {
        if !stack.last().map(|v| v.is_true()).unwrap_or(false) {
          ip = *to as usize;
          continue;
        }
        pop(&mut stack);
      }
      ExprOp::JumpIfTrueKeep(to) => {
        if stack.last().map(|v| v.is_true()).unwrap_or(false) {
          ip = *to as usize;
          continue;
        }
        pop(&mut stack);
      }
      ExprOp::JumpIfNotNullish(to) => {
        if !stack.last().map(|v| v.is_nullish()).unwrap_or(true) {
          ip = *to as usize;
          continue;
        }
        pop(&mut stack);
      }
      ExprOp::SetPipe => {
        let v = pop(&mut stack);
        ctx.set_pipe(v);
      }
      ExprOp::Pop => {
        pop(&mut stack);
      }
      ExprOp::MakeFn { params, body } => {
        let params = params.clone();
        let body = body.clone();
        stack.push(RofValue::from(Value::Function(Function {
          this: None,
          handle: Arc::new(move |_, mut args, ctx, output| {
            ctx.push_scope();
            for name in params.iter() {
              let value = if args.is_empty() {
                RofValue::undefined()
              } else {
                args.remove(0)
              };
              ctx.set_key(name.clone(), value);
            }
            let result = exec_tape(&body, ctx, output);
            ctx.pop_scope();
            result
          }),
        })));
      }
    }
    ip += 1;
  }
  Ok(stack.pop().unwrap_or_else(RofValue::undefined))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::expr::Expr;
  use crate::value::{ConstValue, RofStr, RofValue};

  #[test]
  fn compile_and_tape_helpers() {
    for code in [
      "1+2",
      "$.a.b",
      "a?.b",
      "a[0]",
      "a?.[0]",
      "(x)=>x",
      "`hi ${1}`",
      "true?1:2",
      "1&&2",
      "0||1",
      "null??1",
      "a=1",
      "++a",
      "a++",
      "~1",
      "!0",
      "+1",
      "-1",
      "1>>>2",
      "1>=2",
      "1<=2",
      "1===2",
      "1!==2",
      "include('x')",
      "for((v,k) in xs)",
      "{a:1}",
      "[1,2]",
      "obj.if",
      "v in xs",
      "1 in xs",
      "(v,k) in xs",
      "a?.()",
      "a[1+2]",
    ] {
      let mut expr = Expr::new();
      if expr.parse(code).is_ok() {
        if let Ok(typed) = expr.typed() {
          let _ = compile_typed(typed);
        }
      }
    }
    let ident = crate::expr::typed::Identifier {
      value: std::borrow::Cow::Borrowed(&b"v"[..]),
      start_idx: 0,
      end_idx: 1,
    };
    let xs = crate::expr::typed::Identifier {
      value: std::borrow::Cow::Borrowed(&b"xs"[..]),
      start_idx: 5,
      end_idx: 7,
    };
    let for_ident = TypedExpr::Expr(crate::expr::typed::Expression::Binary(
      crate::expr::typed::BinaryExpression {
        op: &crate::expr::op::OP_IN,
        left: Box::new(TypedExpr::Ident(ident)),
        right: Box::new(TypedExpr::Ident(xs)),
      },
    ));
    let _ = compile_typed(for_ident);
    let for_other = TypedExpr::Expr(crate::expr::typed::Expression::Binary(
      crate::expr::typed::BinaryExpression {
        op: &crate::expr::op::OP_IN,
        left: Box::new(TypedExpr::Number(crate::expr::typed::NumberLiteral {
          value: crate::expr::typed::NumberValue::Int(1),
          start_idx: 0,
          end_idx: 1,
        })),
        right: Box::new(TypedExpr::Ident(crate::expr::typed::Identifier {
          value: std::borrow::Cow::Borrowed(&b"xs"[..]),
          start_idx: 5,
          end_idx: 7,
        })),
      },
    ));
    let _ = compile_typed(for_other);
    let ops = [
      ExprOp::Assign,
      ExprOp::Keyword(KeywordType::Include),
      ExprOp::Interp(Arc::from(vec![
        InterpPart::Raw(RofStr::from("x")),
        InterpPart::Code(Arc::from([ExprOp::Assign])),
      ])),
      ExprOp::MakeFn {
        params: Arc::from(vec![RofStr::from("x")]),
        body: Arc::from([ExprOp::Keyword(KeywordType::Include)]),
      },
    ];
    assert!(tape_may_assign(&ops));
    assert!(tape_has_include(&ops));
    assert!(!tape_may_assign(&[ExprOp::Add]));
    assert!(!tape_has_include(&[ExprOp::Add]));

    let ident = TypedExpr::Ident(crate::expr::typed::Identifier {
      value: std::borrow::Cow::Borrowed(&b"x"[..]),
      start_idx: 0,
      end_idx: 1,
    });
    let _ = compile_for_in(ident, (0, 0));
    let _ = simplify(vec![ExprOp::Pipe], (0, 0));
    let _ = simplify(vec![ExprOp::Keyword(KeywordType::If)], (0, 0));
    let _ = simplify(vec![], (0, 0));
    let _ = simplify(vec![ExprOp::Add, ExprOp::Const(ConstValue::Int(1))], (0, 0));
    let _ = fold_path(&[], (0, 0));
    let ident_ops = [
      ExprOp::Ident(RofStr::from("a")),
      ExprOp::GetAttr {
        key: RofStr::from("b"),
        optional: false,
        key_range: (0, 0),
      },
    ];
    let _ = fold_path(&ident_ops, (0, 0));
    let root_ops = [
      ExprOp::Root,
      ExprOp::GetAttr {
        key: RofStr::from("b"),
        optional: false,
        key_range: (0, 0),
      },
    ];
    let _ = fold_path(&root_ops, (0, 0));
    let _ = bin_op(OperatorType::BitwiseUnsignRightShift);
    let _ = bin_op(OperatorType::Assign);
    let mut ctx = crate::context::RofContext::new();
    let mut out = vec![];
    let _ = exec_tape(
      &[
        ExprOp::Const(ConstValue::Int(-8)),
        ExprOp::Const(ConstValue::Int(2)),
        ExprOp::Ushr,
      ],
      &mut ctx,
      &mut out,
    );
    let _ = exec_tape(
      &[
        ExprOp::Const(ConstValue::Null),
        ExprOp::Const(ConstValue::Int(0)),
        ExprOp::GetItem {
          optional: true,
          obj_pos: (0, 0),
        },
      ],
      &mut ctx,
      &mut out,
    );
    let _ = exec_tape(
      &[
        ExprOp::Const(ConstValue::Null),
        ExprOp::Call {
          argc: 0,
          optional: true,
          name_pos: (0, 0),
        },
      ],
      &mut ctx,
      &mut out,
    );
    ctx.set("n", RofValue::from(1i64));
    let _ = exec_tape(
      &[ExprOp::BumpIdent {
        name: RofStr::from("missing"),
        delta: 1,
        prefix: true,
      }],
      &mut ctx,
      &mut out,
    );
    let obj = RofValue::from_str("{a:1}", None).unwrap();
    ctx.data = obj;
    let _ = exec_tape(
      &[
        ExprOp::Root,
        ExprOp::Const(ConstValue::String(RofStr::from("a"))),
        ExprOp::GetItem {
          optional: false,
          obj_pos: (0, 0),
        },
      ],
      &mut ctx,
      &mut out,
    );
    ctx.set_assign(true);
    let _ = exec_tape(
      &[
        ExprOp::Root,
        ExprOp::Const(ConstValue::String(RofStr::from("a"))),
        ExprOp::GetItem {
          optional: false,
          obj_pos: (0, 0),
        },
      ],
      &mut ctx,
      &mut out,
    );
    ctx.set_assign(false);
    ctx.data = RofValue::from(vec![RofValue::from(1i64)]);
    let _ = exec_tape(
      &[
        ExprOp::Root,
        ExprOp::Const(ConstValue::Int(0)),
        ExprOp::GetItem {
          optional: true,
          obj_pos: (0, 0),
        },
      ],
      &mut ctx,
      &mut out,
    );
    ctx.set_assign(true);
    let fns = RofValue::from(vec![RofValue::from(
      crate::func::global::global_funcs()
        .get("date")
        .cloned()
        .unwrap(),
    )]);
    ctx.data = fns;
    let _ = exec_tape(
      &[
        ExprOp::Root,
        ExprOp::Const(ConstValue::Int(0)),
        ExprOp::GetItem {
          optional: false,
          obj_pos: (0, 0),
        },
      ],
      &mut ctx,
      &mut out,
    );
    ctx.set_assign(false);
    for kw in [
      KeywordType::Elseif,
      KeywordType::Else,
      KeywordType::For,
    ] {
      let _ = exec_tape(
        &[
          ExprOp::Keyword(kw),
          ExprOp::Const(ConstValue::Int(1)),
          ExprOp::Call {
            argc: 1,
            optional: false,
            name_pos: (0, 0),
          },
        ],
        &mut ctx,
        &mut out,
      );
    }
  }

  #[test]
  #[should_panic(expected = "anonymous parameter should be identifier")]
  fn anonymous_fn_rejects_non_ident_param() {
    let num = TypedExpr::Number(crate::expr::typed::NumberLiteral {
      value: crate::expr::typed::NumberValue::Int(1),
      start_idx: 0,
      end_idx: 1,
    });
    let body = TypedExpr::Number(crate::expr::typed::NumberLiteral {
      value: crate::expr::typed::NumberValue::Int(2),
      start_idx: 2,
      end_idx: 3,
    });
    let typed = TypedExpr::Fn(crate::expr::typed::FunctionCall {
      optional: false,
      anonymous: true,
      end_idx: 3,
      name: Box::new(TypedExpr::Keyword(crate::expr::typed::Keyword {
        r#type: KeywordType::Undefined,
        start_idx: 0,
        end_idx: 0,
      })),
      args: vec![num, body],
    });
    let _ = compile_typed(typed);
  }

  #[test]
  #[should_panic]
  fn bin_op_rejects_non_binary() {
    let _ = bin_op(OperatorType::Sequence);
  }

  #[test]
  #[should_panic(expected = "patch non-jump")]
  fn patch_jump_rejects_add() {
    patch_jump(&mut [ExprOp::Add], 0, 1);
  }
}
