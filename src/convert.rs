use std::{collections::BTreeMap, ops::Deref, sync::Arc};

use crate::{
  context::RofContext,
  error::{arg_expects, arg_expects_got, RuntimeError},
  types::GenResult,
  value::{impls::TypeOf, RofStr, RofValue, Value},
};

/// Convert a template argument into a native Rust type.
///
/// Implemented for [`RofValue`], [`String`], [`bool`], `i64` / `f64` / `usize`,
/// [`Option<T>`], [`Vec<T>`], [`BTreeMap<String, T>`], `()`, [`Result`], and
/// structs that derive [`crate::RofType`].
///
/// ```
/// use rof::{rof_ctx, FromRofArg, IntoRofRet};
///
/// #[derive(rof::RofType, Debug, PartialEq)]
/// struct Point {
///   x: i64,
///   y: i64,
/// }
///
/// fn main() -> anyhow::Result<()> {
///   let mut ctx = rof_ctx!();
///   let value = Point { x: 3, y: 7 }.into_rof_ret(&mut ctx)?;
///   let back = Point::from_rof_arg(Some(&value), &ctx)?;
///   assert_eq!(back, Point { x: 3, y: 7 });
///   Ok(())
/// }
/// ```
pub trait FromRofArg: Sized {
  fn from_rof_arg(arg: Option<&RofValue>, ctx: &RofContext) -> GenResult<Self>;
}

/// Convert a native Rust value into a template return value.
///
/// Pair of [`FromRofArg`]. `#[rof::function]` / `#[rof::method]` use this for
/// the return type.
pub trait IntoRofRet {
  fn into_rof_ret(self, ctx: &mut RofContext) -> GenResult<RofValue>;
}

fn missing_arg(ctx: &RofContext) -> RuntimeError {
  RuntimeError::InvalidArgument(*ctx.get_position(), arg_expects("argument", "a value"))
}

fn invalid_arg(ctx: &RofContext, expected: &str, got: &RofValue) -> RuntimeError {
  RuntimeError::InvalidArgument(
    *ctx.get_position(),
    arg_expects_got("argument", expected, got.type_of()),
  )
}

impl FromRofArg for RofValue {
  fn from_rof_arg(arg: Option<&RofValue>, ctx: &RofContext) -> GenResult<Self> {
    match arg {
      Some(value) => Ok(value.clone()),
      None => Err(missing_arg(ctx).into()),
    }
  }
}

impl FromRofArg for String {
  fn from_rof_arg(arg: Option<&RofValue>, ctx: &RofContext) -> GenResult<Self> {
    let value = RofValue::from_rof_arg(arg, ctx)?;
    Ok(value.to_string())
  }
}

impl FromRofArg for RofStr {
  fn from_rof_arg(arg: Option<&RofValue>, ctx: &RofContext) -> GenResult<Self> {
    let value = RofValue::from_rof_arg(arg, ctx)?;
    Ok(value.to_key())
  }
}

impl FromRofArg for Arc<str> {
  fn from_rof_arg(arg: Option<&RofValue>, ctx: &RofContext) -> GenResult<Self> {
    Ok(Arc::from(RofStr::from_rof_arg(arg, ctx)?))
  }
}

impl FromRofArg for bool {
  fn from_rof_arg(arg: Option<&RofValue>, ctx: &RofContext) -> GenResult<Self> {
    let value = RofValue::from_rof_arg(arg, ctx)?;
    Ok(value.is_true())
  }
}

impl FromRofArg for i64 {
  fn from_rof_arg(arg: Option<&RofValue>, ctx: &RofContext) -> GenResult<Self> {
    let value = RofValue::from_rof_arg(arg, ctx)?;
    match value.as_f64() {
      Some(num) => Ok(num as i64),
      None => Err(invalid_arg(ctx, "number", &value).into()),
    }
  }
}

impl FromRofArg for f64 {
  fn from_rof_arg(arg: Option<&RofValue>, ctx: &RofContext) -> GenResult<Self> {
    let value = RofValue::from_rof_arg(arg, ctx)?;
    match value.as_f64() {
      Some(num) => Ok(num),
      None => Err(invalid_arg(ctx, "number", &value).into()),
    }
  }
}

impl FromRofArg for usize {
  fn from_rof_arg(arg: Option<&RofValue>, ctx: &RofContext) -> GenResult<Self> {
    Ok(i64::from_rof_arg(arg, ctx)? as usize)
  }
}

impl<T: FromRofArg> FromRofArg for Option<T> {
  fn from_rof_arg(arg: Option<&RofValue>, ctx: &RofContext) -> GenResult<Self> {
    match arg {
      None => Ok(None),
      Some(value) if value.is_nullish() => Ok(None),
      Some(_) => T::from_rof_arg(arg, ctx).map(Some),
    }
  }
}

impl<T: FromRofArg> FromRofArg for Vec<T> {
  fn from_rof_arg(arg: Option<&RofValue>, ctx: &RofContext) -> GenResult<Self> {
    let value = RofValue::from_rof_arg(arg, ctx)?;
    let items = {
      let borrowed = value.borrow();
      if let Value::Array(items) = borrowed.deref() {
        items.as_ref().clone()
      } else {
        return Err(invalid_arg(ctx, "array", &value).into());
      }
    };
    let mut result = Vec::with_capacity(items.len());
    for item in items {
      result.push(T::from_rof_arg(Some(&item), ctx)?);
    }
    Ok(result)
  }
}

impl IntoRofRet for RofValue {
  fn into_rof_ret(self, _: &mut RofContext) -> GenResult<RofValue> {
    Ok(self)
  }
}

impl IntoRofRet for () {
  fn into_rof_ret(self, _: &mut RofContext) -> GenResult<RofValue> {
    Ok(RofValue::undefined())
  }
}

impl IntoRofRet for String {
  fn into_rof_ret(self, _: &mut RofContext) -> GenResult<RofValue> {
    Ok(RofValue::from(self))
  }
}

impl IntoRofRet for &str {
  fn into_rof_ret(self, _: &mut RofContext) -> GenResult<RofValue> {
    Ok(RofValue::from(self))
  }
}

impl IntoRofRet for RofStr {
  fn into_rof_ret(self, _: &mut RofContext) -> GenResult<RofValue> {
    Ok(RofValue::from(self))
  }
}

impl IntoRofRet for Arc<str> {
  fn into_rof_ret(self, _: &mut RofContext) -> GenResult<RofValue> {
    Ok(RofValue::from(self))
  }
}

impl IntoRofRet for bool {
  fn into_rof_ret(self, _: &mut RofContext) -> GenResult<RofValue> {
    Ok(RofValue::from(self))
  }
}

impl IntoRofRet for i64 {
  fn into_rof_ret(self, _: &mut RofContext) -> GenResult<RofValue> {
    Ok(RofValue::from(self))
  }
}

impl IntoRofRet for f64 {
  fn into_rof_ret(self, _: &mut RofContext) -> GenResult<RofValue> {
    Ok(RofValue::from(self))
  }
}

impl IntoRofRet for usize {
  fn into_rof_ret(self, _: &mut RofContext) -> GenResult<RofValue> {
    Ok(RofValue::from(self as i64))
  }
}

impl IntoRofRet for i32 {
  fn into_rof_ret(self, _: &mut RofContext) -> GenResult<RofValue> {
    Ok(RofValue::from(self))
  }
}

impl<T: IntoRofRet> IntoRofRet for Option<T> {
  fn into_rof_ret(self, ctx: &mut RofContext) -> GenResult<RofValue> {
    match self {
      Some(value) => value.into_rof_ret(ctx),
      None => Ok(RofValue::undefined()),
    }
  }
}

impl<T: IntoRofRet> IntoRofRet for Vec<T> {
  fn into_rof_ret(self, ctx: &mut RofContext) -> GenResult<RofValue> {
    let mut items = Vec::with_capacity(self.len());
    for item in self {
      items.push(item.into_rof_ret(ctx)?);
    }
    Ok(RofValue::from(items))
  }
}

impl<T: IntoRofRet> IntoRofRet for BTreeMap<String, T> {
  fn into_rof_ret(self, ctx: &mut RofContext) -> GenResult<RofValue> {
    let mut object = crate::value::RofObject::with_capacity(self.len());
    for (key, value) in self {
      object.insert(RofStr::from(key), value.into_rof_ret(ctx)?);
    }
    Ok(RofValue::from(object))
  }
}

impl<T: IntoRofRet> IntoRofRet for GenResult<T> {
  fn into_rof_ret(self, ctx: &mut RofContext) -> GenResult<RofValue> {
    self?.into_rof_ret(ctx)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn missing_and_invalid_args() {
    let ctx = RofContext::new();
    let _ = format!("{}", missing_arg(&ctx));
    let _ = format!("{}", invalid_arg(&ctx, "number", &RofValue::from("x")));
    assert!(i64::from_rof_arg(Some(&RofValue::from("x")), &ctx).is_err());
    let mut ctx = RofContext::new();
    let v = RofValue::from(3i64);
    assert_eq!(v.clone().into_rof_ret(&mut ctx).unwrap().to_string(), "3");
    let _ = format!("{:?}", crate::func::registry::FuncRegistry::default());
  }
}
