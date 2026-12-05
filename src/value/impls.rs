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
      Value::Keyword(_) => f64::NAN.into(),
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
      Value::Keyword(_) => f64::NAN.into(),
      Value::Date(date) => date.timestamp_millis().into(),
      Value::Extend(ext_value) => ext_value.to_number(),
      _ => str_to_number_value(&self.to_string()),
    }
  }
}

#[inline]
fn num_is_float(v: &RofValue) -> bool {
  matches!(v.borrow().deref(), Value::Float(_))
}

#[inline]
fn num_f64(v: &RofValue) -> f64 {
  v.as_f64().unwrap()
}

fn numbered_pair(a: &RofValue, b: &RofValue) -> (RofValue, RofValue) {
  (a.to_number(), b.to_number())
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
        return num_f64(&left_value).partial_cmp(&num_f64(&right_value));
      }
    };
  }
}

// unary -
impl Neg for RofValue {
  type Output = Self;
  fn neg(self) -> Self::Output {
    let n = self.to_number();
    if num_is_float(&n) {
      (-num_f64(&n)).into()
    } else {
      (-(num_f64(&n) as i64)).into()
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
    let n = self.to_number();
    if num_is_float(&n) {
      num_f64(&n).into()
    } else {
      (num_f64(&n) as i64).into()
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
    let (left, right) = numbered_pair(&self, &rhs);
    let a = num_f64(&left);
    let b = num_f64(&right);
    if num_is_float(&left) || num_is_float(&right) {
      (a - b).into()
    } else {
      ((a as i64) - (b as i64)).into()
    }
  }
}

// mul *
impl Mul for RofValue {
  type Output = Self;
  fn mul(self, rhs: Self) -> Self::Output {
    let (left, right) = numbered_pair(&self, &rhs);
    let a = num_f64(&left);
    let b = num_f64(&right);
    if num_is_float(&left) || num_is_float(&right) {
      (a * b).into()
    } else {
      ((a as i64) * (b as i64)).into()
    }
  }
}

// div /
impl Div for RofValue {
  type Output = Self;
  fn div(self, rhs: Self) -> Self::Output {
    let (left, right) = numbered_pair(&self, &rhs);
    (num_f64(&left) / num_f64(&right)).into()
  }
}

// rem %
impl Rem for RofValue {
  type Output = Self;
  fn rem(self, rhs: Self) -> Self::Output {
    let (left, right) = numbered_pair(&self, &rhs);
    let a = num_f64(&left);
    let b = num_f64(&right);
    if num_is_float(&left) || num_is_float(&right) {
      (a % b).into()
    } else {
      ((a as i64) % (b as i64)).into()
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
    let (left, right) = numbered_pair(&self, &rhs);
    let a = num_f64(&left);
    let b = num_f64(&right);
    if num_is_float(&left) || num_is_float(&right) {
      if num_is_float(&right) {
        f64::powf(a, b).into()
      } else {
        f64::powi(a, b as i32).into()
      }
    } else if (b as i64) < 0 {
      f64::powi(a, b as i32).into()
    } else {
      i64::pow(a as i64, b as u32).into()
    }
  }
}

// bitand
impl BitAnd for RofValue {
  type Output = Self;
  fn bitand(self, rhs: Self) -> Self::Output {
    let (left, right) = numbered_pair(&self, &rhs);
    ((num_f64(&left) as i64) & (num_f64(&right) as i64)).into()
  }
}

// bitor
impl BitOr for RofValue {
  type Output = Self;
  fn bitor(self, rhs: Self) -> Self::Output {
    let (left, right) = numbered_pair(&self, &rhs);
    ((num_f64(&left) as i64) | (num_f64(&right) as i64)).into()
  }
}

// bitor
impl BitXor for RofValue {
  type Output = Self;
  fn bitxor(self, rhs: Self) -> Self::Output {
    let (left, right) = numbered_pair(&self, &rhs);
    ((num_f64(&left) as i64) ^ (num_f64(&right) as i64)).into()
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
    let (left, right) = numbered_pair(&self, &rhs);
    ((num_f64(&left) as i64) << (num_f64(&right) as i64)).into()
  }
}

// bit shift right
impl Shr for RofValue {
  type Output = Self;
  fn shr(self, rhs: Self) -> Self::Output {
    let (left, right) = numbered_pair(&self, &rhs);
    ((num_f64(&left) as i64) >> (num_f64(&right) as i64)).into()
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
    let (left, right) = numbered_pair(&self, &rhs);
    (neg_i64_to_u64(num_f64(&left) as i64) >> (num_f64(&right) as i64)).into()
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
    assert!(RofValue::from(true) == RofValue::from(true));
    assert!(RofValue::from(1.5f64) == RofValue::from(1.5f64));
    assert!(RofValue::from("ab") == RofValue::from("ab"));
    assert!(RofValue::null() == RofValue::undefined());
    assert!(RofValue::from(1i64) != RofValue::null());
    assert!(RofValue::from("a") != RofValue::undefined());
    assert!(RofValue::from("x").strict_eq(&RofValue::from("x")));
    assert!(RofValue::from(true).strict_eq(&RofValue::from(true)));
    assert!(RofValue::from(1.25f64).strict_eq(&RofValue::from(1.25f64)));
    let _ = kw.type_of();
  }

  #[test]
  fn keyword_to_primitive_and_number_are_nan() {
    let kw = RofValue::from_value(Value::Keyword(KeywordType::If));
    assert!(kw.to_primitive().as_f64().unwrap().is_nan());
    let kw = RofValue::from_value(Value::Keyword(KeywordType::Else));
    assert!(kw.to_number().as_f64().unwrap().is_nan());
  }
}
