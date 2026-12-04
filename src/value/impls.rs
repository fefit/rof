use core::f64;
use std::{
  any::Any,
  fmt::{Debug, Display},
  ops::{Add, BitAnd, BitOr, BitXor, Deref, Div, Mul, Neg, Not, Rem, Shl, Shr, Sub},
  rc::Rc,
};

use dyn_clone::{clone_trait_object, DynClone};
use serde::Serialize;

use crate::{context::RofContext, utils::str_to_number_value};

use super::{RofValue, Value};

impl Display for RofValue {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "{}", self.borrow().deref())
  }
}

impl<T: Into<Value>> From<T> for RofValue {
  fn from(value: T) -> Self {
    RofValue::from_value(value.into())
  }
}

pub trait RofDynValue: ToString + ToNumber + Iterable + TypeOf + Debug + DynClone {
  fn as_any(&self) -> &dyn Any;
  fn get(&self, key: &RofValue, ctx: &mut RofContext) -> Option<RofValue>;
}

clone_trait_object!(RofDynValue);

impl From<Box<dyn RofDynValue>> for RofValue {
  fn from(dyn_value: Box<dyn RofDynValue>) -> Self {
    RofValue::from(Value::Extend(dyn_value))
  }
}

impl Serialize for RofValue {
  fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
  where
    S: serde::Serializer,
  {
    self.borrow().deref().serialize(serializer)
  }
}

pub trait Iterable {
  fn is_iterable(&self) -> bool {
    false
  }
  fn as_iterator(&self) -> Option<Box<dyn Iterator<Item = RofValue>>> {
    None
  }
}

impl Iterable for RofValue {
  fn is_iterable(&self) -> bool {
    match self.borrow().deref() {
      Value::Array(_) | Value::Object(_) | Value::String(_) => true,
      Value::Extend(ext_value) => ext_value.is_iterable(),
      _ => false,
    }
  }
}

pub trait TypeOf {
  fn type_of(&self) -> &'static str;
}

impl TypeOf for RofValue {
  fn type_of(&self) -> &'static str {
    match self.borrow().deref() {
      Value::String(_) => "string",
      Value::Int(_) => "number",
      Value::Float(_) => "number",
      Value::Array(_) => "array",
      Value::Object(_) => "object",
      Value::Bool(_) => "boolean",
      Value::Null => "null",
      Value::Undefined => "undefined",
      Value::Function(_) => "function",
      Value::Date(_) => "date",
      Value::Extend(ext) => ext.type_of(),
      Value::Keyword(_) => "keyword",
    }
  }
}

pub trait ToPrimitive {
  fn to_primitive(&self) -> RofValue;
}

impl ToPrimitive for RofValue {
  fn to_primitive(&self) -> RofValue {
    match self.borrow().deref() {
      Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => self.clone(),
      Value::Null => 0.into(),
      Value::Undefined => f64::NAN.into(),
      Value::Object(_)
      | Value::Array(_)
      | Value::Function(_)
      | Value::Extend(_)
      | Value::Date(_) => self.to_string().into(),
      Value::Keyword(_) => panic!("unexpected keyword token"),
    }
  }
}

// to number
pub trait ToNumber {
  fn to_number(&self) -> RofValue;
}

impl ToNumber for RofValue {
  fn to_number(&self) -> RofValue {
    match self.borrow().deref() {
      Value::Int(_) | Value::Float(_) => self.clone(),
      Value::Undefined => f64::NAN.into(),
      Value::Null => 0.into(),
      Value::Bool(bl) => (if *bl { 1 } else { 0 }).into(),
      Value::String(cur_str) => str_to_number_value(cur_str),
      Value::Keyword(kw) => panic!("unexpected keyword token:{:?}", kw),
      Value::Date(date) => date.timestamp_millis().into(),
      Value::Extend(ext_value) => ext_value.to_number(),
      _ => str_to_number_value(&self.to_string()),
    }
  }
}
// equal
impl PartialEq for RofValue {
  fn eq(&self, other: &Self) -> bool {
    match (self.borrow().deref(), other.borrow().deref()) {
      (Value::Bool(a), Value::Bool(b)) => a == b,
      (Value::Int(a), Value::Int(b)) => a == b,
      (Value::Int(a), Value::Float(b)) => (*a as f64) == *b,
      (Value::Float(a), Value::Int(b)) => *a == (*b as f64),
      (Value::Float(a), Value::Float(b)) => a == b,
      (Value::String(a), Value::String(b)) => a == b,
      (Value::Null | Value::Undefined, b) => matches!(b, Value::Null | Value::Undefined),
      (a, Value::Null | Value::Undefined) => matches!(a, Value::Null | Value::Undefined),
      (Value::Object(a), Value::Object(b)) => std::ptr::eq(a, b),
      (Value::Array(a), Value::Array(b)) => Rc::ptr_eq(a, b),
      (Value::Extend(a), Value::Extend(b)) => std::ptr::eq(a, b),
      (Value::Bool(a), _) => RofValue::from(if *a { 1 } else { 0 }).eq(other),
      (_, Value::Bool(b)) => self.eq(&RofValue::from(if *b { 1 } else { 0 })),
      (Value::String(a), Value::Int(_) | Value::Float(_)) => {
        if let Ok(a) = a.parse::<f64>() {
          let b = other.as_f64().unwrap();
          a == b
        } else {
          false
        }
      }
      (Value::Int(_) | Value::Float(_), Value::String(b)) => {
        if let Ok(b) = b.parse::<f64>() {
          let a = self.as_f64().unwrap();
          a == b
        } else {
          false
        }
      }
      (_, _) => {
        if self.is_primitive() {
          self.eq(&RofValue::from(other.to_string()))
        } else {
          RofValue::from(self.to_string()).eq(other)
        }
      }
    }
  }
}

pub trait StrictEq {
  fn strict_eq(&self, other: &Self) -> bool;
}

impl StrictEq for RofValue {
  fn strict_eq(&self, other: &Self) -> bool {
    match (self.borrow().deref(), other.borrow().deref()) {
      (Value::Bool(a), Value::Bool(b)) => a == b,
      (Value::Int(a), Value::Int(b)) => a == b,
      (Value::Float(a), Value::Float(b)) => a == b,
      (Value::Int(a), Value::Float(b)) => (*a as f64) == *b,
      (Value::Float(a), Value::Int(b)) => *a == (*b as f64),
      (Value::String(a), Value::String(b)) => a == b,
      (Value::Null, Value::Null) => true,
      (Value::Undefined, Value::Undefined) => true,
      (Value::Object(a), Value::Object(b)) => std::ptr::eq(a, b),
      (Value::Array(a), Value::Array(b)) => Rc::ptr_eq(a, b),
      (Value::Function(a), Value::Function(b)) => std::ptr::eq(a, b),
      (Value::Extend(a), Value::Extend(b)) => std::ptr::eq(a, b),
      _ => false,
    }
  }
}

pub trait StrictNotEq {
  fn strict_not_eq(&self, other: &Self) -> bool;
}

impl StrictNotEq for RofValue {
  fn strict_not_eq(&self, other: &Self) -> bool {
    !self.strict_eq(other)
  }
}

// order
impl PartialOrd for RofValue {
  fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
    let left_value = self.to_primitive();
    let right_value = other.to_primitive();
    return match (left_value.borrow().deref(), right_value.borrow().deref()) {
      (Value::String(a), Value::String(b)) => a.partial_cmp(b),
      _ => {
        let left_value = left_value.to_number();
        let right_value = right_value.to_number();
        return match (left_value.borrow().deref(), right_value.borrow().deref()) {
          (Value::Int(a), Value::Int(b)) => a.partial_cmp(b),
          (Value::Int(a), Value::Float(b)) => (*a as f64).partial_cmp(b),
          (Value::Float(a), Value::Int(b)) => a.partial_cmp(&(*b as f64)),
          (Value::Float(a), Value::Float(b)) => a.partial_cmp(b),
          _ => unreachable!(""),
        };
      }
    };
  }
}

// unary -
impl Neg for RofValue {
  type Output = Self;
  fn neg(self) -> Self::Output {
    match self.to_number().borrow().deref() {
      Value::Int(a) => (-a).into(),
      Value::Float(a) => (-a).into(),
      _ => unreachable!(),
    }
  }
}

// unary +
pub trait UnaryPlus {
  type Output;
  fn unary_plus(self) -> Self::Output;
}

impl UnaryPlus for RofValue {
  type Output = Self;
  fn unary_plus(self) -> Self::Output {
    match self.to_number().borrow().deref() {
      Value::Int(a) => (*a).into(),
      Value::Float(a) => (*a).into(),
      _ => unreachable!(),
    }
  }
}

// unary not !
impl Not for RofValue {
  type Output = Self;
  fn not(self) -> Self::Output {
    RofValue::from(self.is_false())
  }
}

// add +
impl Add for RofValue {
  type Output = Self;
  fn add(self, rhs: Self) -> Self::Output {
    match (self.borrow().deref(), rhs.borrow().deref()) {
      (Value::String(a), Value::String(b)) => a.concat(b).into(),
      (Value::String(a), _) => a.concat(&rhs.to_string()).into(),
      (_, Value::String(b)) => crate::value::RofStr::from(self.to_string()).concat(b).into(),
      (_, _) => {
        let left_value = self.to_primitive();
        let right_value = rhs.to_primitive();
        return match (left_value.borrow().deref(), right_value.borrow().deref()) {
          (Value::Int(a), Value::Int(b)) => (a + b).into(),
          (Value::Int(a), Value::Float(b)) => (*a as f64 + b).into(),
          (Value::Float(a), Value::Int(b)) => (a + *b as f64).into(),
          (Value::Float(a), Value::Float(b)) => (a + b).into(),
          (_, _) => {
            let mut cur_str = left_value.to_string();
            cur_str.push_str(&right_value.to_string());
            crate::value::RofStr::from(cur_str).into()
          }
        };
      }
    }
  }
}

// sub -
impl Sub for RofValue {
  type Output = Self;
  fn sub(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => (a - b).into(),
      (Value::Int(a), Value::Float(b)) => (*a as f64 - b).into(),
      (Value::Float(a), Value::Int(b)) => (a - *b as f64).into(),
      (Value::Float(a), Value::Float(b)) => (a - b).into(),
      (_, _) => unreachable!(),
    }
  }
}

// mul *
impl Mul for RofValue {
  type Output = Self;
  fn mul(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => (a * b).into(),
      (Value::Int(a), Value::Float(b)) => (*a as f64 * b).into(),
      (Value::Float(a), Value::Int(b)) => (a * (*b as f64)).into(),
      (Value::Float(a), Value::Float(b)) => (a * b).into(),
      (_, _) => unreachable!(),
    }
  }
}

// div /
impl Div for RofValue {
  type Output = Self;
  fn div(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => ((*a as f64) / (*b as f64)).into(),
      (Value::Int(a), Value::Float(b)) => ((*a as f64) / b).into(),
      (Value::Float(a), Value::Int(b)) => (a / (*b as f64)).into(),
      (Value::Float(a), Value::Float(b)) => (a / b).into(),
      (_, _) => unreachable!(),
    }
  }
}

// rem %
impl Rem for RofValue {
  type Output = Self;
  fn rem(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => (a % b).into(),
      (Value::Int(a), Value::Float(b)) => ((*a as f64) % b).into(),
      (Value::Float(a), Value::Int(b)) => (a % (*b as f64)).into(),
      (Value::Float(a), Value::Float(b)) => (a % b).into(),
      (_, _) => unreachable!(),
    }
  }
}

// pow
pub trait Pow {
  type Output;
  fn pow(self, rhs: Self) -> Self::Output;
}

impl Pow for RofValue {
  type Output = Self;
  fn pow(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => {
        if *b < 0 {
          f64::powi(*a as f64, *b as i32).into()
        } else {
          i64::pow(*a, *b as u32).into()
        }
      }
      (Value::Int(a), Value::Float(b)) => f64::powf(*a as f64, *b).into(),
      (Value::Float(a), Value::Int(b)) => f64::powi(*a, *b as i32).into(),
      (Value::Float(a), Value::Float(b)) => f64::powf(*a, *b).into(),
      (_, _) => unreachable!(),
    }
  }
}

// bitand
impl BitAnd for RofValue {
  type Output = Self;
  fn bitand(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => ((*a) & (*b)).into(),
      (Value::Int(a), Value::Float(b)) => ((*a) & (*b as i64)).into(),
      (Value::Float(a), Value::Int(b)) => ((*a as i64) & (*b)).into(),
      (Value::Float(a), Value::Float(b)) => ((*a as i64) & (*b as i64)).into(),
      (_, _) => unreachable!(),
    }
  }
}

// bitor
impl BitOr for RofValue {
  type Output = Self;
  fn bitor(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => ((*a) | (*b)).into(),
      (Value::Int(a), Value::Float(b)) => ((*a) | (*b as i64)).into(),
      (Value::Float(a), Value::Int(b)) => ((*a as i64) | (*b)).into(),
      (Value::Float(a), Value::Float(b)) => ((*a as i64) | (*b as i64)).into(),
      (_, _) => unreachable!(),
    }
  }
}

// bitor
impl BitXor for RofValue {
  type Output = Self;
  fn bitxor(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => ((*a) ^ (*b)).into(),
      (Value::Int(a), Value::Float(b)) => ((*a) ^ (*b as i64)).into(),
      (Value::Float(a), Value::Int(b)) => ((*a as i64) ^ (*b)).into(),
      (Value::Float(a), Value::Float(b)) => ((*a as i64) ^ (*b as i64)).into(),
      (_, _) => unreachable!(),
    }
  }
}

// bitwise not
pub trait BitNot {
  type Output;
  fn bitnot(&self) -> Self::Output;
}

impl BitNot for RofValue {
  type Output = Self;
  fn bitnot(&self) -> Self::Output {
    match self.borrow().deref() {
      Value::Int(a) => (!*a).into(),
      Value::Float(a) => (!(*a as i64)).into(),
      _ => self.to_number().bitnot(),
    }
  }
}

// bit shift left
impl Shl for RofValue {
  type Output = Self;
  fn shl(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => ((*a) << (*b)).into(),
      (Value::Int(a), Value::Float(b)) => ((*a) << (*b as i64)).into(),
      (Value::Float(a), Value::Int(b)) => ((*a as i64) << (*b)).into(),
      (Value::Float(a), Value::Float(b)) => ((*a as i64) << (*b as i64)).into(),
      (_, _) => unreachable!(),
    }
  }
}

// bit shift right
impl Shr for RofValue {
  type Output = Self;
  fn shr(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => ((*a) >> (*b)).into(),
      (Value::Int(a), Value::Float(b)) => ((*a) >> (*b as i64)).into(),
      (Value::Float(a), Value::Int(b)) => ((*a as i64) >> (*b)).into(),
      (Value::Float(a), Value::Float(b)) => ((*a as i64) >> (*b as i64)).into(),
      (_, _) => unreachable!(),
    }
  }
}

// unsign shift right
pub trait Ushr {
  type Output;
  fn ushr(self, rhs: Self) -> Self::Output;
}

#[inline]
fn neg_i64_to_u64(num: i64) -> u64 {
  let bytes = num.to_ne_bytes();
  u64::from_be_bytes(bytes)
}

impl Ushr for RofValue {
  type Output = Self;
  fn ushr(self, rhs: Self) -> Self::Output {
    match (
      self.to_number().borrow().deref(),
      rhs.to_number().borrow().deref(),
    ) {
      (Value::Int(a), Value::Int(b)) => (neg_i64_to_u64(*a) >> (*b)).into(),
      (Value::Int(a), Value::Float(b)) => (neg_i64_to_u64(*a) >> (*b as i64)).into(),
      (Value::Float(a), Value::Int(b)) => (neg_i64_to_u64(*a as i64) >> (*b)).into(),
      (Value::Float(a), Value::Float(b)) => (neg_i64_to_u64(*a as i64) >> (*b as i64)).into(),
      (_, _) => unreachable!(),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::expr::typed::KeywordType;
  use crate::value::{extend::RegExp, RofValue, Value};
  use std::convert::TryFrom;

  #[test]
  fn typeof_keyword_and_mixed_arith() {
    let kw = RofValue::from_value(Value::Keyword(KeywordType::If));
    assert_eq!(kw.type_of(), "keyword");
    let a = RofValue::from(2i64);
    let b = RofValue::from(1.5f64);
    let _ = a.clone() + b.clone();
    let _ = b.clone() + a.clone();
    let _ = a.clone() - b.clone();
    let _ = b.clone() - a.clone();
    let _ = a.clone() * b.clone();
    let _ = b.clone() * a.clone();
    let _ = a.clone() / b.clone();
    let _ = b.clone() / a.clone();
    let _ = a.clone() % b.clone();
    let _ = b.clone() % a.clone();
    let _ = a.clone().pow(b.clone());
    let _ = b.clone().pow(a.clone());
    let _ = a.clone() & b.clone();
    let _ = b.clone() & a.clone();
    let _ = a.clone() | b.clone();
    let _ = b.clone() | a.clone();
    let _ = a.clone() ^ b.clone();
    let _ = b.clone() ^ a.clone();
    let _ = a.clone() << b.clone();
    let _ = b.clone() << a.clone();
    let _ = a.clone() >> b.clone();
    let _ = b.clone() >> a.clone();
    let _ = a.clone().ushr(b.clone());
    let _ = b.clone().ushr(a.clone());
    let _ = b.bitnot();
    let _ = RofValue::from("1").bitnot();
    let _ = RofValue::from(2i64).pow(RofValue::from(-1i64));
    let re = RofValue::from(RegExp::try_from("a+").unwrap());
    let _ = re.is_iterable();
    let _ = re.type_of();
    let _ = re.to_number();
  }
}
