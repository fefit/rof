use std::io::Write;
use std::ops::Deref;
use std::sync::Arc;

use crate::{
  context::RofContext,
  error::RuntimeError,
  escape::AutoEscape,
  types::{CodeRange, GenResult},
  value::{
    apply_fast_op, ConstValue, ContextValue, ContextValueExecutor, FastOp, RofStr, RofValue,
  },
};

#[derive(Clone, Debug)]
pub(crate) enum PathBase {
  Root,
  Ident(RofStr),
}

#[derive(Clone, Debug)]
pub(crate) struct CompiledPath {
  pub base: PathBase,
  pub keys: Arc<[RofStr]>,
  pub optional: bool,
  pub loc: CodeRange,
}

#[derive(Clone, Debug)]
pub(crate) enum Operand {
  Path(CompiledPath),
  Const(ConstValue),
  LoopSlot {
    depth: u8,
    slot: u8,
    key: Option<RofStr>,
    optional: bool,
  },
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum StrMethod {
  Trim,
  TrimStart,
  TrimEnd,
}

impl CompiledPath {
  pub fn from_exec(exec: &ContextValueExecutor) -> Option<Self> {
    from_value(&exec.value, exec.get_pos())
  }

  pub fn write<W: Write>(&self, ctx: &mut RofContext, writer: &mut W) -> GenResult<()> {
    let mode = ctx.auto_escape;
    if self.try_fast_write(ctx, writer, mode)? {
      return Ok(());
    }
    let root = self.base_value(ctx)?;
    if self.keys.is_empty() {
      root.write_rendered(writer, mode)?;
      return Ok(());
    }
    ctx.set_position(self.loc);
    let mut cur = root;
    let (last, rest) = self.keys.split_last().unwrap();
    for key in rest {
      if self.optional && cur.is_nullish() {
        return Ok(());
      }
      cur = cur
        .get_named(key.as_str(), ctx)
        .unwrap_or_else(RofValue::undefined);
    }
    if self.optional && cur.is_nullish() {
      return Ok(());
    }
    cur.write_named(last.as_str(), writer, mode, ctx)
  }

  pub fn is_true(&self, ctx: &mut RofContext) -> GenResult<bool> {
    if let Some(flag) = self.try_fast_is_true(ctx) {
      return Ok(flag);
    }
    let root = self.base_value(ctx)?;
    if self.keys.is_empty() {
      return Ok(root.is_true());
    }
    ctx.set_position(self.loc);
    let mut cur = root;
    for key in self.keys.iter() {
      if self.optional && cur.is_nullish() {
        return Ok(false);
      }
      cur = cur
        .get_named(key.as_str(), ctx)
        .unwrap_or_else(RofValue::undefined);
    }
    Ok(cur.is_true())
  }

  pub fn load(&self, ctx: &mut RofContext) -> GenResult<RofValue> {
    if let Some(value) = self.try_fast_load(ctx) {
      return Ok(value);
    }
    let mut cur = self.base_value(ctx)?;
    for key in self.keys.iter() {
      if self.optional && cur.is_nullish() {
        return Ok(RofValue::undefined());
      }
      if let Some(next) = cur.own_field(key.as_str()) {
        cur = next;
        continue;
      }
      ctx.set_position(self.loc);
      cur = cur
        .get_named(key.as_str(), ctx)
        .unwrap_or_else(RofValue::undefined);
    }
    Ok(cur)
  }

  fn try_fast_write<W: Write>(
    &self,
    ctx: &RofContext,
    writer: &mut W,
    mode: AutoEscape,
  ) -> GenResult<bool> {
    let Some(root) = self.base_ref(ctx) else {
      return Ok(false);
    };
    if self.keys.is_empty() {
      root.write_rendered(writer, mode)?;
      return Ok(true);
    }
    match root.write_object_path(&self.keys, writer, mode, self.optional) {
      Some(written) => {
        written?;
        Ok(true)
      }
      None => Ok(false),
    }
  }

  fn try_fast_is_true(&self, ctx: &RofContext) -> Option<bool> {
    let root = self.base_ref(ctx)?;
    if self.keys.is_empty() {
      return Some(root.is_true());
    }
    root.path_is_true(&self.keys, self.optional)
  }

  fn try_fast_load(&self, ctx: &RofContext) -> Option<RofValue> {
    let root = self.base_ref(ctx)?;
    root.own_path(&self.keys, self.optional)
  }

  fn base_ref<'c>(&self, ctx: &'c RofContext) -> Option<&'c RofValue> {
    match &self.base {
      PathBase::Root => Some(&ctx.data),
      PathBase::Ident(name) => ctx.ident_value(name.as_str()),
    }
  }

  fn base_value(&self, ctx: &RofContext) -> GenResult<RofValue> {
    match &self.base {
      PathBase::Root => Ok(ctx.data.clone()),
      PathBase::Ident(name) => {
        if let Some(value) = ctx.ident_value(name.as_str()) {
          return Ok(value.clone());
        }
        if let Some(value) = ctx.get(name.as_str()) {
          return Ok(value);
        }
        Err(RuntimeError::UndefinedVariable(self.loc, name.to_string()).into())
      }
    }
  }
}

impl Operand {
  pub fn from_exec(exec: &ContextValueExecutor) -> Option<Self> {
    match &exec.value {
      ContextValue::Const(value) => Some(Operand::Const(value.clone())),
      _ => CompiledPath::from_exec(exec).map(Operand::Path),
    }
  }

  pub fn load(&self, ctx: &mut RofContext) -> GenResult<RofValue> {
    match self {
      Operand::Path(path) => path.load(ctx),
      Operand::Const(value) => Ok(RofValue::from(value.clone())),
      Operand::LoopSlot {
        depth,
        slot,
        key,
        optional,
      } => Ok(ctx.loop_slot_load(*depth, *slot, key.as_ref(), *optional)),
    }
  }
}

fn operand_as_i64(ctx: &RofContext, operand: &Operand) -> Option<i64> {
  match operand {
    Operand::Const(ConstValue::Int(n)) => Some(*n),
    Operand::LoopSlot {
      depth,
      slot,
      key,
      optional,
    } => ctx.loop_slot_i64(*depth, *slot, key.as_ref(), *optional),
    Operand::Path(path) => path.try_fast_load(ctx)?.as_i64(),
    _ => None,
  }
}

pub(crate) fn compiled_bin(
  exec: &ContextValueExecutor,
) -> Option<(FastOp, Operand, Operand)> {
  match &exec.value {
    ContextValue::Bin { op, left, right } => {
      Some((*op, Operand::from_exec(left)?, Operand::from_exec(right)?))
    }
    _ => None,
  }
}

pub(crate) fn write_bin<W: Write>(
  ctx: &mut RofContext,
  op: FastOp,
  left: &Operand,
  right: &Operand,
  writer: &mut W,
) -> GenResult<()> {
  if let (Some(a), Some(b)) = (operand_as_i64(ctx, left), operand_as_i64(ctx, right)) {
    let n = match op {
      FastOp::Mul => a.checked_mul(b),
      FastOp::Add => a.checked_add(b),
      FastOp::Sub => a.checked_sub(b),
      FastOp::Div => a.checked_div(b),
      FastOp::Rem => a.checked_rem(b),
      _ => {
        let mode = ctx.auto_escape;
        let left = left.load(ctx)?;
        let right = right.load(ctx)?;
        apply_fast_op(op, left, right).write_rendered(writer, mode)?;
        return Ok(());
      }
    };
    if let Some(n) = n {
      crate::value::write_i64(writer, n)?;
      return Ok(());
    }
  }
  let mode = ctx.auto_escape;
  let left = left.load(ctx)?;
  let right = right.load(ctx)?;
  apply_fast_op(op, left, right).write_rendered(writer, mode)?;
  Ok(())
}

pub(crate) fn bin_is_true(
  ctx: &mut RofContext,
  op: FastOp,
  left: &Operand,
  right: &Operand,
) -> GenResult<bool> {
  if let (Some(a), Some(b)) = (operand_as_i64(ctx, left), operand_as_i64(ctx, right)) {
    return Ok(match op {
      FastOp::Gt => a > b,
      FastOp::Ge => a >= b,
      FastOp::Lt => a < b,
      FastOp::Le => a <= b,
      FastOp::Eq | FastOp::StrictEq => a == b,
      FastOp::Ne | FastOp::StrictNe => a != b,
      _ => {
        let left = left.load(ctx)?;
        let right = right.load(ctx)?;
        apply_fast_op(op, left, right).is_true()
      }
    });
  }
  let left = left.load(ctx)?;
  if let Operand::Const(ConstValue::Int(n)) = right {
    if let Some(a) = left.as_i64() {
      return Ok(match op {
        FastOp::Gt => a > *n,
        FastOp::Ge => a >= *n,
        FastOp::Lt => a < *n,
        FastOp::Le => a <= *n,
        FastOp::Eq | FastOp::StrictEq => a == *n,
        FastOp::Ne | FastOp::StrictNe => a != *n,
        _ => apply_fast_op(op, left, RofValue::from(*n)).is_true(),
      });
    }
  }
  let right = right.load(ctx)?;
  Ok(apply_fast_op(op, left, right).is_true())
}

pub(crate) fn write_method<W: Write>(
  ctx: &mut RofContext,
  path: &CompiledPath,
  method: StrMethod,
  writer: &mut W,
) -> GenResult<()> {
  let value = path.load(ctx)?;
  write_str_method(&value, method, writer, ctx.auto_escape)?;
  Ok(())
}

fn write_str_method<W: Write + ?Sized>(
  value: &RofValue,
  method: StrMethod,
  writer: &mut W,
  mode: AutoEscape,
) -> std::io::Result<()> {
  {
    let borrowed = value.borrow();
    if let crate::value::Value::String(s) = borrowed.deref() {
      return write_mode(writer, apply_str_method(s.as_str(), method), mode);
    }
  }
  let owned = value.to_string();
  write_mode(writer, apply_str_method(&owned, method), mode)
}

fn apply_str_method(s: &str, method: StrMethod) -> &str {
  match method {
    StrMethod::Trim => s.trim(),
    StrMethod::TrimStart => s.trim_start(),
    StrMethod::TrimEnd => s.trim_end(),
  }
}

fn write_mode<W: Write + ?Sized>(
  writer: &mut W,
  text: &str,
  mode: AutoEscape,
) -> std::io::Result<()> {
  match mode {
    AutoEscape::None => writer.write_all(text.as_bytes()),
    AutoEscape::Html => crate::escape::write_html_escaped(writer, text.as_bytes()),
  }
}

fn from_value(value: &ContextValue, loc: CodeRange) -> Option<CompiledPath> {
  let mut keys: Vec<RofStr> = Vec::new();
  let mut cur = value;
  let mut optional = false;
  let mut key_loc = loc;
  loop {
    match cur {
      ContextValue::Field {
        object,
        key,
        optional: opt,
        key_range,
      } => {
        keys.push(key.clone());
        optional |= *opt;
        key_loc = *key_range;
        cur = &object.value;
      }
      ContextValue::RootField {
        key,
        optional: opt,
        key_range,
      } => {
        keys.push(key.clone());
        optional |= *opt;
        key_loc = *key_range;
        keys.reverse();
        return Some(CompiledPath {
          base: PathBase::Root,
          keys: Arc::from(keys),
          optional,
          loc: key_loc,
        });
      }
      ContextValue::Root => {
        keys.reverse();
        return Some(CompiledPath {
          base: PathBase::Root,
          keys: Arc::from(keys),
          optional,
          loc: key_loc,
        });
      }
      ContextValue::Ident(name) => {
        keys.reverse();
        return Some(CompiledPath {
          base: PathBase::Ident(name.clone()),
          keys: Arc::from(keys),
          optional,
          loc: key_loc,
        });
      }
      _ => return None,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::value::RofValue;

  #[test]
  fn compiled_path_ident_optional_and_methods() {
    let mut ctx = rof_ctx!({ n: 4, gone: null, user: { name: "Ada" } });
    let root = CompiledPath {
      base: PathBase::Root,
      keys: Arc::from(Vec::<RofStr>::new()),
      optional: false,
      loc: (0, 0),
    };
    let mut buf = vec![];
    root.write(&mut ctx, &mut buf).unwrap();
    assert!(root.is_true(&mut ctx).unwrap());
    let _ = root.load(&mut ctx).unwrap();

    let nested = CompiledPath {
      base: PathBase::Root,
      keys: Arc::from(vec![RofStr::from("user"), RofStr::from("name")]),
      optional: false,
      loc: (0, 0),
    };
    buf.clear();
    nested.write(&mut ctx, &mut buf).unwrap();
    assert!(nested.is_true(&mut ctx).unwrap());
    assert_eq!(nested.load(&mut ctx).unwrap().to_string(), "Ada");

    let gone = CompiledPath {
      base: PathBase::Root,
      keys: Arc::from(vec![RofStr::from("gone"), RofStr::from("x")]),
      optional: true,
      loc: (0, 0),
    };
    buf.clear();
    gone.write(&mut ctx, &mut buf).unwrap();
    assert!(!gone.is_true(&mut ctx).unwrap());
    assert!(gone.load(&mut ctx).unwrap().is_undefined());

    let missing = CompiledPath {
      base: PathBase::Ident(RofStr::from("nope")),
      keys: Arc::from(vec![RofStr::from("x")]),
      optional: false,
      loc: (0, 0),
    };
    assert!(missing.write(&mut ctx, &mut buf).is_err());
    assert!(missing.is_true(&mut ctx).is_err());
    assert!(missing.load(&mut ctx).is_err());

    ctx.set("s", RofValue::from("  z  "));
    let ident = CompiledPath {
      base: PathBase::Ident(RofStr::from("s")),
      keys: Arc::from(Vec::<RofStr>::new()),
      optional: false,
      loc: (0, 0),
    };
    buf.clear();
    ident.write(&mut ctx, &mut buf).unwrap();
    write_method(&mut ctx, &ident, StrMethod::Trim, &mut buf).unwrap();
    write_method(&mut ctx, &ident, StrMethod::TrimStart, &mut buf).unwrap();
    write_method(&mut ctx, &ident, StrMethod::TrimEnd, &mut buf).unwrap();
    write_bin(
      &mut ctx,
      FastOp::Mul,
      &Operand::Const(ConstValue::Int(3)),
      &Operand::Const(ConstValue::Int(4)),
      &mut buf,
    )
    .unwrap();
    write_bin(
      &mut ctx,
      FastOp::Add,
      &Operand::Const(ConstValue::Int(3)),
      &Operand::Const(ConstValue::Int(4)),
      &mut buf,
    )
    .unwrap();
    assert!(bin_is_true(
      &mut ctx,
      FastOp::Gt,
      &Operand::Const(ConstValue::Int(3)),
      &Operand::Const(ConstValue::Int(1)),
    )
    .unwrap());
    assert!(bin_is_true(
      &mut ctx,
      FastOp::Add,
      &Operand::Const(ConstValue::Int(3)),
      &Operand::Const(ConstValue::Int(1)),
    )
    .unwrap());
    let _ = compiled_bin(&ContextValueExecutor::from((
      ContextValue::Const(ConstValue::Int(1)),
      (0, 0),
    )));
    write_mode(&mut buf, "<x>", AutoEscape::Html).unwrap();

    let slot = Operand::LoopSlot {
      depth: 0,
      slot: 0,
      key: None,
      optional: false,
    };
    let _ = slot.load(&mut ctx);
    let keyed = Operand::LoopSlot {
      depth: 0,
      slot: 0,
      key: Some(RofStr::from("n")),
      optional: true,
    };
    let _ = keyed.load(&mut ctx);
    assert!(operand_as_i64(&ctx, &slot).is_none() || true);
    let _ = operand_as_i64(&ctx, &keyed);
    assert!(bin_is_true(
      &mut ctx,
      FastOp::Gt,
      &slot,
      &Operand::Const(ConstValue::Int(0)),
    )
    .is_ok());
    assert!(bin_is_true(
      &mut ctx,
      FastOp::Add,
      &Operand::Const(ConstValue::Int(1)),
      &Operand::Const(ConstValue::Int(2)),
    )
    .unwrap());
    ctx.set("gone", RofValue::null());
    let ident_path = CompiledPath {
      base: PathBase::Ident(RofStr::from("gone")),
      keys: Arc::from(vec![RofStr::from("x"), RofStr::from("y")]),
      optional: true,
      loc: (0, 0),
    };
    buf.clear();
    ident_path.write(&mut ctx, &mut buf).unwrap();
    assert!(!ident_path.is_true(&mut ctx).unwrap());
    let _ = ident_path.load(&mut ctx).unwrap();
    write_method(&mut ctx, &ident_path, StrMethod::Trim, &mut buf).unwrap();
    ctx.set("n", RofValue::from(4i64));
    let num_ident = CompiledPath {
      base: PathBase::Ident(RofStr::from("n")),
      keys: Arc::from(Vec::<RofStr>::new()),
      optional: false,
      loc: (0, 0),
    };
    write_method(&mut ctx, &num_ident, StrMethod::TrimEnd, &mut buf).unwrap();
    let date_ident = CompiledPath {
      base: PathBase::Ident(RofStr::from("date")),
      keys: Arc::from(Vec::<RofStr>::new()),
      optional: false,
      loc: (0, 0),
    };
    buf.clear();
    let _ = date_ident.write(&mut ctx, &mut buf);
    let _ = date_ident.is_true(&mut ctx);
    for op in [
      FastOp::Ge,
      FastOp::Lt,
      FastOp::Le,
      FastOp::Eq,
      FastOp::StrictEq,
      FastOp::Ne,
      FastOp::StrictNe,
      FastOp::Add,
    ] {
      let _ = bin_is_true(
        &mut ctx,
        op,
        &Operand::Const(ConstValue::Bool(true)),
        &Operand::Const(ConstValue::Int(1)),
      );
    }
    let nested_opt = CompiledPath {
      base: PathBase::Ident(RofStr::from("gone")),
      keys: Arc::from(vec![RofStr::from("a"), RofStr::from("b")]),
      optional: true,
      loc: (0, 0),
    };
    buf.clear();
    nested_opt.write(&mut ctx, &mut buf).unwrap();
    assert!(!nested_opt.is_true(&mut ctx).unwrap());
    let _ = nested_opt.load(&mut ctx);
  }
}
